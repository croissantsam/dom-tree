//! Parsing HTML into a [`Document`].
//!
//! The parser crate builds any tree that implements
//! [`TreeSink`](html5lib_parser::TreeSink). This module gives it the arena
//! document of this crate and returns that document.
//!
//! The sink itself lives in `sink.rs`, because a trait from another crate can
//! only be implemented for a type that the crate defines. A project with its own
//! tree implements `TreeSink` and calls `html5lib_parser::parse_into` itself.

use crate::Document;
use html5lib_parser::{ParseOptions, ScriptRunner};

/// Parses HTML text into a document, with scripting off.
#[must_use]
pub fn parse_document(input: &str) -> Document {
    parse_document_with(input, ParseOptions::default())
}

/// Parses HTML text into a document.
///
/// A `script` element keeps its text and runs no script. Use
/// [`parse_document_with_scripts`] to run the scripts of the document.
#[must_use]
pub fn parse_document_with(input: &str, options: ParseOptions) -> Document {
    html5lib_parser::parse_into(Document::new(), input, options)
}

/// Parses HTML text into a document, and runs its scripts through `runner`.
///
/// The parser calls `runner` at the end tag of a `script` element with the
/// document and the script text, and tokenizes the text the runner returns
/// (`document.write` output) where the script ended.
#[must_use]
pub fn parse_document_with_scripts(
    input: &str,
    options: ParseOptions,
    runner: &mut dyn ScriptRunner<Document>,
) -> Document {
    html5lib_parser::parse_into_with_scripts(Document::new(), input, options, runner)
}

/// Parses `input` as the content of the context element `context`.
///
/// `context` is a tag name such as `div`, or a foreign element in the html5lib
/// form `svg path` or `math mi`. The returned document holds the fragment
/// children directly under its root, because a fragment has no document
/// structure of its own.
///
/// A raw text context element (`title`, `textarea`, `style`, `script`, `xmp`,
/// `iframe`, `noembed`, `noframes`, `plaintext`, or `noscript` with scripting
/// on) keeps the whole input as text: a fragment has no appropriate end tag, so
/// `</title>` and `</script>` do not close it.
#[must_use]
pub fn parse_fragment(input: &str, context: &str, options: ParseOptions) -> Document {
    html5lib_parser::parse_fragment_into(Document::new(), input, context, options)
}

#[cfg(test)]
mod tests {
    use super::{parse_document, parse_fragment};
    use crate::Document;
    use html5lib_parser::{Namespace, ParseOptions, TreeSink};

    /// Builds a small tree through the trait alone, so the sink stays usable
    /// without the concrete `Document` methods.
    fn build<S: TreeSink>(sink: &mut S) -> S::Node {
        let root = TreeSink::root(sink);
        let html = TreeSink::create_element(sink, Namespace::Html, "html");
        assert!(TreeSink::append_child(sink, root, html));
        let body = TreeSink::create_element(sink, Namespace::Html, "body");
        assert!(TreeSink::append_child(sink, html, body));
        assert!(TreeSink::append_text(sink, body, "hello").is_some());
        html
    }

    #[test]
    fn builds_a_tree_through_the_trait() {
        let mut document = Document::new();
        let html = build(&mut document);
        assert_eq!(TreeSink::element_name(&document, html), Some("html"));
        let children = TreeSink::children(&document, html);
        assert_eq!(children.len(), 1);
        assert_eq!(TreeSink::element_name(&document, children[0]), Some("body"));
        assert_eq!(TreeSink::children(&document, children[0]).len(), 1);
    }

    #[test]
    fn reads_text_and_doctype() {
        let mut document = Document::new();
        let doctype = TreeSink::create_doctype(&mut document, "html", None, None);
        let text = TreeSink::create_text(&mut document, "x");
        assert!(TreeSink::is_doctype(&document, doctype));
        assert!(!TreeSink::is_doctype(&document, text));
        assert_eq!(TreeSink::text(&document, text), Some("x"));
        assert_eq!(TreeSink::text(&document, doctype), None);
    }

    #[test]
    fn reports_the_element_namespace() {
        let mut document = Document::new();
        let svg = TreeSink::create_element(&mut document, Namespace::Svg, "svg");
        let html = TreeSink::create_element(&mut document, Namespace::Html, "div");
        assert_eq!(
            TreeSink::element_namespace(&document, svg),
            Some(Namespace::Svg)
        );
        assert_eq!(
            TreeSink::element_namespace(&document, html),
            Some(Namespace::Html)
        );
    }

    #[test]
    fn sets_and_reads_an_attribute() {
        let mut document = Document::new();
        let div = TreeSink::create_element(&mut document, Namespace::Html, "div");
        assert!(TreeSink::set_attribute(&mut document, div, None, "id", "a"));
        assert_eq!(TreeSink::attribute(&document, div, "id"), Some("a"));
        assert_eq!(TreeSink::attribute(&document, div, "missing"), None);
    }

    #[test]
    fn parses_a_document_into_the_dom() {
        let document = parse_document("<p id=x>hi");
        let root = document.node(document.root()).expect("document root");
        let html = root.children()[0];
        assert_eq!(document.element_name(html), Some("html"));
        let body = document
            .node(html)
            .expect("html element")
            .children()
            .iter()
            .copied()
            .find(|&child| document.element_name(child) == Some("body"))
            .expect("html holds the body");
        let p = document.node(body).expect("body element").children()[0];
        assert_eq!(document.element_name(p), Some("p"));
        assert_eq!(document.attribute(p, "id"), Some("x"));
    }

    #[test]
    fn a_fragment_puts_its_children_under_the_root() {
        let document = parse_fragment("<b>x</b>", "div", ParseOptions::default());
        let first = document
            .node(document.root())
            .and_then(|root| root.children().first().copied())
            .expect("the fragment holds the bold element");
        assert_eq!(document.element_name(first), Some("b"));
    }
}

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

//! Tree dump in the `.dat` `#document` format.
//!
//! Each node is one line: a `|`, then two spaces per ancestor level, then the
//! node. The document root itself is `#document`; its children are indented by
//! one space, their children by three, and so on. Attributes follow their
//! element on their own lines, sorted by name. These are the rules of the WPT
//! harness at `html/syntax/parsing/resources/test.js`.

use std::fmt::Write as _;

use dom_tree::{Document, Namespace, NodeData, NodeId};

/// Dumps a document in the `.dat` expected tree format.
///
/// The first line is the `#document` marker, as in the WPT harness. The
/// `#document` section of a case file holds only the lines below it, so a
/// comparison prepends the marker to the expected text.
#[must_use]
pub fn dump(document: &Document) -> String {
    let mut lines = Vec::new();
    walk(document, document.root(), 0, &mut lines);
    lines.join("\n")
}

fn walk(document: &Document, id: NodeId, depth: usize, lines: &mut Vec<String>) {
    let Some(node) = document.node(id) else {
        return;
    };
    if depth == 0 {
        lines.push("#document".to_owned());
        for child in node.children() {
            walk(document, *child, depth + 1, lines);
        }
        return;
    }

    // The document root gets no padding; a direct child gets one space.
    let pad = " ".repeat((depth - 1) * 2 + 1);
    let inner = " ".repeat(depth * 2 + 1);
    let mut line = String::new();
    match node.data() {
        NodeData::Document => {}
        NodeData::Doctype(doctype) => {
            let public = doctype.public_id().unwrap_or("");
            let system = doctype.system_id().unwrap_or("");
            if public.is_empty() && system.is_empty() {
                let _ = write!(line, "<!DOCTYPE {}>", doctype.name());
            } else {
                let _ = write!(
                    line,
                    "<!DOCTYPE {} \"{public}\" \"{system}\">",
                    doctype.name()
                );
            }
        }
        NodeData::Element(element) => {
            let prefix = match element.namespace() {
                Namespace::Html => "",
                Namespace::Svg => "svg ",
                Namespace::MathMl => "math ",
            };
            let _ = write!(line, "<{prefix}{}>", element.name());
        }
        NodeData::Text(text) => {
            let _ = write!(line, "\"{text}\"");
        }
        NodeData::Comment(text) => {
            let _ = write!(line, "<!-- {text} -->");
        }
        // No html5lib case builds a CDATA section: the HTML tree builder turns
        // one in HTML content into a comment. The XML parser does, so the dump
        // shows it in its own notation.
        NodeData::Cdata(text) => {
            let _ = write!(line, "<![CDATA[{text}]]>");
        }
        NodeData::TemplateContents => {
            let _ = write!(line, "content");
        }
        NodeData::ProcessingInstruction(instruction) => {
            let _ = write!(line, "<?{} {}?>", instruction.target(), instruction.data());
        }
    }
    lines.push(format!("|{pad}{line}"));

    if let NodeData::Element(element) = node.data() {
        let mut attributes: Vec<(String, &str)> = element
            .attributes()
            .iter()
            .map(|attribute| {
                // A namespaced attribute keeps its prefix apart, and the dump
                // joins the two with a space: `xlink href`.
                let name = match attribute.prefix() {
                    Some(prefix) => format!("{prefix} {}", attribute.name()),
                    None => attribute.name().to_owned(),
                };
                (name, attribute.value())
            })
            .collect();
        attributes.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        for (name, value) in attributes {
            lines.push(format!("|{inner}{name}=\"{value}\""));
        }
    }

    for child in node.children() {
        walk(document, *child, depth + 1, lines);
    }
}

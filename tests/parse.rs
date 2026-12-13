//! Tests of the document tree that the HTML parser fills.

use dom_tree::{Document, NodeData, NodeId, parse_document};

/// Returns the `.dat` dump of one node and its descendants.
fn dump(document: &Document, node: NodeId, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    match document.node(node).map(|node| node.data()) {
        Some(NodeData::Document) => out.push_str("#document\n"),
        Some(NodeData::Doctype(doctype)) => {
            out.push_str(&format!("{pad}| <!DOCTYPE {}>\n", doctype.name()));
        }
        Some(NodeData::Element(element)) => {
            out.push_str(&format!("{pad}| <{}>\n", element.name()));
        }
        Some(NodeData::Text(text)) => {
            out.push_str(&format!("{pad}| \"{text}\"\n"));
        }
        Some(NodeData::Comment(text)) => {
            out.push_str(&format!("{pad}| <!-- {text} -->\n"));
        }
        Some(NodeData::ProcessingInstruction(instruction)) => {
            out.push_str(&format!(
                "{pad}| <?{} {}?>\n",
                instruction.target(),
                instruction.data()
            ));
        }
        Some(NodeData::TemplateContents) => out.push_str(&format!("{pad}| content\n")),
        None => {}
    }
    if let Some(node) = document.node(node) {
        for child in node.children() {
            dump(document, *child, depth + 1, out);
        }
    }
}

#[test]
fn parses_a_paragraph() {
    let document = parse_document("<p>hi");
    let mut out = String::new();
    dump(&document, document.root(), 0, &mut out);
    assert_eq!(
        out,
        "#document\n  | <html>\n    | <head>\n    | <body>\n      | <p>\n        | \"hi\"\n"
    );
}

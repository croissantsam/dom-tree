//! The document as a tree sink for the Zip HTML parser.
//!
//! The parser writes through `html5lib_parser::TreeSink`. The implementation lives
//! here because a trait from another crate can only be implemented for a type
//! that this crate defines.

use crate::{Document, Namespace, NodeData, NodeId};
use html5lib_parser::{Namespace as SinkNamespace, TreeSink};

/// Converts a parser namespace to the namespace of the DOM.
fn dom_namespace(namespace: SinkNamespace) -> Namespace {
    match namespace {
        SinkNamespace::Html => Namespace::Html,
        SinkNamespace::Svg => Namespace::Svg,
        SinkNamespace::MathMl => Namespace::MathMl,
    }
}

/// Converts a DOM namespace to the namespace of the parser.
fn parser_namespace(namespace: Namespace) -> SinkNamespace {
    match namespace {
        Namespace::Html => SinkNamespace::Html,
        Namespace::Svg => SinkNamespace::Svg,
        Namespace::MathMl => SinkNamespace::MathMl,
    }
}

impl TreeSink for Document {
    type Node = NodeId;

    fn root(&self) -> Self::Node {
        Document::root(self)
    }

    fn set_quirks(&mut self, quirks: bool) {
        self.set_quirks_mode(quirks);
    }

    fn create_element(&mut self, namespace: SinkNamespace, name: &str) -> Self::Node {
        Document::create_element_in(self, dom_namespace(namespace), name)
    }

    fn create_text(&mut self, text: &str) -> Self::Node {
        Document::create_text(self, text)
    }

    fn create_comment(&mut self, text: &str) -> Self::Node {
        Document::create_comment(self, text)
    }

    fn create_doctype(
        &mut self,
        name: &str,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> Self::Node {
        let doctype =
            crate::Doctype::with_ids(name, public_id.map(Into::into), system_id.map(Into::into));
        Document::create_doctype(self, doctype)
    }

    fn create_processing_instruction(&mut self, target: &str, data: &str) -> Self::Node {
        Document::create_processing_instruction(self, target, data)
    }

    fn create_contents(&mut self) -> Self::Node {
        Document::create_template_contents(self)
    }

    fn append_child(&mut self, parent: Self::Node, child: Self::Node) -> bool {
        Document::append_child(self, parent, child).is_ok()
    }

    fn append_text(&mut self, parent: Self::Node, text: &str) -> Option<Self::Node> {
        Document::append_text(self, parent, text).ok()
    }

    fn insert_before(
        &mut self,
        parent: Self::Node,
        child: Self::Node,
        reference: Option<Self::Node>,
    ) -> bool {
        Document::insert_before(self, parent, child, reference).is_ok()
    }

    fn remove_child(&mut self, parent: Self::Node, child: Self::Node) -> bool {
        Document::remove_child(self, parent, child).is_ok()
    }

    fn set_attribute(
        &mut self,
        node: Self::Node,
        prefix: Option<&str>,
        name: &str,
        value: &str,
    ) -> bool {
        let result = match prefix {
            Some(prefix) => Document::set_attribute_with_prefix(self, node, prefix, name, value),
            None => Document::set_attribute_preserving_case(self, node, name, value),
        };
        result.is_ok()
    }

    fn parent(&self, node: Self::Node) -> Option<Self::Node> {
        Document::node(self, node).and_then(|node| node.parent())
    }

    fn children(&self, node: Self::Node) -> Vec<Self::Node> {
        Document::node(self, node)
            .map(|node| node.children().to_vec())
            .unwrap_or_default()
    }

    fn element_name(&self, node: Self::Node) -> Option<&str> {
        Document::element_name(self, node)
    }

    fn element_namespace(&self, node: Self::Node) -> Option<SinkNamespace> {
        Document::element_namespace(self, node).map(parser_namespace)
    }

    fn attribute(&self, node: Self::Node, name: &str) -> Option<&str> {
        Document::attribute(self, node, name)
    }

    fn attributes(&self, node: Self::Node) -> Vec<(Option<&str>, &str, &str)> {
        let Some(element) = Document::node(self, node).and_then(|node| node.as_element()) else {
            return Vec::new();
        };
        element
            .attributes()
            .iter()
            .map(|attribute| (attribute.prefix(), attribute.name(), attribute.value()))
            .collect()
    }

    fn text(&self, node: Self::Node) -> Option<&str> {
        match Document::node(self, node)?.data() {
            NodeData::Text(text) => Some(text),
            _ => None,
        }
    }

    fn is_doctype(&self, node: Self::Node) -> bool {
        Document::node(self, node).is_some_and(|node| node.data().as_doctype().is_some())
    }

    fn is_contents(&self, node: Self::Node) -> bool {
        Document::node(self, node).is_some_and(|node| node.data().is_template_contents())
    }
}

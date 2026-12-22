//! Node kinds and their data.

use super::doctype::Doctype;
use super::element::Element;
use crate::NodeId;

/// A processing instruction kept for the html5lib tree dump.
///
/// An HTML document has no processing instructions; the html5lib tree
/// construction cases show `<?target data?>` nodes, so the tree builder keeps
/// them as their own node kind. A processing instruction never has children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessingInstruction {
    target: Box<str>,
    data: Box<str>,
}

impl ProcessingInstruction {
    /// Creates a processing instruction with a target and its data.
    pub fn new(target: impl Into<Box<str>>, data: impl Into<Box<str>>) -> Self {
        Self {
            target: target.into(),
            data: data.into(),
        }
    }

    /// Returns the target name, with its original case.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Returns the data after the target. It can be empty.
    pub fn data(&self) -> &str {
        &self.data
    }

    /// Replaces the data after the target.
    pub fn set_data(&mut self, data: &str) {
        self.data = data.into();
    }
}

/// The data held by one DOM node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeData {
    /// The document root node.
    Document,
    /// A document type declaration.
    Doctype(Doctype),
    /// An HTML element.
    Element(Element),
    /// A text node.
    Text(String),
    /// A CDATA section of an XML document.
    Cdata(String),
    /// A comment node.
    Comment(String),
    /// A processing instruction node.
    ProcessingInstruction(ProcessingInstruction),
    /// The contents of a template element.
    TemplateContents,
}

impl NodeData {
    /// Returns the element data, when this node is an element.
    pub fn as_element(&self) -> Option<&Element> {
        match self {
            Self::Element(element) => Some(element),
            _ => None,
        }
    }

    /// Returns the doctype data, when this node is a doctype.
    pub fn as_doctype(&self) -> Option<&Doctype> {
        match self {
            Self::Doctype(doctype) => Some(doctype),
            _ => None,
        }
    }

    /// Returns the text, when this node is a text node.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Returns the data of a CDATA section, when this node is one.
    ///
    /// A CDATA section is character data, but the DOM gives it its own node
    /// type, so the data keeps a kind apart from a text node.
    pub fn as_cdata(&self) -> Option<&str> {
        match self {
            Self::Cdata(text) => Some(text),
            _ => None,
        }
    }

    /// Returns the comment text, when this node is a comment.
    pub fn as_comment(&self) -> Option<&str> {
        match self {
            Self::Comment(comment) => Some(comment),
            _ => None,
        }
    }

    /// Returns the processing instruction, when this node is one.
    pub fn as_processing_instruction(&self) -> Option<&ProcessingInstruction> {
        match self {
            Self::ProcessingInstruction(instruction) => Some(instruction),
            _ => None,
        }
    }

    /// Returns `true` for the contents of a template element.
    pub fn is_template_contents(&self) -> bool {
        matches!(self, Self::TemplateContents)
    }

    /// Returns `true` for a document fragment node.
    ///
    /// A document fragment and a template's contents node share this container
    /// kind, because the DOM defines `template.content` as a document
    /// fragment.
    pub fn is_document_fragment(&self) -> bool {
        matches!(self, Self::TemplateContents)
    }

    /// Returns `true` for the document root node.
    pub fn is_document(&self) -> bool {
        matches!(self, Self::Document)
    }
}

/// One node in a document tree.
#[derive(Clone, Debug)]
pub struct Node {
    pub(crate) data: NodeData,
    pub(crate) parent: Option<NodeId>,
    pub(crate) position: u32,
    pub(crate) children: Vec<NodeId>,
}

impl Node {
    /// Returns the node data.
    pub fn data(&self) -> &NodeData {
        &self.data
    }

    /// Returns the parent node.
    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    /// Returns child identifiers in tree order.
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    /// Returns `true` when this is the document root node.
    pub fn is_document(&self) -> bool {
        self.data.is_document()
    }

    /// Returns the element data, when this node is an element.
    pub fn as_element(&self) -> Option<&Element> {
        self.data.as_element()
    }
}

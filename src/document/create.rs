use super::Document;
use crate::NodeId;
use crate::node::{Doctype, Element, ElementName, Namespace, NodeData, ProcessingInstruction};

impl Document {
    /// Creates an HTML element with a lowercase name.
    ///
    /// # Panics
    ///
    /// Panics only when the document reaches its `u32::MAX` node limit. Engine
    /// resource limits must make this unreachable.
    pub fn create_element(&mut self, name: &str) -> NodeId {
        self.create_element_in(Namespace::Html, name)
    }

    /// Creates an element in `namespace`.
    ///
    /// HTML names become lowercase. SVG and MathML names keep the case that the
    /// caller gives, because the tree builder adjusts the names it knows.
    pub fn create_element_in(&mut self, namespace: Namespace, name: &str) -> NodeId {
        let name = if namespace == Namespace::Html {
            name.to_ascii_lowercase()
        } else {
            name.to_owned()
        };
        let element = Element {
            name: name.into_boxed_str(),
            namespace,
            name_extra: None,
            attributes: None,
        };
        self.insert(NodeData::Element(element))
    }

    /// Creates an element with a namespace URI, a prefix and a local name.
    ///
    /// The caller has already validated and split the qualified name. An empty
    /// `namespace_uri` means no namespace. The local name keeps the case that
    /// the caller gives, also in the HTML namespace: `createElementNS` keeps
    /// `SPAN` while `createElement` lowers it before it gets here.
    pub fn create_element_ns(
        &mut self,
        namespace_uri: &str,
        prefix: Option<&str>,
        local_name: &str,
    ) -> NodeId {
        let name = local_name.to_owned();
        let element = Element {
            name: name.into_boxed_str(),
            namespace: Namespace::from_uri(namespace_uri),
            name_extra: Some(Box::new(ElementName {
                namespace_uri: namespace_uri.into(),
                prefix: prefix.map(Into::into),
            })),
            attributes: None,
        };
        self.insert(NodeData::Element(element))
    }

    /// Creates a text node.
    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.insert(NodeData::Text(text.to_owned()))
    }

    /// Creates a comment node.
    pub fn create_comment(&mut self, text: &str) -> NodeId {
        self.insert(NodeData::Comment(text.to_owned()))
    }

    /// Creates a CDATA section node.
    ///
    /// Only an XML document holds one, and the XML parser in `zip-dom` builds
    /// it from `<![CDATA[ ... ]]>`. The DOM gives the section its own node type,
    /// so it stays apart from a text node.
    pub fn create_cdata(&mut self, text: &str) -> NodeId {
        self.insert(NodeData::Cdata(text.to_owned()))
    }

    /// Creates a doctype node.
    pub fn create_doctype(&mut self, doctype: Doctype) -> NodeId {
        self.insert(NodeData::Doctype(doctype))
    }

    /// Creates a document fragment.
    ///
    /// A document fragment is a detached container that holds children. It is
    /// the same container kind as a template's contents node, because the DOM
    /// defines `template.content` as a document fragment. Its children move
    /// with it when it is attached again.
    pub fn create_fragment(&mut self) -> NodeId {
        self.insert(NodeData::TemplateContents)
    }

    /// Creates the contents node of a template element.
    ///
    /// The template contents hold the children of the template, as the html5lib
    /// tree dump shows them under `content`. A document fragment uses the same
    /// container kind, so it is created with [`Document::create_fragment`].
    pub fn create_template_contents(&mut self) -> NodeId {
        self.create_fragment()
    }

    /// Creates a processing instruction node.
    pub fn create_processing_instruction(&mut self, target: &str, data: &str) -> NodeId {
        self.insert(NodeData::ProcessingInstruction(ProcessingInstruction::new(
            target, data,
        )))
    }
}

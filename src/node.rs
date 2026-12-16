//! Node data types stored by a [`Document`](crate::Document).

use crate::NodeId;

/// Document type metadata from a doctype token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doctype {
    name: Box<str>,
    /// Both identifiers in one box, because most doctypes have neither and the
    /// two options would cost sixteen bytes on every node in the tree.
    ids: Option<Box<DoctypeIds>>,
}

/// The public and system identifiers of a doctype.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DoctypeIds {
    public_id: Option<Box<str>>,
    system_id: Option<Box<str>>,
}

impl Doctype {
    /// Creates a doctype with a name and no identifiers.
    pub fn new(name: impl Into<Box<str>>) -> Self {
        Self {
            name: name.into(),
            ids: None,
        }
    }

    /// Creates a doctype with optional public and system identifiers.
    pub fn with_ids(
        name: impl Into<Box<str>>,
        public_id: Option<Box<str>>,
        system_id: Option<Box<str>>,
    ) -> Self {
        Self {
            name: name.into(),
            ids: if public_id.is_none() && system_id.is_none() {
                None
            } else {
                Some(Box::new(DoctypeIds {
                    public_id,
                    system_id,
                }))
            },
        }
    }

    /// Returns the doctype name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the public identifier, when present.
    pub fn public_id(&self) -> Option<&str> {
        self.ids.as_ref()?.public_id.as_deref()
    }

    /// Returns the system identifier, when present.
    pub fn system_id(&self) -> Option<&str> {
        self.ids.as_ref()?.system_id.as_deref()
    }
}

/// One element attribute. Attribute names are stored lowercase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub(crate) name: Box<str>,
    pub(crate) prefix: Option<Box<str>>,
    /// The namespace URI, or `None` when the attribute has no namespace.
    ///
    /// The HTML parser gives no namespace to the attributes it sees; only a
    /// script call such as `setAttributeNS` gives one.
    pub(crate) namespace: Option<Box<str>>,
    pub(crate) value: String,
}

impl Attribute {
    /// Creates an attribute with a name and value and no namespace prefix.
    ///
    /// The name keeps the case that the caller gives. HTML attributes are
    /// lowercase, so callers lower the name as [`Document::set_attribute`](crate::Document::set_attribute)
    /// does.
    pub fn new(name: impl Into<Box<str>>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            prefix: None,
            namespace: None,
            value: value.into(),
        }
    }

    /// Gives the attribute a namespace prefix.
    ///
    /// A host that builds an attribute node from its parts, as
    /// `setAttributeNode` does, needs the prefix apart from the local name.
    pub fn with_prefix(mut self, prefix: Box<str>) -> Self {
        self.prefix = Some(prefix);
        self
    }

    /// Gives the attribute a namespace URI.
    pub fn with_namespace(mut self, namespace: Box<str>) -> Self {
        self.namespace = Some(namespace);
        self
    }

    /// Returns the attribute namespace URI, when it has one.
    ///
    /// An attribute of an HTML tree has no namespace, even when its name holds
    /// a colon.
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// Returns the lowercase local attribute name, without its prefix.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns true when `name` is this attribute's qualified name.
    pub(crate) fn has_qualified_name(&self, name: &str) -> bool {
        let Some(prefix) = self.prefix() else {
            return self.name.eq_ignore_ascii_case(name);
        };
        let bytes = name.as_bytes();
        if bytes.len() != prefix.len() + 1 + self.name.len() {
            return false;
        }
        bytes[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
            && bytes[prefix.len()] == b':'
            && bytes[prefix.len() + 1..].eq_ignore_ascii_case(self.name.as_bytes())
    }

    /// Returns the namespace prefix, such as `xlink`, when the attribute has
    /// one.
    ///
    /// A foreign attribute keeps its prefix apart from its local name, so
    /// `xlink:href` is the prefix `xlink` and the name `href`. An HTML
    /// attribute such as `xlink:href` in an HTML element has no prefix: its
    /// whole name stays as written.
    pub fn prefix(&self) -> Option<&str> {
        self.prefix.as_deref()
    }

    /// Replaces the attribute value.
    pub(crate) fn set_value(&mut self, value: &str) {
        self.value.clear();
        self.value.push_str(value);
    }

    /// Replaces the namespace prefix.
    ///
    /// A namespaced write reaches an attribute that is already there, and the
    /// new prefix must land with the new value, so the qualified name follows
    /// the caller.
    pub(crate) fn set_prefix(&mut self, prefix: Option<&str>) {
        self.prefix = prefix.map(Into::into);
    }

    /// Returns the attribute value.
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Returns true when `attribute` is in `namespace_uri`.
///
/// An empty URI matches an attribute with no namespace.
fn in_namespace(attribute: &Attribute, namespace_uri: &str) -> bool {
    attribute.namespace().unwrap_or_default() == namespace_uri
}

/// The HTML namespace URI.
pub const HTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";

/// The SVG namespace URI.
pub const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// The MathML namespace URI.
pub const MATHML_NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

/// The namespace of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    /// The HTML namespace.
    Html,
    /// The SVG namespace.
    Svg,
    /// The MathML namespace.
    MathMl,
}

impl Namespace {
    /// Returns the namespace URI of the namespace.
    pub fn uri(self) -> &'static str {
        match self {
            Self::Html => HTML_NAMESPACE,
            Self::Svg => SVG_NAMESPACE,
            Self::MathMl => MATHML_NAMESPACE,
        }
    }

    /// Returns the namespace with this URI.
    ///
    /// A URI that the tree builder never sees maps to [`Namespace::Html`].
    /// Callers that keep a foreign URI store it apart, on the element itself.
    pub fn from_uri(uri: &str) -> Self {
        match uri {
            SVG_NAMESPACE => Self::Svg,
            MATHML_NAMESPACE => Self::MathMl,
            _ => Self::Html,
        }
    }
}

/// The qualified-name parts a script can give to an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementName {
    pub(crate) namespace_uri: Box<str>,
    pub(crate) prefix: Option<Box<str>>,
}

impl ElementName {
    /// Returns the namespace URI.
    pub fn namespace_uri(&self) -> &str {
        &self.namespace_uri
    }

    /// Returns the prefix, when the qualified name has one.
    pub fn prefix(&self) -> Option<&str> {
        self.prefix.as_deref()
    }
}

/// An element with ordered attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub(crate) name: Box<str>,
    pub(crate) namespace: Namespace,
    /// The namespace URI and prefix a script gave, which the three
    /// tree-builder namespaces do not cover.
    ///
    /// Both sit behind one box, so a parsed element pays nothing for them and
    /// a node keeps its size budget.
    pub(crate) name_extra: Option<Box<ElementName>>,
    /// The attributes, or `None` when the element has none.
    ///
    /// The box keeps the common case at eight bytes instead of a vector's
    /// twenty-four, which matters because a page holds many elements and few
    /// attributes.
    pub(crate) attributes: Option<Box<Attributes>>,
}

/// The attributes of one element, in insertion order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Attributes(Box<[Attribute]>);

impl Attributes {
    fn as_slice(&self) -> &[Attribute] {
        &self.0
    }

    fn as_mut_slice(&mut self) -> &mut [Attribute] {
        &mut self.0
    }
}

impl Element {
    /// Returns the local element name. HTML names are lowercase; SVG names keep
    /// their required capitalization, such as `foreignObject`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the element namespace.
    pub fn namespace(&self) -> Namespace {
        self.namespace
    }

    /// Returns the namespace URI of the element.
    pub fn namespace_uri(&self) -> &str {
        match self.name_extra.as_deref() {
            Some(extra) => extra.namespace_uri(),
            None => self.namespace.uri(),
        }
    }

    /// Returns the namespace prefix of a qualified name, when it has one.
    pub fn prefix(&self) -> Option<&str> {
        self.name_extra.as_deref()?.prefix()
    }

    /// Returns the qualified name: the prefix, a colon and the local name when
    /// the element has a prefix, and the local name otherwise.
    pub fn qualified_name(&self) -> String {
        match self.prefix() {
            Some(prefix) => format!("{prefix}:{}", self.name),
            None => self.name.to_string(),
        }
    }

    /// Returns attributes in insertion order.
    pub fn attributes(&self) -> &[Attribute] {
        self.attributes
            .as_deref()
            .map(Attributes::as_slice)
            .unwrap_or_default()
    }

    /// Returns the attribute with `name` and `prefix`, to change in place.
    pub(crate) fn attribute_mut(
        &mut self,
        name: &str,
        prefix: Option<&str>,
    ) -> Option<&mut Attribute> {
        self.attributes
            .as_deref_mut()?
            .as_mut_slice()
            .iter_mut()
            .find(|attribute| {
                attribute.name.eq_ignore_ascii_case(name) && attribute.prefix() == prefix
            })
    }

    /// Returns the attribute with `namespace_uri` and `name`, to change in
    /// place. An empty `namespace_uri` matches an attribute with no namespace.
    pub(crate) fn attribute_in_mut(
        &mut self,
        namespace_uri: &str,
        name: &str,
    ) -> Option<&mut Attribute> {
        self.attributes
            .as_deref_mut()?
            .as_mut_slice()
            .iter_mut()
            .find(|attribute| {
                in_namespace(attribute, namespace_uri) && attribute.name.as_ref() == name
            })
    }

    /// Returns the attribute with `namespace_uri` and `name`.
    ///
    /// The local name compares exactly, because a namespaced attribute keeps
    /// its case.
    pub(crate) fn attribute_in(&self, namespace_uri: &str, name: &str) -> Option<&Attribute> {
        self.attributes().iter().find(|attribute| {
            in_namespace(attribute, namespace_uri) && attribute.name.as_ref() == name
        })
    }

    /// Removes the attribute with `namespace_uri` and `name`.
    pub(crate) fn remove_attribute_in(&mut self, namespace_uri: &str, name: &str) {
        let Some(attributes) = self.attributes.as_deref().map(Attributes::as_slice) else {
            return;
        };
        let kept: Vec<Attribute> = attributes
            .iter()
            .filter(|attribute| {
                !(in_namespace(attribute, namespace_uri) && attribute.name.as_ref() == name)
            })
            .cloned()
            .collect();
        self.attributes = if kept.len() == attributes.len() {
            self.attributes.take()
        } else if kept.is_empty() {
            None
        } else {
            Some(Box::new(Attributes(kept.into_boxed_slice())))
        };
    }

    /// Adds `attribute`, or replaces the one in the same namespace with the
    /// same local name.
    ///
    /// An element holds one attribute per namespace and local name, so two
    /// attributes that share a local name in two namespaces stay apart, and a
    /// new prefix replaces an old one in place. The local name compares without
    /// case in no namespace, because an HTML attribute name is lowercase, and
    /// exactly in a namespace, where a foreign name keeps its case.
    pub(crate) fn insert_attribute(&mut self, attribute: Attribute) {
        let existing = self
            .attributes
            .as_deref()
            .map(Attributes::as_slice)
            .unwrap_or_default();
        let position = existing.iter().position(|candidate| {
            candidate.namespace() == attribute.namespace()
                && if attribute.namespace().is_some() {
                    candidate.name() == attribute.name()
                } else {
                    candidate.name.eq_ignore_ascii_case(attribute.name())
                }
        });
        match position {
            Some(position) => self.replace_attribute(position, attribute),
            // Copying into a vector and then boxing it would allocate twice.
            // Most elements carry no attribute or one, so a box built straight
            // from the items is both smaller and faster.
            None => {
                self.attributes = Some(Box::new(Attributes(match existing {
                    [] => Box::new([attribute]),
                    [one] => Box::new([one.clone(), attribute]),
                    [one, two] => Box::new([one.clone(), two.clone(), attribute]),
                    _ => {
                        let mut attributes = existing.to_vec();
                        attributes.push(attribute);
                        attributes.into_boxed_slice()
                    }
                })));
            }
        }
    }

    /// Adds `attribute` at the end without merging it with another attribute.
    ///
    /// A namespaced write with an exact namespace and local name already
    /// checked that no attribute matches, so a different case stays apart.
    pub(crate) fn append_attribute(&mut self, attribute: Attribute) {
        let existing = self
            .attributes
            .as_deref()
            .map(Attributes::as_slice)
            .unwrap_or_default();
        self.attributes = Some(Box::new(Attributes(match existing {
            [] => Box::new([attribute]),
            [one] => Box::new([one.clone(), attribute]),
            [one, two] => Box::new([one.clone(), two.clone(), attribute]),
            _ => {
                let mut attributes = existing.to_vec();
                attributes.push(attribute);
                attributes.into_boxed_slice()
            }
        })));
    }

    /// Replaces the attribute at `position`, so the order does not change.
    pub(crate) fn replace_attribute(&mut self, position: usize, attribute: Attribute) {
        if let Some(slot) = self
            .attributes
            .as_deref_mut()
            .and_then(|attributes| attributes.as_mut_slice().get_mut(position))
        {
            *slot = attribute;
        }
    }

    /// Removes the first attribute whose qualified name is `name`, and changes
    /// nothing when it is absent.
    ///
    /// The first match decides, so two attributes that share a local name in two
    /// namespaces lose only the one that comes first.
    pub(crate) fn remove_attribute(&mut self, name: &str) {
        let Some(attributes) = self.attributes.as_deref().map(Attributes::as_slice) else {
            return;
        };
        let Some(position) = attributes
            .iter()
            .position(|attribute| attribute.has_qualified_name(name))
        else {
            return;
        };
        let mut kept: Vec<Attribute> = attributes.to_vec();
        kept.remove(position);
        self.attributes = if kept.is_empty() {
            None
        } else {
            Some(Box::new(Attributes(kept.into_boxed_slice())))
        };
    }

    /// Returns an attribute value by qualified name.
    ///
    /// `href` matches an attribute whose local name is `href`, and `x:href`
    /// matches one whose prefix `x` and name `href` make that qualified name.
    /// Comparison ignores ASCII case.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes()
            .iter()
            .find(|attribute| attribute.has_qualified_name(name))
            .map(Attribute::value)
    }
}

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
#[derive(Debug)]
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

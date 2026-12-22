//! Element attribute storage.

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
pub(super) fn in_namespace(attribute: &Attribute, namespace_uri: &str) -> bool {
    attribute.namespace().unwrap_or_default() == namespace_uri
}

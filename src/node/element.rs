//! Elements and their ordered attributes.

use super::attribute::{Attribute, in_namespace};
use super::namespace::Namespace;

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

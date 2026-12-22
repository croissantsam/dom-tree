use super::{Document, index};
use crate::NodeId;
use crate::error::DomError;
use crate::node::{Attribute, Element, Namespace, NodeData};

impl Document {
    /// Sets a lowercase attribute on an element. An existing name is updated in
    /// place.
    pub fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) -> Result<(), DomError> {
        let name = name.to_ascii_lowercase();
        self.set_attribute_preserving_case(node, &name, value)
    }

    /// Sets an attribute and keeps the case of `name`.
    ///
    /// SVG and MathML attributes such as `viewBox` and `definitionURL` keep
    /// their case, so they use this method instead of
    /// [`Document::set_attribute`].
    pub fn set_attribute_preserving_case(
        &mut self,
        node: NodeId,
        name: &str,
        value: &str,
    ) -> Result<(), DomError> {
        self.set_attribute_parts(node, None, name, value)
    }

    /// Sets a namespaced attribute and keeps its prefix and local name apart.
    ///
    /// The HTML parser adjusts the foreign attributes it knows, so `xlink:href`
    /// on an SVG or MathML element becomes the prefix `xlink` and the name
    /// `href`. A tree dump shows such an attribute as `xlink href`.
    pub fn set_attribute_with_prefix(
        &mut self,
        node: NodeId,
        prefix: &str,
        name: &str,
        value: &str,
    ) -> Result<(), DomError> {
        self.set_attribute_parts(node, Some(prefix), name, value)
    }

    /// Sets an attribute with an optional namespace prefix.
    fn set_attribute_parts(
        &mut self,
        node: NodeId,
        prefix: Option<&str>,
        name: &str,
        value: &str,
    ) -> Result<(), DomError> {
        if name.is_empty() {
            return Err(DomError::InvalidAttributeName);
        }
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(entry) = self.nodes.get_mut(node_index) else {
            return Err(DomError::UnknownNode(node));
        };
        let NodeData::Element(element) = &mut entry.data else {
            return Err(DomError::NotElement(node));
        };

        if let Some(existing) = element.attribute_mut(name, prefix) {
            existing.set_value(value);
        } else {
            let mut attribute = Attribute::new(name, value);
            if let Some(prefix) = prefix {
                attribute = attribute.with_prefix(prefix.into());
            }
            element.append_attribute(attribute);
        }
        self.touch();
        Ok(())
    }

    /// Sets an attribute with a namespace, a prefix and a local name.
    ///
    /// An existing attribute with the same namespace and local name takes the
    /// new value and keeps its place in the attribute order.
    pub fn set_attribute_ns(
        &mut self,
        node: NodeId,
        namespace_uri: &str,
        prefix: Option<&str>,
        local_name: &str,
        value: &str,
    ) -> Result<(), DomError> {
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(entry) = self.nodes.get_mut(node_index) else {
            return Err(DomError::UnknownNode(node));
        };
        let NodeData::Element(element) = &mut entry.data else {
            return Err(DomError::NotElement(node));
        };
        if let Some(existing) = element.attribute_in_mut(namespace_uri, local_name) {
            existing.set_value(value);
            existing.set_prefix(prefix);
            self.touch();
            return Ok(());
        }
        let mut attribute = Attribute::new(local_name, value);
        if let Some(prefix) = prefix {
            attribute = attribute.with_prefix(prefix.into());
        }
        if !namespace_uri.is_empty() {
            attribute = attribute.with_namespace(namespace_uri.into());
        }
        element.append_attribute(attribute);
        self.touch();
        Ok(())
    }

    /// Removes an attribute by namespace and local name. A missing attribute
    /// changes nothing.
    pub fn remove_attribute_ns(
        &mut self,
        node: NodeId,
        namespace_uri: &str,
        local_name: &str,
    ) -> Result<(), DomError> {
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(entry) = self.nodes.get_mut(node_index) else {
            return Err(DomError::UnknownNode(node));
        };
        let NodeData::Element(element) = &mut entry.data else {
            return Err(DomError::NotElement(node));
        };
        element.remove_attribute_in(namespace_uri, local_name);
        self.touch();
        Ok(())
    }

    /// Returns the value of the attribute with a namespace and local name.
    pub fn attribute_ns(
        &self,
        node: NodeId,
        namespace_uri: &str,
        local_name: &str,
    ) -> Option<&str> {
        let element = self.node(node)?.data().as_element()?;
        element
            .attribute_in(namespace_uri, local_name)
            .map(Attribute::value)
    }

    /// Returns the namespace URI of an element.
    pub fn element_namespace_uri(&self, node: NodeId) -> Option<&str> {
        Some(self.node(node)?.data().as_element()?.namespace_uri())
    }

    /// Returns the qualified name of an element, with its prefix.
    pub fn element_qualified_name(&self, node: NodeId) -> Option<String> {
        Some(self.node(node)?.data().as_element()?.qualified_name())
    }

    /// Sets a whole attribute node on an element.
    ///
    /// The attribute keeps the prefix and value it holds. An attribute with the
    /// same qualified name is replaced in place, so the attribute order does
    /// not change, and a namespaced attribute of another namespace stays.
    pub fn set_attribute_node(
        &mut self,
        node: NodeId,
        attribute: Attribute,
    ) -> Result<(), DomError> {
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(entry) = self.nodes.get_mut(node_index) else {
            return Err(DomError::UnknownNode(node));
        };
        let NodeData::Element(element) = &mut entry.data else {
            return Err(DomError::NotElement(node));
        };
        let position = element
            .attributes()
            .iter()
            .position(|candidate| candidate.has_qualified_name(attribute.name()));
        match position {
            Some(position) => element.replace_attribute(position, attribute),
            None => element.insert_attribute(attribute),
        }
        self.touch();
        Ok(())
    }

    /// Returns an attribute node from an element.
    ///
    /// The lookup ignores ASCII case and matches the local name, without its
    /// prefix.
    pub fn attribute_node(&self, node: NodeId, name: &str) -> Option<&Attribute> {
        self.node(node)?
            .as_element()?
            .attributes()
            .iter()
            .find(|attribute| attribute.name.eq_ignore_ascii_case(name))
    }

    /// Removes an attribute from an element.
    ///
    /// Removing a name that is not there changes nothing and succeeds.
    pub fn remove_attribute(&mut self, node: NodeId, name: &str) -> Result<(), DomError> {
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(entry) = self.nodes.get_mut(node_index) else {
            return Err(DomError::UnknownNode(node));
        };
        let NodeData::Element(element) = &mut entry.data else {
            return Err(DomError::NotElement(node));
        };
        element.remove_attribute(name);
        self.touch();
        Ok(())
    }

    /// Returns an attribute value from an element.
    pub fn attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        self.node(node)?.as_element()?.attribute(name)
    }

    /// Returns an element name.
    pub fn element_name(&self, node: NodeId) -> Option<&str> {
        self.node(node)?.as_element().map(Element::name)
    }

    /// Returns an element namespace.
    ///
    /// A node that is not an element returns `None`.
    pub fn element_namespace(&self, node: NodeId) -> Option<Namespace> {
        self.node(node)?.as_element().map(Element::namespace)
    }
}

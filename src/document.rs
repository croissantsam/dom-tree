//! Document storage and tree mutations.

use crate::NodeId;
use crate::error::DomError;
use crate::node::{
    Attribute, Doctype, Element, ElementName, Namespace, Node, NodeData, ProcessingInstruction,
};

fn index(id: NodeId) -> Option<usize> {
    usize::try_from(id.get().checked_sub(1)?).ok()
}

/// The kind of one document root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A document whose content type is `text/html`.
    Html,
    /// A document whose content type is `application/xml`.
    Xml,
}

/// One document root of the store.
#[derive(Clone, Copy, Debug)]
struct Root {
    id: NodeId,
    kind: Kind,
}

/// Owns a DOM tree.
///
/// Nodes are stored in insertion order and are never deleted. [`Document::remove_child`]
/// and [`Document::replace_child`] unlink a node; they do not free it. The
/// identifier of a node stays valid while the document lives, and a detached
/// node can be attached again. A node has at most one parent. The document
/// supports at most `u32::MAX` nodes; engine resource limits must keep
/// documents far below that bound.
///
/// The store holds several document roots: [`Document::root`] is the page
/// document, and [`Document::create_document`] adds another one in the same
/// arena. Every root shares the arena, so a node identifier is unique across
/// the whole store and a wrapper carries nothing but that identifier.
#[derive(Debug)]
pub struct Document {
    nodes: Vec<Node>,
    root: NodeId,
    roots: Vec<Root>,
}

impl Document {
    /// Creates a document with only its root node.
    pub fn new() -> Self {
        let root = NodeId::from_raw(1).expect("first DOM node identifier is one");
        Self {
            nodes: vec![Node {
                data: NodeData::Document,
                parent: None,
                position: 0,
                children: Vec::new(),
            }],
            root,
            roots: vec![Root {
                id: root,
                kind: Kind::Html,
            }],
        }
    }

    /// Creates an empty tree whose root is an XML document.
    ///
    /// The content type is `application/xml`, so a script reads it from
    /// [`Document::content_type`], and an element name keeps the case that the
    /// caller gives, as an XML document requires. The XML parser in `zip-dom`
    /// builds its tree on this root.
    pub fn new_xml() -> Self {
        let mut document = Self::new();
        if let Some(root) = document.roots.first_mut() {
            root.kind = Kind::Xml;
        }
        document
    }

    /// Returns the document root node.
    pub fn root(&self) -> NodeId {
        self.root
    }

    /// Returns a node by identifier.
    pub fn node(&self, node: NodeId) -> Option<&Node> {
        self.nodes.get(index(node)?)
    }

    /// Returns the number of nodes in the document.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the previous sibling of `node` in its parent's children.
    ///
    /// The answer is `None` when the node has no parent or is the first
    /// child.
    pub fn previous_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.sibling(node, false)
    }

    /// Returns the next sibling of `node` in its parent's children.
    ///
    /// The answer is `None` when the node has no parent or is the last child.
    pub fn next_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.sibling(node, true)
    }

    /// Returns the previous or next sibling of `node`.
    fn sibling(&self, node: NodeId, next: bool) -> Option<NodeId> {
        let node = self.node(node)?;
        let parent = self.node(node.parent()?)?;
        let position = usize::try_from(node.position).ok()?;
        if next {
            parent.children.get(position.checked_add(1)?).copied()
        } else {
            parent.children.get(position.checked_sub(1)?).copied()
        }
    }

    /// Creates another document root in the same store.
    ///
    /// `html` picks the kind, which sets the content type and whether
    /// `createElement` lowers a name. The new root has no children and no
    /// parent, like any other node, and its identifier is unique in the store.
    pub fn create_document(&mut self, html: bool) -> NodeId {
        let id = self.insert(NodeData::Document);
        self.roots.push(Root {
            id,
            kind: if html { Kind::Html } else { Kind::Xml },
        });
        id
    }

    /// Returns the kind of the document root `node`, or `None` when `node`
    /// is not a document root.
    ///
    /// The roots are appended in increasing identifier order, so a binary
    /// search finds the root in logarithmic time. Every tree write asks
    /// whether a node is a root, and a linear scan over the roots of a page
    /// that makes many documents would make each write cost one step per
    /// document.
    fn root_kind(&self, node: NodeId) -> Option<Kind> {
        let index = self
            .roots
            .binary_search_by_key(&node.get(), |root| root.id.get())
            .ok()?;
        Some(self.roots[index].kind)
    }

    /// Returns `true` when `node` is a document root.
    pub fn is_document_root(&self, node: NodeId) -> bool {
        self.root_kind(node).is_some()
    }

    /// Returns `true` when `node` is a document root of an HTML document.
    pub fn is_html_document(&self, node: NodeId) -> bool {
        self.root_kind(node) == Some(Kind::Html)
    }

    /// Returns the content type of a document root.
    ///
    /// A node that is not a root returns `None`.
    pub fn content_type(&self, node: NodeId) -> Option<&'static str> {
        self.root_kind(node).map(|kind| match kind {
            Kind::Html => "text/html",
            Kind::Xml => "application/xml",
        })
    }

    /// Returns the top node of the tree that holds `node`.
    ///
    /// A detached node is its own top node, so the caller checks it with
    /// [`Document::is_document_root`].
    pub fn root_of(&self, node: NodeId) -> Option<NodeId> {
        let mut current = node;
        loop {
            let parent = self.node(current)?.parent();
            match parent {
                Some(parent) => current = parent,
                None => return Some(current),
            }
        }
    }

    /// Returns the document root that holds `node`, when it is attached to one.
    pub fn document_of(&self, node: NodeId) -> Option<NodeId> {
        let top = self.root_of(node)?;
        self.is_document_root(top).then_some(top)
    }

    /// Returns the root element of `root`, when it has one.
    pub fn document_element_of(&self, root: NodeId) -> Option<NodeId> {
        self.children_of_kind(root, |data| matches!(data, NodeData::Element(_)))
    }

    /// Returns the doctype child of `root`, when it has one.
    pub fn doctype_of(&self, root: NodeId) -> Option<NodeId> {
        self.children_of_kind(root, |data| matches!(data, NodeData::Doctype(_)))
    }

    /// Returns the first element of the tree under `root` with `name`.
    pub fn find_element_of(&self, root: NodeId, name: &str) -> Option<NodeId> {
        self.find_in(root, |document, node| {
            document
                .element_name(node)
                .is_some_and(|found| found.eq_ignore_ascii_case(name))
        })
    }

    /// Returns the first element of the tree under `root` with an `id`.
    pub fn find_by_id_of(&self, root: NodeId, id: &str) -> Option<NodeId> {
        self.find_in(root, |document, node| {
            document.attribute(node, "id") == Some(id)
        })
    }

    /// Returns the text of the first `title` element under `root`.
    pub fn title_of(&self, root: NodeId) -> Option<String> {
        let title = self.find_element_of(root, "title")?;
        let text = self.text_content(title)?;
        Some(text.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// Sets the text of the first `title` element under `root`.
    ///
    /// A document with no `title` element gets one in its `head`, or under the
    /// root when it has no `head`.
    pub fn set_title_of(&mut self, root: NodeId, title: &str) -> Result<(), DomError> {
        if let Some(existing) = self.find_element_of(root, "title") {
            let children: Vec<NodeId> = self
                .node(existing)
                .map(|node| node.children().to_vec())
                .unwrap_or_default();
            for child in children {
                self.remove_child(existing, child)?;
            }
            self.append_text(existing, title)?;
            return Ok(());
        }

        let parent = self.find_element_of(root, "head").unwrap_or(root);
        let element = self.create_element("title");
        self.append_child(parent, element)?;
        self.append_text(element, title)?;
        Ok(())
    }

    /// Returns the first child of `root` whose data the test accepts.
    fn children_of_kind(
        &self,
        root: NodeId,
        matches: impl Fn(&NodeData) -> bool,
    ) -> Option<NodeId> {
        self.node(root)?
            .children()
            .iter()
            .copied()
            .find(|child| self.node(*child).is_some_and(|node| matches(node.data())))
    }

    /// Walks the tree under `root` in tree order and returns the first match.
    ///
    /// The contents fragment of a template is not part of the document tree,
    /// so its descendants are skipped.
    fn find_in(&self, root: NodeId, matches: impl Fn(&Document, NodeId) -> bool) -> Option<NodeId> {
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            if matches(self, current) {
                return Some(current);
            }
            if let Some(node) = self.node(current) {
                if matches!(node.data(), NodeData::TemplateContents) {
                    continue;
                }
                for child in node.children().iter().rev() {
                    stack.push(*child);
                }
            }
        }
        None
    }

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

    /// Appends `child` to `parent`.
    ///
    /// The child must be unattached and must not be an ancestor of the parent.
    /// Only document and element nodes can receive children.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), DomError> {
        let (parent_index, child_index) = self.check_attach(parent, child)?;
        let position = self.nodes[parent_index].children.len();
        let position = u32::try_from(position).expect("child count fits in u32");
        self.nodes[parent_index].children.push(child);
        self.nodes[child_index].parent = Some(parent);
        self.nodes[child_index].position = position;
        Ok(())
    }

    /// Inserts `child` into `parent` directly before `reference`.
    ///
    /// A `reference` of `None` appends, like [`Document::append_child`]. The
    /// child must be unattached, must not be the document root and must not be
    /// an ancestor of the parent. `reference` must already be a child of
    /// `parent`.
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        reference: Option<NodeId>,
    ) -> Result<(), DomError> {
        let (parent_index, child_index) = self.check_attach(parent, child)?;
        let position = match reference {
            None => self.nodes[parent_index].children.len(),
            Some(reference) => {
                let reference_index = index(reference).ok_or(DomError::UnknownNode(reference))?;
                if self.nodes.get(reference_index).is_none() {
                    return Err(DomError::UnknownNode(reference));
                }
                self.child_position(parent, reference)?
            }
        };
        self.nodes[parent_index].children.insert(position, child);
        self.nodes[child_index].parent = Some(parent);
        self.nodes[child_index].position =
            u32::try_from(position).expect("child count fits in u32");
        let len = self.nodes[parent_index].children.len();
        for offset in position + 1..len {
            let sibling = self.nodes[parent_index].children[offset];
            if let Some(sibling_index) = index(sibling) {
                self.nodes[sibling_index].position =
                    u32::try_from(offset).expect("child count fits in u32");
            }
        }
        Ok(())
    }

    /// Unlinks `child` from `parent`.
    ///
    /// The node stays in the document, so its identifier remains valid and it
    /// can be attached again later. Its own children stay attached to it.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), DomError> {
        let parent_index = index(parent).ok_or(DomError::UnknownNode(parent))?;
        if self.nodes.get(parent_index).is_none() {
            return Err(DomError::UnknownNode(parent));
        }
        let child_index = index(child).ok_or(DomError::UnknownNode(child))?;
        if self.nodes.get(child_index).is_none() {
            return Err(DomError::UnknownNode(child));
        }
        let stored = usize::try_from(self.nodes[child_index].position).unwrap_or(0);
        let position = if self.nodes[parent_index].children.get(stored) == Some(&child) {
            stored
        } else {
            self.child_position(parent, child)?
        };
        self.nodes[parent_index].children.remove(position);
        self.nodes[child_index].parent = None;
        self.nodes[child_index].position = 0;
        let len = self.nodes[parent_index].children.len();
        for offset in position..len {
            let sibling = self.nodes[parent_index].children[offset];
            if let Some(sibling_index) = index(sibling) {
                self.nodes[sibling_index].position =
                    u32::try_from(offset).expect("child count fits in u32");
            }
        }
        Ok(())
    }

    /// Detaches every child of `parent` and returns them in order.
    ///
    /// A document fragment inserts all of its children in one step, and
    /// removing them one at a time shifts the list for each of them, which
    /// costs the square of the child count. One call empties the list in one
    /// step. A `parent` with no child gives an empty list.
    pub fn take_children(&mut self, parent: NodeId) -> Vec<NodeId> {
        let Some(parent_index) = index(parent) else {
            return Vec::new();
        };
        let Some(parent_node) = self.nodes.get_mut(parent_index) else {
            return Vec::new();
        };
        let children = std::mem::take(&mut parent_node.children);
        for child in &children {
            if let Some(child_index) = index(*child)
                && let Some(child_node) = self.nodes.get_mut(child_index)
            {
                child_node.parent = None;
                child_node.position = 0;
            }
        }
        children
    }

    /// Replaces `old_child` with `new_child` in `parent`.
    ///
    /// The new child takes the position of the old one and must be unattached.
    /// It must not be the document root and must not be an ancestor of the
    /// parent. Replacing a node with itself changes nothing and succeeds.
    pub fn replace_child(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        old_child: NodeId,
    ) -> Result<(), DomError> {
        let old_index = index(old_child).ok_or(DomError::UnknownNode(old_child))?;
        if self.nodes.get(old_index).is_none() {
            return Err(DomError::UnknownNode(old_child));
        }
        let position = self.child_position(parent, old_child)?;
        if new_child == old_child {
            return Ok(());
        }

        let (parent_index, new_index) = self.check_attach(parent, new_child)?;
        self.nodes[parent_index].children[position] = new_child;
        self.nodes[new_index].parent = Some(parent);
        self.nodes[new_index].position = u32::try_from(position).expect("child count fits in u32");
        self.nodes[old_index].parent = None;
        self.nodes[old_index].position = 0;
        Ok(())
    }

    /// Copies `node`, and its descendants when `deep` is true, into a new
    /// detached node of the same document.
    ///
    /// The copy keeps the node kind: an element keeps its namespace, its name
    /// case and its attributes, and text, comments, doctype data and processing
    /// instructions keep their values. The returned node has no parent, so it
    /// must be attached before it joins the tree. The document root returns
    /// [`DomError::CannotCloneDocument`].
    pub fn clone_node(&mut self, node: NodeId, deep: bool) -> Result<NodeId, DomError> {
        if self.is_document_root(node) {
            return Err(DomError::CannotCloneDocument);
        }
        let node_index = index(node).ok_or(DomError::UnknownNode(node))?;
        let (data, children) = {
            let Some(source) = self.nodes.get(node_index) else {
                return Err(DomError::UnknownNode(node));
            };
            let children = if deep {
                source.children.clone()
            } else {
                Vec::new()
            };
            (source.data.clone(), children)
        };
        let cloned = self.insert(data);
        for child in children {
            let child_clone = self.clone_node(child, true)?;
            self.append_child(cloned, child_clone)?;
        }
        Ok(cloned)
    }

    /// Appends text, merging with a trailing text node when possible.
    ///
    /// Returns the text node identifier.
    pub fn append_text(&mut self, parent: NodeId, text: &str) -> Result<NodeId, DomError> {
        let parent_index = index(parent).ok_or(DomError::UnknownNode(parent))?;
        let Some(parent_node) = self.nodes.get(parent_index) else {
            return Err(DomError::UnknownNode(parent));
        };
        if !matches!(
            parent_node.data,
            NodeData::Document | NodeData::Element(_) | NodeData::TemplateContents
        ) {
            return Err(DomError::NotContainer(parent));
        }

        if let Some(&last) = parent_node.children.last() {
            if let Some(last_index) = index(last) {
                if let NodeData::Text(existing) = &mut self.nodes[last_index].data {
                    existing.push_str(text);
                    return Ok(last);
                }
            }
        }

        let child = self.create_text(text);
        self.append_child(parent, child)?;
        Ok(child)
    }

    /// Replaces the data of a text, comment or processing instruction node.
    ///
    /// Other node kinds keep their data, so they return
    /// [`DomError::NotCharacterData`].
    pub fn set_character_data(&mut self, node: NodeId, text: &str) -> Result<(), DomError> {
        let index = index(node).ok_or(DomError::UnknownNode(node))?;
        let Some(current) = self.nodes.get_mut(index) else {
            return Err(DomError::UnknownNode(node));
        };
        match &mut current.data {
            NodeData::Text(data) | NodeData::Comment(data) | NodeData::Cdata(data) => {
                *data = text.to_owned();
                Ok(())
            }
            NodeData::ProcessingInstruction(instruction) => {
                instruction.set_data(text);
                Ok(())
            }
            _ => Err(DomError::NotCharacterData(node)),
        }
    }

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
            element.insert_attribute(attribute);
        }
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

    /// Returns the text of the first `title` element of the page document.
    pub fn title(&self) -> Option<String> {
        self.title_of(self.root)
    }

    /// Returns the concatenated text of a node and its descendants.
    ///
    /// Comments, doctype data and processing instructions are ignored.
    pub fn text_content(&self, node: NodeId) -> Option<String> {
        self.node(node)?;
        let mut output = String::new();
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            let Some(current_node) = self.node(current) else {
                continue;
            };
            match &current_node.data {
                NodeData::Text(text) | NodeData::Cdata(text) => output.push_str(text),
                _ => {
                    for child in current_node.children.iter().rev() {
                        stack.push(*child);
                    }
                }
            }
        }
        Some(output)
    }

    /// Validates that `child` can be attached to `parent`.
    ///
    /// Returns the storage indexes of the parent and the child.
    fn check_attach(&self, parent: NodeId, child: NodeId) -> Result<(usize, usize), DomError> {
        let parent_index = index(parent).ok_or(DomError::UnknownNode(parent))?;
        let child_index = index(child).ok_or(DomError::UnknownNode(child))?;
        if self.nodes.get(parent_index).is_none() {
            return Err(DomError::UnknownNode(parent));
        }
        if self.nodes.get(child_index).is_none() {
            return Err(DomError::UnknownNode(child));
        }
        if self.is_document_root(child) {
            return Err(DomError::CannotAttachRoot);
        }
        if child == parent {
            return Err(DomError::Cycle);
        }
        if !matches!(
            self.nodes[parent_index].data,
            NodeData::Document | NodeData::Element(_) | NodeData::TemplateContents
        ) {
            return Err(DomError::NotContainer(parent));
        }
        if self.nodes[child_index].parent.is_some() {
            return Err(DomError::AlreadyAttached(child));
        }

        // A node with no children is nobody's ancestor, so the walk up from the
        // parent can be skipped. The parser attaches a new element to the
        // current element, which makes this the common case, and the walk would
        // cost one step per level of nesting.
        if !self.nodes[child_index].children.is_empty() {
            let mut ancestor = Some(parent_index);
            while let Some(current) = ancestor {
                if current == child_index {
                    return Err(DomError::Cycle);
                }
                ancestor = self.nodes[current].parent.and_then(index);
            }
        }
        Ok((parent_index, child_index))
    }

    /// Returns the position of `child` among the children of `parent`.
    fn child_position(&self, parent: NodeId, child: NodeId) -> Result<usize, DomError> {
        let parent_index = index(parent).ok_or(DomError::UnknownNode(parent))?;
        let Some(parent_node) = self.nodes.get(parent_index) else {
            return Err(DomError::UnknownNode(parent));
        };
        parent_node
            .children
            .iter()
            .position(|open| *open == child)
            .ok_or(DomError::NotAChild { parent, child })
    }

    fn insert(&mut self, data: NodeData) -> NodeId {
        let raw = self
            .nodes
            .len()
            .checked_add(1)
            .and_then(|count| u32::try_from(count).ok())
            .expect("document node limit (u32) exhausted");
        let id = NodeId::from_raw(raw).expect("document node identifiers start at one");
        self.nodes.push(Node {
            data,
            parent: None,
            position: 0,
            children: Vec::new(),
        });
        id
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

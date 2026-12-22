use super::{Document, index};
use crate::NodeId;
use crate::error::DomError;
use crate::node::{Node, NodeData};

impl Document {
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
        self.touch();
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
        self.touch();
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
        self.touch();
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
        if !children.is_empty() {
            self.touch();
        }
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
        self.touch();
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
                    self.touch();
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
                self.touch();
                Ok(())
            }
            NodeData::ProcessingInstruction(instruction) => {
                instruction.set_data(text);
                self.touch();
                Ok(())
            }
            _ => Err(DomError::NotCharacterData(node)),
        }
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

    pub(super) fn insert(&mut self, data: NodeData) -> NodeId {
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

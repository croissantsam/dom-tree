use super::Document;
use crate::NodeId;
use crate::error::DomError;
use crate::node::NodeData;

impl Document {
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
}

//! Document storage and tree mutations.

use crate::NodeId;
use crate::node::{Node, NodeData};

mod attr;
mod create;
mod mutate;
mod query;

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
#[derive(Clone, Debug)]
pub struct Document {
    nodes: Vec<Node>,
    root: NodeId,
    roots: Vec<Root>,
    revision: u64,
    quirks: bool,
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
            revision: 0,
            quirks: false,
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

    /// Returns a counter that grows with every tree or attribute write.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns `true` when the HTML parser read this document in quirks mode.
    pub fn quirks_mode(&self) -> bool {
        self.quirks
    }

    /// Notes the quirks mode that the HTML parser gave this document.
    pub fn set_quirks_mode(&mut self, quirks: bool) {
        self.quirks = quirks;
    }

    /// Marks the tree as changed after one write.
    pub(crate) fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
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
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

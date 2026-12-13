//! Errors from DOM tree mutations.

use crate::NodeId;
use std::error::Error;
use std::fmt;

/// A DOM mutation that would break the tree invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DomError {
    /// The node identifier is not in this document.
    UnknownNode(NodeId),
    /// The node cannot contain children, such as a text or comment node.
    NotContainer(NodeId),
    /// The child already has a parent.
    AlreadyAttached(NodeId),
    /// The document root cannot be attached as a child.
    CannotAttachRoot,
    /// The node is not a child of the given parent.
    NotAChild {
        /// Parent that was searched.
        parent: NodeId,
        /// Node that was not found among the children.
        child: NodeId,
    },
    /// The append would create a cycle.
    Cycle,
    /// The node is not an element.
    NotElement(NodeId),
    /// The node is not text, comment or processing instruction data.
    NotCharacterData(NodeId),
    /// The document root cannot be cloned into a detached node.
    CannotCloneDocument,
    /// The attribute name is empty.
    InvalidAttributeName,
}

impl fmt::Display for DomError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode(node) => write!(formatter, "unknown DOM node {node}"),
            Self::NotContainer(node) => write!(formatter, "DOM node {node} cannot have children"),
            Self::AlreadyAttached(node) => {
                write!(formatter, "DOM node {node} already has a parent")
            }
            Self::CannotAttachRoot => write!(formatter, "document root cannot be attached"),
            Self::NotAChild { parent, child } => {
                write!(formatter, "DOM node {child} is not a child of {parent}")
            }
            Self::Cycle => write!(formatter, "DOM mutation would create a cycle"),
            Self::NotElement(node) => write!(formatter, "DOM node {node} is not an element"),
            Self::NotCharacterData(node) => {
                write!(formatter, "DOM node {node} is not character data")
            }
            Self::CannotCloneDocument => formatter.write_str("the document root cannot be cloned"),
            Self::InvalidAttributeName => write!(formatter, "attribute name must not be empty"),
        }
    }
}

impl Error for DomError {}

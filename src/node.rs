//! Node data types stored by a [`Document`](crate::Document).

mod attribute;
mod data;
mod doctype;
mod element;
mod namespace;

pub use attribute::Attribute;
pub use data::{Node, NodeData, ProcessingInstruction};
pub use doctype::Doctype;
pub use element::{Element, ElementName};
pub use namespace::Namespace;

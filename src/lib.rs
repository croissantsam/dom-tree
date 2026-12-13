//! Arena-based document object model.
//!
//! Nodes live in one [`Document`] and are referenced by [`NodeId`]. Parent and
//! child links are explicit vectors; the tree uses no `Rc<RefCell>` and no
//! shared mutable state. Mutations go through `Document`, which keeps the tree
//! consistent.
//!
//! The document implements the `html5lib_parser::TreeSink` trait, so the HTML
//! parser fills it, and [`parse_document`] and [`parse_fragment`] run that
//! parser into a new document.
//!
//! This crate is a brick: one suite tests it alone, with no page and no
//! window.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod document;
mod error;
mod ids;
mod node;
mod parse;
mod sink;

pub use document::Document;
pub use error::DomError;
pub use ids::NodeId;
pub use node::{Attribute, Doctype, Element, Namespace, Node, NodeData, ProcessingInstruction};
pub use parse::{parse_document, parse_document_with, parse_document_with_scripts, parse_fragment};

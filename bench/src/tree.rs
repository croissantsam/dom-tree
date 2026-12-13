//! What a tree costs, apart from the parser.
//!
//! The attributes and the children of a node are the two reads a browser does
//! all the time. Each tree answers with its own primitive, because that is the
//! cost its user pays:
//!
//! | Tree | attribute | children |
//! |---|---|---|
//! | `dom-tree` | `Document::attribute` | `Node::children` |
//! | `RcDom` | `attrs.borrow()` find | `children.borrow()` |
//! | scraper | `Element::attr` | `NodeRef::children` |

use std::hint::black_box;
use std::time::{Duration, Instant};

use dom_tree::{Document, NodeData};
use html5ever::tendril::TendrilSink;
use markup5ever_rcdom::{Handle, NodeData as RcData, RcDom};

/// How long one operation runs, in seconds.
const RUN_SECONDS: f64 = 0.3;

/// Returns the average number of nanoseconds of one item, when one call
/// handles `count` items.
fn time(count: usize, mut call: impl FnMut()) -> f64 {
    // One warm pass, to fill the caches.
    call();
    let start = Instant::now();
    let mut calls = 0_u64;
    while start.elapsed() < Duration::from_secs_f64(RUN_SECONDS) {
        call();
        calls += 1;
    }
    let items = (calls as f64 * count.max(1) as f64).max(1.0);
    start.elapsed().as_secs_f64() / items * 1e9
}

/// Collects the identifiers of every element of a document.
fn elements(document: &Document) -> Vec<dom_tree::NodeId> {
    let mut found = Vec::new();
    let mut pending = vec![document.root()];
    while let Some(id) = pending.pop() {
        let Some(node) = document.node(id) else {
            continue;
        };
        if matches!(node.data(), NodeData::Element(_)) {
            found.push(id);
        }
        pending.extend(node.children().iter().copied());
    }
    found
}

/// Collects every element handle of a tree.
fn rc_elements(document: &RcDom) -> Vec<Handle> {
    let mut found = Vec::new();
    let mut pending = vec![document.document.clone()];
    while let Some(handle) = pending.pop() {
        if matches!(handle.data, RcData::Element { .. }) {
            found.push(handle.clone());
        }
        pending.extend(handle.children.borrow().iter().cloned());
    }
    found
}

/// Returns the cost of one attribute read and one children walk, on `dom-tree`.
#[must_use]
pub fn dom_tree(input: &str) -> (f64, f64) {
    let document = dom_tree::parse_document(input);
    let found = elements(&document);
    let count = found.len();
    let attribute = time(count, || {
        for id in &found {
            black_box(document.attribute(*id, "class"));
        }
    });
    let children = time(count, || {
        let mut count = 0;
        for id in &found {
            if let Some(node) = document.node(*id) {
                count += node.children().len();
            }
        }
        black_box(count);
    });
    (attribute, children)
}

/// Returns the cost of one attribute read and one children walk, on `RcDom`.
#[must_use]
pub fn rc_dom(input: &str) -> (f64, f64) {
    let document =
        html5ever::parse_document(RcDom::default(), html5ever::ParseOpts::default()).one(input);
    let found = rc_elements(&document);
    let count = found.len();
    let attribute = time(count, || {
        for handle in &found {
            if let RcData::Element { attrs, .. } = &handle.data {
                black_box(
                    attrs
                        .borrow()
                        .iter()
                        .find(|attribute| &*attribute.name.local == "class"),
                );
            }
        }
    });
    let children = time(count, || {
        let mut count = 0;
        for handle in &found {
            count += handle.children.borrow().len();
        }
        black_box(count);
    });
    (attribute, children)
}

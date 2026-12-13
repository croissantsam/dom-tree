//! Helpers of the WPT tree construction test.
//!
//! The test reads the html5lib `.dat` case files, parses each input into a
//! [`Document`](dom_tree::Document), and compares the dump of that document
//! with the expected dump of the case.

pub mod dat;
pub mod dump;

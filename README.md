# dom-tree

An arena-based DOM tree for an HTML parser, written in Rust with no unsafe code.

`dom-tree` is the second brick of the Zip engine: one crate, one conformance
suite, no page and no window. It stores the nodes that an HTML parser builds,
and it implements the `html5lib_parser::TreeSink` trait so the published parser
can fill it.

```rust
let document = dom_tree::parse_document("<p>Hi");
```

## What it has

- A document that owns its nodes. A node is a `NodeId`, a non-zero integer, so
  the tree uses no shared pointers.
- Elements with a namespace, an ordered attribute list, text, comments,
  doctypes, processing instructions and template contents.
- Two entry points: parse a document, or parse the content of a context
  element.

## The suite

The `tree-construction` tests of the Web Platform Tests, the html5lib `.dat`
files: 1,973 cases in 62 files. Each case gives an input and the tree it must
build. The test parses the input into a `Document` and compares the tree dump.

    cargo test

The suite is pinned. `tests/tree-construction/WPT-REVISION` names the revision.

## What it does not do

- No mutations from script, no events, no selectors. Those need a page.
- No encoding step on the input bytes. The caller decodes the bytes first.

## State

The tree, the sink and the parser entry points are in the brick. All 1,973
cases pass. The engine still uses its own copy of the tree; the move follows.

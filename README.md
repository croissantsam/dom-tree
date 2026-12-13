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

## Speed and memory against other trees

`bench/` parses the same inputs into three trees and keeps them. Run it with:

    cd bench && cargo run --release

Release build, best pass of a one second run, on an Apple Silicon laptop.

| Workload | dom-tree | html5ever + rcdom | scraper + ego-tree |
|---|---:|---:|---:|
| 1,973 WPT cases, us/case | 0.80 | 1.34 | 1.27 |
| news article, 78 KiB, us/case | 914 | 1,251 | 1,075 |
| 1,973 WPT cases, kept bytes/case | 918 | 1,333 | 1,485 |
| news article, kept bytes/case | 829,884 | 1,414,248 | 1,237,120 |
| news article, peak bytes/case | 830,181 | 1,415,016 | 1,237,888 |

The bench runs each measurement three times and reports the middle value.
The spread between the fastest and the slowest run is 2% or less, so a gap of
more than 4% is real on this machine.

- Against `html5ever` + `rcdom`: 1.67x faster per case, 1.45x fewer bytes kept.
- Against `scraper` + `ego-tree`: 1.57x faster per case, 1.62x fewer bytes kept.

| Read on the news article | dom-tree | rcdom |
|---|---:|---:|
| attribute by name, ns | 3 | 2 |
| children of a node, ns | 1 | 1 |

Each parser builds its own tree, so the first table measures the cost to parse
and keep a document, not the tree alone. `rcdom` reads an attribute through a
`RefCell`, which is the cost its user pays.

## What it does not do

- No mutations from script, no events, no selectors. Those need a page.
- No encoding step on the input bytes. The caller decodes the bytes first.

## State

The tree, the sink and the parser entry points are in the brick. All 1,973
cases pass. The engine still uses its own copy of the tree; the move follows.

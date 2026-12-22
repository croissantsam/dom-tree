# dom-tree

The second brick of the chain: the tree that the HTML parser builds.

## Rules

- Test first. A behaviour without a test is not done.
- Never edit `tests/tree-construction`. The suite is upstream data.
- The suite is the html5lib `.dat` cases, 1,973 cases in 62 files. Keep
  `FILES`, `CASES` and `SCRIPTED_CASES` in `tests/wpt.rs` exact.
- Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test`
  before a commit.
- The brick never depends on the engine. Its only dependency is the published
  `html5lib-parser`.
- Crate docs are denied when they are missing: `#![deny(missing_docs)]`.

## Performance and memory

The tree is one arena; keep nodes compact and avoid cloning documents or
subtrees. Keep test data and parser state bounded. Measure a tree change with
the html5lib suite and the parser benchmark before and after it.

## Testing discipline

- Run one affected html5lib case first, then the full 1,973-case suite before a
  commit; full WPT runs stay in CI or nightly.
- Track passed, failed, skipped and timed-out cases separately; never count a
  skipped or scripted case as passed.
- Never edit `tests/tree-construction`; fix the brick or record a known
  failure.
- Measure run time and memory when the tree or sink changes.

## Layout

- `src/document.rs`: the arena, the roots and the mutations.
- `src/node.rs`: the node data types and the read-only accessors.
- `src/sink.rs`: the `TreeSink` implementation for `Document`.
- `src/parse.rs`: `parse_document`, `parse_document_with`,
  `parse_document_with_scripts` and `parse_fragment`.
- `src/ids.rs`: `NodeId`, a non-zero integer.
- `tests/wpt.rs`: the suite. `tests/support/dat.rs` reads the case files,
  `tests/support/dump.rs` writes the expected tree format.

## What stays out

- Scripted mutations, events and selectors: they need a page.
- The byte decoder: the caller decodes the input first.
- The engine's XML entry points (`zip-dom/src/xml.rs`): no suite covers them.

scx-xml: bounded XML reader and writer on the standard library

Part of #431 (tracker #436).

## What changes and why

QIF (#434) and later 3MF are written in XML, and scx has no XML reader and keeps its list of outside crates empty. This adds `scx-xml`, a `[base]` crate with no dependencies, written from XML 1.0 (fifth edition) and Namespaces in XML 1.0 (third edition). It does not depend on `scx-flate`, the other crate of #431.

- `decode` turns UTF-8 or UTF-16 bytes into text and checks the declared encoding.
- `Reader` gives start, end, text and processing-instruction events with resolved names and a line and column. `resolve` reads values such as `xsi:type`; `skip_element` passes over an element.
- `Writer` writes compact or indented documents. The same calls give the same bytes, and text and attribute values read back as written.

The crate is added to `layers.txt`, the workspace, `scx-epoch`'s crate list, the README and the docs.

## Hostile input

- `<!DOCTYPE` is refused where it starts. Only the five predefined entities and character references are replaced.
- `Limits` bounds depth (256), attributes per element (256), name length (1024 bytes) and nodes (2^24). The caller can change each.
- Memory grows with the text read. Nothing recurses.

## Decisions to review

- A document type or another encoding is `Unsupported`, a broken document is `Refused`, a passed limit is `Exhausted`. The crate does not use `scx_num::ErrorKind`, so it stays free of scx dependencies.
- All text between two tags is one event, across comments and CDATA sections. Comments are not reported.
- Namespace declarations are not listed among the attributes. They count towards the attribute limit.
- UTF-16 without a byte order mark is read, although XML 1.0 requires the mark. A declared `UTF-16LE` or `UTF-16BE` must be the byte order of the bytes; `UTF-16` fits either.
- An indented document adds white space only to elements given no text. When text follows a child, the lines already added to that element are taken out again.
- `scx-xml` is listed among the kernel crates of `scx-epoch`, as `scx-dxf` is, so a change to it changes the results epoch.
- The damaged-input tests live in the crate, as no fuzz crate class exists.

## Tests

They cover references in text and attributes, a document type with nested entities, nesting one deeper than the limit with line and column, rebound namespaces, UTF-8 and UTF-16, each limit, every prefix and every flipped bit of a sample in three encodings, random markup, and random trees written and read back.

All runs are finished. Run on 4a5b89ed; the head 0e9b8dd1 only changes one line of `docs/api/scx-xml.md` after it:

- `cargo test -p scx-xml`: 41 tests and 2 doctests passed
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo clippy -p scx-xml --all-targets -- -D warnings`: passed
- `cargo xtask lint-static`: passed (no pin checkout, so derivation records were not compared)
- `cargo fmt --check -p scx-xml`: passed
- `cargo check -p scx-xml --target wasm32-unknown-unknown`: passed

`cargo clippy --workspace --all-targets -- -D warnings` passed on c0cd0ee2, before the review fixes. They change `scx-xml` only, which no other crate depends on.

Not run: the workspace's full test suite and `scx-difftest`.

## Limitations

No schema validation, no document types, no encodings other than UTF-8 and UTF-16. The writer builds the document in memory.

## Review findings

- 5050292954 (CodeRabbit, UTF-16 byte order): reproduced, fixed in b9e97a82, test `a_declared_byte_order_is_the_one_of_the_bytes`.
- 5050298501 (Codex, UTF-16 byte order): the same defect as 5050292954, fixed in b9e97a82.
- 5050292958 (CodeRabbit, white space before text that follows a child): reproduced, fixed in 4a5b89ed, test `text_after_a_child_takes_the_indentation_back`. The commit also stops a line end from being added to an element left empty by a refused call, test `an_element_left_empty_by_a_refused_call_stays_empty`.

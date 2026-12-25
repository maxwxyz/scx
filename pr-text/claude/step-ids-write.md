scx-step: write persistent identifiers, in edition 4 only

final: b19c4e24

Closes #429. Stacked on three PRs, which have to land first: #461 (`claude/step-ids-read` at 560c0edd, with #444 in it), #439 and #446 (`claude/step-export-omitted` at a20d18af). What this PR adds is the difference to those.

`WriteOptions::ids` lets a caller hand in UUIDs for a part's product and version, each use of a part in an assembly, its bodies, faces and edges, and its PMI records, with the relationships between UUIDs. The kernel carries them; it makes and hashes none.

## What changes

- Identifiers go where the CAx-IF practice 1.8 puts them: a product on its `PRODUCT_DEFINITION_SHAPE`, a version on its `PRODUCT_DEFINITION`, a use of a part on its `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, a body on its solids and surface model, a datum on its `DATUM_FEATURE` (or the size that is one), never on the `DATUM`.
- They are written after everything else, so all other entities keep their numbers. The file description names the practice, as it asks.
- **Edition (decision 3).** With none named, a file with identifiers is in edition 4, and `Written::needing` says what for. If the caller names a lower one, the file is in that one and every identifier and relationship is left out and listed.
- **What does not write (decision 4).** It is left out and listed in `Written::omitted` as `Omitted::Id`, by its place among those handed in and with a typed cause: text that is no UUID, a repeated UUID, a vertex, a face's centre, an identifier on nothing, on something not in the file or on a PMI record that was left out, and a circle of relationships. `plan` gives the same list before writing. `OnUnwritable::Refuse` refuses the file with the first one instead.
- An identifier that does not write asks for no edition. With none written, the file is the same bytes as without identifiers.

## Decisions

What stays must not change its meaning, so:

- An identifier on several items goes whole if one of them is not in the file. With fewer items it would read as if the others had been deleted.
- If a UUID is given twice, neither is written, since which one was meant is not known.
- Of relationships that form a circle, every one in the circle goes. Those that lead into it or out of it stay.

Also:

- `Written::omitted` goes by part. An identifier is listed under the part of the first item it was to stand on, and a relationship, which belongs to no part, under the root.
- The caller states version 4 or 5, and a digit in the text that disagrees is accepted. A UUID from another system must survive a re-export unchanged.
- An identifier on a whole sphere's seam has that edge written, as PMI on it does.

## Limits

- Not written: ordered lists, and identifiers on supplemental geometry, user-defined attributes and the lower frames of a composite tolerance.
- The practice wants `-` as the revision of a part without one. The revision is still written as given.
- The files were read back with this crate's reader only, and not run through a schema checker.

## Review findings

- 5052675005 (`ids.rs`, supplemental geometry on a complex aspect): correct, fixed in b19c4e24. A `SHAPE_ASPECT` that is also a `CHARACTERIZED_OBJECT` and nothing else now leads to its geometry. This is in the reading module of #461 and is fixed here so that #461 stays as reviewed.

## Checks

At b19c4e24: `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` passed, `--test ids` 26 passed, `--test write` 130 passed, 0 failed. The new test fails without the fix.

The last whole run was before that fix. At 42e6d5fb, with `SCX_CORPUS_CACHE` set and the NIST PMI files read:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- Every `scx-step` test program, unit tests included: 941 passed, 0 failed, 11 ignored (none of them added here).
- 15 of these are new, in `tests/write/ids.rs`. Identifiers on the parts and versions of an assembly, each use of a part (one part is used twice), bodies, a face, an edge and every PMI record are read back on what they were written on. A 20 x 30 x 10 box reads back its 21 identifiers, and made 25 long it has the same 21 on the matching faces, edges and dimension. For each way an identifier can fail, the file is byte for byte the one written with the listed identifiers taken out by hand, the plan gives the same list, and the strict option refuses with the first cause.

Issue #429 asks for refusals in editions 1 to 3 and for a repeated, malformed or misplaced identifier. Since the decisions of 24 December these are the behaviour of the strict option, and the default lists them.

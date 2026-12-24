scx-step: write persistent identifiers, in edition 4 only

Not final, keep in draft. The maintainers decided that an edition below the fourth, when the caller names it, leaves the identifiers out with a warning instead of refusing the file, and that without one the lowest edition that fits is used. The base for that is being built in `claude/step-export-edition`. This branch still refuses the file and still defaults to edition 1.

Closes #429. Base: `claude/step-ids-read`. It also contains `claude/step-export-edition` at 141cee0c (#439), which has to land first.

`WriteOptions::ids` lets a caller hand in UUIDs for a part's product and version, its faces and edges, and its PMI records, with the relationships between UUIDs. The kernel carries them; it makes and hashes none.

## What changes

- Identifiers go where the CAx-IF practice 1.8 puts them: a product on its `PRODUCT_DEFINITION_SHAPE`, a version on its `PRODUCT_DEFINITION`, a datum on its `DATUM_FEATURE` (or the size that is one), never on the `DATUM`.
- They are written after everything else, so all other entities keep their numbers. The file description names the practice, as it asks.
- What cannot be written refuses the file with `WriteError::Id`: an edition before the fourth, text that is no UUID, a repeated UUID in either case, a vertex, a face's centre, an identifier on nothing or on something not written, relationships that form a circle.
- With no identifiers handed in, the file is the same bytes as before.

## Decisions

- The caller states version 4 or 5, and a digit in the text that disagrees is accepted. A UUID from another system must survive a re-export unchanged.
- An identifier on a whole sphere's seam has that edge written, as PMI on it does.
- The PMI records are those of `scx_step::pmi`; this does not need `scx-pmi-model`.

## Limits

- Not written: ordered lists, and identifiers on occurrences, supplemental geometry, user-defined attributes and the lower frames of a composite tolerance.
- The practice wants `-` as the revision of a part without one. The revision is still written as given.
- `claude/step-export-omitted` conflicts with this in `write.rs` and `write/pmi.rs`. When they are joined, a PMI record that is left out must take its identifier with it; as written here, that identifier refuses the file.
- The files were read back with this crate's reader only, and not run through a schema checker.

## Checks

At f79ddd60, which merges the final reader (e683209a):

- `cargo xtask lint` (format, Clippy with `-D warnings`, layers, headers): passed.
- Every `scx-step` test program, unit tests included: 869 passed, 0 failed, 11 ignored (none of them added here). The crate has no doctests.
- 12 of these are new, in `tests/write/ids.rs`. A 20 x 30 x 10 box reads back its 21 identifiers, and made 25 long it has the same 21 on the matching faces, edges and dimension. Editions 1 to 3, a repeated UUID, one of 35 characters and one on a vertex are each refused with a cause of their own.

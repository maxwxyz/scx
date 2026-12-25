scx-step: corrections to what an import names as unused

Follows https://github.com/tangency-labs/scx/pull/459, which has to land first: this branch starts at its head `2dfe6b12`.

## What changes

Review findings on the warnings `ImportWarning::Unused`. No geometry changes, and nothing public does.

- A construction plane was not reported where a face lying on it is listed by itself and a body that was read has that face. What a body of the read is made of is now taken out before the search for what a record holds.
- A listed `PCURVE` and its listed two-dimensional curve gave two records. The search now goes through the `DEFINITIONAL_REPRESENTATION` between them, and they count as one.
- A curve in a representation that is only there to be placed was reported beside the `MAPPED_ITEM` that places it. The search now goes on into such a representation. One that a product or a representation relationship names too is a shape of its own, and what it lists still counts for itself.
- A document is used where the PMI read takes a part's dimensioning standard from it, of whatever kind the document is, and unused otherwise. Before, a `DOCUMENT_FILE` or `DOCUMENT_WITH_CLASS` was reported although it was read, and a document of any product went unreported although it was not.

The documents come from the PMI read's own search (`Reader::standards`), so the two cannot drift apart. An import now runs that search on every file, so it links the records by tables in place of a loop in a loop. Its result is the same.

## Limits

- A standard counts as used also where its part has no other PMI. The import does not know whether the caller reads the PMI.

## Merging

`claude/step-pmi-dimensions` rewrites the choice of the standard in the same function (`Standard::Other`, no standard of presentation), so `pmi.rs` conflicts there. Whichever lands second keeps that branch's choice, over the tables, and carries the document's id along with the standard.

`claude/step-construction-geometry` conflicts in `tests/unused.rs` only, where both add a test at the same place; both stay. That branch reads what a constructive geometry representation places, so in `what_a_mapped_item_places_counts_with_it` every expected group list becomes empty except the one of the item the part itself places. Tried on a local merge.

A probe merge with main `b5333a66`, `claude/step-cut-off-files`, `claude/step-attributes-read`, `claude/step-pmi-losses` and `claude/step-ids-read` has no conflicts.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050783818: fixed in `c0c70970`. Used records are taken out before `held` is computed; construction geometry stays in, used or not.
- 5050791054: fixed in `098ed31f`. `DEFINITIONAL_REPRESENTATION` is one of the kinds the search goes through. The other known kinds were gone through as well: a point on a curve or surface only lies on it and does not hold it.
- 5050791058: fixed in `a9980f3d`, and since `8ad43439` by the PMI read's own search, which asks for no kind of document.
- 5051121712: this is right and fixed in `8ad43439`. The exempt documents are those the PMI read takes a standard from. The fixture now has the whole chain of ISO 1101; the countercases are a document of no product, of a product that is no known standard (ISO 16792), applied to nothing or to something else, of a context no product definition has, and the second standard of one part.
- 5051402242: this is right and fixed in `9cc561ca`. The search goes on through a mapped shape or construction representation, also one mapped twice in a row or placing itself. A countercase keeps the curve of a representation the part has as well.

Each has a test that fails without its fix.

## Checks

final: `9cc561caca2184a275fbda094762bd8d7927797f`

All on `9cc561ca`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 858 passed, 0 failed, 11 ignored (none of the ignores is new). Among them `unused` (20 tests).
- `cargo test -p scx-p21`: 120 passed, 0 failed
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

Compared with `2dfe6b12`, four of the 33 NIST files now name documents, and none of the 123 STEP files in the repository changes. `nist_stc_07` names four standards; the PMI read takes ASME Y14.5-2009, and the other three are reported. `nist_ftc_07` and `nist_ftc_10` name ASME Y14.41 and `nist_ctc_05` ISO 16792, and the PMI read gives no standard for any of the three.

A made file of 800,000 records, with 200,000 documents applied to one context, was read in 0.6 s on `8ad43439`.

Not run: the tests of the other crates, and CI.

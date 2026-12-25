scx-step: corrections to what an import names as unused

Follows https://github.com/tangency-labs/scx/pull/459, which has to land first: this branch starts at its head `2dfe6b12`.

## What changes

Review findings on the warnings `ImportWarning::Unused`. No geometry changes, and nothing public does.

- A construction plane was not reported where a face lying on it is listed by itself and a body that was read has that face. What a body of the read is made of is now taken out before the search for what a record holds.
- A listed `PCURVE` and its listed two-dimensional curve gave two records. The search now goes through the `DEFINITIONAL_REPRESENTATION` between them, and they count as one.
- A curve in a representation that is only there to be placed was reported beside the `MAPPED_ITEM` that places it. The search now goes on into such a representation. One that a product or a representation relationship names too is a shape of its own, and what it lists still counts for itself.
- Geometry holds all it is made of, down to the points. The search ended at vertices, placements, vectors and the other kinds that are no curve or surface, so an edge and its end points in one construction list were several records. It now goes through every known kind of geometry and topology that refers to more of it (ISO 10303-42), and through the frames of views and symbols. None of them leads out of the geometry.
- A tessellated face no longer hides the exact face or surface it stands for (`geometric_link`), which it only points at.
- A document is used where the PMI read takes a part's dimensioning standard from it, of whatever kind the document is, and unused otherwise. Before, a `DOCUMENT_FILE` or `DOCUMENT_WITH_CLASS` was reported although it was read, and a document of any product went unreported although it was not.

The documents come from the PMI read's own search (`Reader::standards`), so the two cannot drift apart. An import now runs that search on every file, so it links the records by tables in place of a loop in a loop. Its result is the same.

## Limits

- A standard counts as used also where its part has no other PMI. The import does not know whether the caller reads the PMI.

## Merging

`claude/step-pmi-dimensions` rewrites the choice of the standard in the same function (`Standard::Other`, no standard of presentation), so `pmi.rs` conflicts there. Whichever lands second keeps that branch's choice, over the tables, and carries the document's id along with the standard.

`claude/step-pmi-losses` changes `standards` too: it finds the three kinds of links in complex records as well, and looks entities up by `find`. Whichever lands second keeps that way to gather the links, and from here the tables after it, the document's id beside the standard, and `standard_documents`. This merge was read, not built.

`claude/step-construction-geometry` conflicts in `tests/unused.rs` only, where both add tests at the same place; all of them stay. That branch reads what a constructive geometry representation lists, so `a_listed_item_holds_all_it_is_made_of` finds no group there. It needs another holder: `#50=GEOMETRIC_SET('',(#40));` in place of the representation, with `#18,#50,{listed}` as the items of the part, gives `[("geometric sets", 1, 50)]` in every row. Tried on a local merge: all 24 tests pass so, and the table still fails without the vertices.

A probe merge with main `b5333a66`, `claude/step-cut-off-files`, `claude/step-reference-count`, `claude/step-attributes-read` and `claude/step-ids-read` has no conflicts.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050783818: fixed in `c0c70970`. Used records are taken out before `held` is computed; construction geometry stays in, used or not.
- 5050791054: fixed in `098ed31f`. `DEFINITIONAL_REPRESENTATION` is one of the kinds the search goes through. A point on a curve or surface was left out then; it is defined by that curve or surface and holds it since `bcec701d`.
- 5050791058: fixed in `a9980f3d`, and since `8ad43439` by the PMI read's own search, which asks for no kind of document.
- 5051121712: this is right and fixed in `8ad43439`. The exempt documents are those the PMI read takes a standard from. The fixture now has the whole chain of ISO 1101; the countercases are a document of no product, of a product that is no known standard (ISO 16792), applied to nothing or to something else, of a context no product definition has, and the second standard of one part.
- 5051402242: this is right and fixed in `9cc561ca`. The search goes on through a mapped shape or construction representation, also one mapped twice in a row or placing itself. A countercase keeps the curve of a representation the part has as well.
- 5051577199: this is right and fixed in `bcec701d`, for every link and not only the vertices. The test has one row for each way geometry refers to geometry (46 rows, 30 of which failed before), and a second test keeps the list complete by the kinds' names. In the 156 STEP files of NIST and the repository, nothing that geometry refers to is left out except points, directions, contexts and the representation of a map, which `9cc561ca` covers.

Each has a test that fails without its fix.

## Checks

final: `bcec701dfe8d3c49701ddde2e2275dff069a0ccb`

All on `bcec701d`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 861 passed, 0 failed, 11 ignored (none of the ignores is new). Among them `unused` (23 tests).
- `cargo test -p scx-p21`: 120 passed, 0 failed
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

Compared with `2dfe6b12`, four of the 33 NIST files now name documents, and none of the 123 STEP files in the repository changes. `nist_stc_07` names four standards; the PMI read takes ASME Y14.5-2009, and the other three are reported. `nist_ftc_07` and `nist_ftc_10` name ASME Y14.41 and `nist_ctc_05` ISO 16792, and the PMI read gives no standard for any of the three.

A made file of 800,000 records, with 200,000 documents applied to one context, was read in 0.6 s on `8ad43439`. One with 100,000 edges on lines and their points in one construction list is read in 1.3 s and reported as 100,000 records.

Not run: the tests of the other crates, and CI.

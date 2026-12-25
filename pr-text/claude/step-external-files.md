scx-step: the external files a part names, as text the kernel never opens

Part of #430. Base: `main`. First of two stacked PRs; `claude/step-external-join` builds on this one.

## What changes and why

An assembly is often sent as a structure file that holds the products and placements and names one file per part. Until now a read of such a file gave parts with no bodies and nothing that says where they are.

`Part` gets one new field, `external_files`: the files the STEP file names for that part, in entity order of the records that give them; those of a managed document stand where the document is given to the part. The code is in a module of its own, `scx_step::external`. It follows the CAx-IF recommended practices for external references 3.1 (sections 5.2, 6.1, 6.2):

- a document given to a part, its version or its product by `APPLIED_DOCUMENT_REFERENCE` (or AP203's `CC_DESIGN_SPECIFICATION_REFERENCE`), or listed by `PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS`;
- file name and folder from `APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT` and `EXTERNAL_SOURCE`, falling back in the order section 5.2.3.1 gives;
- managed documents (`DOCUMENT_PRODUCT_EQUIVALENCE`);
- the document's id, its version, its type, its data format, and whether the file says the document defines the part's shape.

`external::named` gives each file of an assembly once, with the parts that name it and how often they are used.

**No file is opened.** `ExternalFile::location()` returns either `Location::Below(text)` or `Location::Marked { text, why }`. `../../x.stp` comes back unchanged and marked `Climbs`. Absolute paths, drives, servers, home folders, addresses, percent-encoded steps up, Windows device names (`NUL.stp`), control characters and empty names are marked too, the same on every system.

## Decisions

- A link is read only where both its ends are of the kinds it is for: document, part, managed document, shape. The table in the module's documentation lists them.
- Any `..` step is marked, also one that would stay inside the folder: links make a check on the text alone unsafe.
- Representations joined by plain relationships count as one shape, by the rule the bodies are placed with.
- Printouts (`'physical'`) and documents with only a title are not listed.
- The practices' own example in section 6.2 swaps the two ends of the document reference; both orders are read.
- A read follows at most 100,000 references and keeps at most 16 MiB of their text. Past that the rest is left out with `ImportWarning::ExternalFilesLeftOut`, never given half read.

- Only an identification whose role says it is a location gives a file name: the role of section 5.2.3.2, the digital ones of section 6.3.6.1 (`URL`, `FTP`, `Technical Data Package`), or no role at all. Other identifications, such as a PDM number, are ignored.
- A document that several parts share defines the shape of the part its `external definition` is tied to. If it is tied to no part's shape, it counts for all of them.
- The field is called `external_files`, not `external` as in the issue, because the module has that name.

## Limits

- For a managed document the version of the document product is not given, only a version of the file itself.
- The REFERENCE section of Part 21 edition 3 files, which names single entities in other files, is not read.
- A document linked only to a shape representation (`external definition`), and not to the product, is not listed.
- A document property given to a managed document as a whole (its data format, say) is not passed on to its files.
- `Part` has a new public field, so code that builds a `Part` literally must set it.
- `docs/api` is not regenerated: on `main` it is already behind the code for most crates.

## Review findings

- **5051945102**: Correct, fixed in `28238aed` (`abf404e9` only satisfies Clippy). Percent escapes that are a character in UTF-8 are undone before a location is judged, so `COM%C2%B2.stp` is marked `Device`. The text given back is unchanged, and escapes that are no text stay as they are. Test: `every_way_out_of_the_folder_is_marked`, with the new cases; it failed before.
- **5051738814**: Correct, fixed in `e87a2f20`. A representation is known by its attributes: it lists items. The links to one, whose names end the same way, list none. Test: `a_shape_is_a_representation`, now with five such links; it failed before.
- **5051598247** and **5051604119** (the same point): Correct, fixed in `4bce07ba`. An equivalence counts only if its other end is a product, a version or a definition. Test: `an_equivalence_with_what_is_no_product_gives_no_files`, which failed before.
- **5051604126**: Correct, fixed in `4bce07ba`. The module goes through the DATA sections once and looks up every entity in that one sorted list; it no longer calls `Exchange::get` at all, and `external/join.rs` never did. 20,000 empty sections with 60,000 entries took 4.9 s for the test program, now 0.3 s. Test: `many_data_sections_are_searched_once`.
- **5051478283**: Correct, fixed in `7e0ded04`, the other way round than by one more exclusion: a property, an equivalence or a reference is about a document only if its target is a document. Every link is now read only between the kinds of entity it is for, and the module's documentation has them as a table. Test: `a_link_with_an_end_of_another_kind_says_nothing_of_documents`, which failed before.
- **5051248227**: Correct, fixed in `8e61b83a`. A simple `PRODUCT_DEFINITION_SHAPE` states a document's `external definition` like the record it is a subtype of. Test: `subtypes_of_the_records_about_documents_are_read`, which failed before.
- **5051065357**: Correct, fixed in `3bb3f0f5`. The files given to all the products, versions and definitions that are one managed document, and to all of its equivalences, are now merged into one stream in the order of the records, so the limit keeps the first ones. Tests: `a_managed_documents_files_are_in_order_across_its_definitions` and `the_limit_keeps_a_managed_documents_first_files`; both failed before.

Found while reading the whole diff for the same kinds of fault:

- Every row of the table of links was held against the code, both ends, in `4bce07ba`. Besides the equivalence, the shape a property is linked to was not checked to be a representation (test `a_shape_is_a_representation`), and a definition's version and a version's product were taken for that whatever they were (test `an_equivalence_with_what_is_no_product_gives_no_files`).
- Two places were looser than that table and are fixed in `77fdf1bf`, with the same test: a property of another property counted as the part's shape, and a document could stand for a product version.
- The other records the module reads were checked for subtypes with it, in `8e61b83a` and by the same test: a document that is a `DOCUMENT_WITH_CLASS` and a source that is a `KNOWN_SOURCE` are read too, and a part's own shape that happens to be named `external definition` stays the part's shape.
- The files of a managed document whose product or version has no definition were lost. Fixed in `3bb3f0f5`; test `a_managed_document_without_a_definition_has_its_files`.
- A location that is a folder (`parts/`, `.`) counted as a file. It is now marked `Unnamed`. Fixed in `86813f11`; test `every_way_out_of_the_folder_is_marked`.

## Checks

At `abf404e9`, two commits after `e87a2f20` that change only how escapes in a location are undone, and its test:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_files`: 30 passed. The unit tests of `scx-step`: 152 passed.
- The whole `scx-step` tests were not repeated at this commit; the whole run is the one at `e87a2f20` below.

At `e87a2f20`, with `SCX_CORPUS_CACHE` set to the fetched `nist-pmi` and `mfcad` files:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_files` (new): 30 passed.
- The whole `scx-step` tests: all 43 test programs passed, 867 passed, 0 failed, 11 ignored.
- The whole `scx-p21` tests: 120 passed, 0 failed, at `0e7102c8`; that crate has no change in this PR.

Not run: `scx-difftest` tests, and the other crates' tests.

final: abf404e9

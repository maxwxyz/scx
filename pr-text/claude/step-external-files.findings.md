Review findings of PR 450 (branch `claude/step-external-files`), checked against the code at `641ba79f`. For answering the threads, not part of the PR text.

- **5050323934** (Runtime of repeated scans): Fixed in `0ec46998`. Reproduced: 30,000 references to a list of 100,000 `$` entries took 2.5 s for the test program, now 0.07 s. Each list is filtered once. Test: `a_long_list_that_names_no_file_is_read_once`.
- **5050297529** (Role of the identification): Fixed in `6bccf85e`. The role is read; a location wins over an identification with no role, and any other role is ignored. Test: `an_identification_in_another_role_is_no_file_name`.
- **5050323923** (Role of the identification (same)): Fixed in `6bccf85e`. The accepted roles are those of 3.1, sections 5.2.3.2 and 6.3.6.1, for digital files.
- **5050297530** (Equivalence to a definition): Fixed in `22631bd4`, in both the exclusion set and the expansion. Test: `a_managed_documents_files_are_the_parts`, now for product, version and definition.
- **5050323928** (Equivalence to a definition (same)): Fixed in `22631bd4`.
- **5050297534** (Order across both forms): Fixed in `8296ef13`: one stream of both forms. Test: `files_come_in_the_order_of_the_records_that_give_them`.
- **5050323926** (Order across both forms (same)): Fixed in `8296ef13`.
- **5050323912** (Physical file order): Not changed. `scx-p21` keeps instances sorted by id by design, and all it and `scx-step` list is in entity id order. The documentation was wrong to suggest otherwise; it now says entity order, in `8296ef13`, and the test writes the records out of order to pin it.
- **5050323906** (`~alice/model.stp`): Fixed in `f0f3af35`: a leading `~` is marked `Absolute`. A plain name that starts with `~` is marked too, which is the safe side. Test: `every_way_out_of_the_folder_is_marked`.
- **5050323916** (Complex document references): Fixed in `c71998d6`, also for complex identification assignments, which had the same fault. Test: `complex_instances_are_read_as_simple_ones`.
- **5050323941** (`defines_shape` of a shared document): Fixed in `496fc8ce`: the flag is set for the part whose shape the property is tied to, or for every part when it is tied to none. Test: `a_shared_document_defines_the_shape_it_is_tied_to`.

Also added, because the issue asks for them and the first version lacked them: id and version (`32176032`) and each file once with its users (`2cd1f4ea`). `37569ee1` only satisfies Clippy.

## Second round, checked against `37569ee1`

- **5050459654** (Identification roles read again): Fixed in `5f31fec8`, for both identification handlers. Reproduced: 24.6 s for the test program, now 0.07 s. The text of a shared `EXTERNAL_SOURCE` had the same fault and is fixed with it. Test: `a_long_text_shared_by_many_records_is_read_once`.
- **5050490091** (Identification roles read again (same)): Fixed in `5f31fec8`: a role is classified once per role entity.
- **5050459659** (Shape link through a property): Fixed in `4d2554d7`, for a plain `PROPERTY_DEFINITION` of the part and for one of the part's `PRODUCT_DEFINITION_SHAPE`. Test: `a_shared_document_defines_the_shape_it_is_tied_to`, now with four forms of the link, complex instances among them.
- **5050490087** (Shape link through a property (same)): Fixed in `4d2554d7`.
- **5050459663** (File appended after an interrupted shape check): Fixed in `ac01e97f`: the file is left out and `ExternalFilesLeftOut` says so. Test: `a_file_whose_shape_is_not_decided_within_the_limit_is_left_out`.
- **5050490095** (File appended after an interrupted shape check (same)): Fixed in `ac01e97f`. The check now looks through the shorter of the two lists of shapes, so the example with 100,000 other shapes is decided in one look. Test: `a_part_of_one_shape_is_found_among_very_many`.
- **5050490080** (Complex `DOCUMENT_PRODUCT_EQUIVALENCE`): Fixed in `6d52c438`. Test: `complex_instances_are_read_as_simple_ones`.

Found while looking for the same kinds of fault, all in `6d52c438`: a complex `DESCRIPTIVE_REPRESENTATION_ITEM` (the data format) and a complex product version were not read, and a reference written the other way round was read only from a definition, not from a version or a product. `a189382d` only satisfies Clippy.

Head of this round: `a189382d` (whole `scx-step` tests: all 43 test programs passed, 854 passed, 0 failed, 11 ignored)

## Third round, checked against `a189382d`

Each new test failed before its fix.

- **5050599178**: Fixed in `6dd7156a`. A plain `PROPERTY_DEFINITION` now makes a representation a part's shape only through a `SHAPE_DEFINITION_REPRESENTATION`, for a property of the part and for one of its shape. Test: `an_ordinary_propertys_representation_is_no_shape`.
- **5050658734**: Fixed in `a60ebb3b`. The ownership index now uses the same plain relationships as the walk of the bodies (`plain_links`, shared with `Walk::closure`), so joined representations are one shape; one joined with a transformation is not. Test: `a_representation_joined_to_a_parts_shape_is_that_shape`.
- **5050658741**: Fixed in `14e3093b`. A managed document's files are found through both forms, given to its definition, its version or its product, and are the referring part's, never the document's own. Tests: `a_managed_document_given_its_files_by_reference` and `references_to_a_documents_many_definitions_are_bounded`.
- **5050658749**: Fixed in `0e7102c8`. Device names are marked with the new `Mark::Device` in any folder, in any case and with any extension, and on every system alike, so a file reads the same everywhere. Test: `every_way_out_of_the_folder_is_marked`.
- **5050490099**: Already fixed in `6d52c438`: the inherited name is read from `REPRESENTATION_ITEM`, and the value is the descriptive record's own. Test: `complex_instances_are_read_as_simple_ones`.

Found with it, in `0e7102c8`: every percent-encoded ASCII character is undone before a location is checked, not only the four that mattered so far, so `%4eUL.stp` and an encoded control character are marked too.

Head of this round: `0e7102c8` (whole `scx-step` tests with the corpus: all 43 test programs passed, 858 passed, 0 failed, 11 ignored; `scx-p21`: 120 passed; `cargo xtask lint` passes)

## Maintainer's request

- "A part we write with a PMI standard lists no external file.": added in `de213939` as `a_part_written_with_a_standard_names_no_external_file` in `crates/scx-step/tests/write/pmi.rs`. It passed without a change to the code. The writer gives the standard to the part's tolerancing context, not to the part; the test also moves the reference to the part itself, where the standard is a title with no location and is still not listed.

## Fourth round, checked against `de213939`

- **5051065357**: Correct, fixed in `3bb3f0f5`. The files given to all the products, versions and definitions that are one managed document, and to all of its equivalences, are now merged into one stream in the order of the records, so the limit keeps the first ones. Tests: `a_managed_documents_files_are_in_order_across_its_definitions` and `the_limit_keeps_a_managed_documents_first_files`; both failed before.

## Fifth round, checked against `86813f11`

- **5051248227**: Correct, fixed in `8e61b83a`. A simple `PRODUCT_DEFINITION_SHAPE` states a document's `external definition` like the record it is a subtype of. Test: `subtypes_of_the_records_about_documents_are_read`, which failed before.
- The other records the module reads were checked for subtypes with it, in `8e61b83a` and by the same test: a document that is a `DOCUMENT_WITH_CLASS` and a source that is a `KNOWN_SOURCE` are read too, and a part's own shape that happens to be named `external definition` stays the part's shape.

## Sixth round, checked against `8e61b83a`

- **5051478283**: Correct, fixed in `7e0ded04`, the other way round than by one more exclusion: a property, an equivalence or a reference is about a document only if its target is a document. Every link is now read only between the kinds of entity it is for, and the module's documentation has them as a table. Test: `a_link_with_an_end_of_another_kind_says_nothing_of_documents`, which failed before.
- Two places were looser than that table and are fixed in `77fdf1bf`, with the same test: a property of another property counted as the part's shape, and a document could stand for a product version.

## Seventh round, checked against `77fdf1bf`

- **5051598247** and **5051604119** (the same point): Correct, fixed in `4bce07ba`. An equivalence counts only if its other end is a product, a version or a definition. Test: `an_equivalence_with_what_is_no_product_gives_no_files`, which failed before.
- **5051604126**: Correct, fixed in `4bce07ba`. The module goes through the DATA sections once and looks up every entity in that one sorted list; it no longer calls `Exchange::get` at all, and `external/join.rs` never did. 20,000 empty sections with 60,000 entries took 4.9 s for the test program, now 0.3 s. Test: `many_data_sections_are_searched_once`.
- Every row of the table of links was held against the code, both ends, in `4bce07ba`. Besides the equivalence, the shape a property is linked to was not checked to be a representation (test `a_shape_is_a_representation`), and a definition's version and a version's product were taken for that whatever they were (test `an_equivalence_with_what_is_no_product_gives_no_files`).

## Eighth round, checked against `4bce07ba`

- **5051738814**: Correct, fixed in `e87a2f20`. A representation is known by its attributes: it lists items. The links to one, whose names end the same way, list none. Test: `a_shape_is_a_representation`, now with five such links; it failed before.

## Ninth round, checked against `e87a2f20`

- **5051945102**: Correct, fixed in `28238aed` (`abf404e9` only satisfies Clippy). Percent escapes that are a character in UTF-8 are undone before a location is judged, so `COM%C2%B2.stp` is marked `Device`. The text given back is unchanged, and escapes that are no text stay as they are. Test: `every_way_out_of_the_folder_is_marked`, with the new cases; it failed before.

final: abf404e9

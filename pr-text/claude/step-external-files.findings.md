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

**final:** `a189382d` (whole `scx-step` tests: all 43 test programs passed, 854 passed, 0 failed, 11 ignored)

scx-step: complete geometric tolerances, read and written

A tolerance read from a file kept its kind, value, datums and Ⓜ or Ⓛ. Free state, tangent plane, projected zones, values per unit, unequally disposed profiles and the other datum modifiers had no place in the record: an import could only name them as lost, and an export could not write them. Now each has one, is read and is written back.

Base branch: `main`, merged in at 3d2378fa. The fields are in modules of `scx_step::pmi`, beside those of #445.

**What a tolerance holds now** (CAx-IF PMI practice 4.1)
- All 34 tolerance modifiers and all 22 datum modifiers, datum modifiers with a value, and any unknown word as it is.
- Every zone form of Table 13 by its name, and any other name as it is.
- Projected zones, zones that are not uniform, and the planes a zone lies by.
- A value per length, square, circle or rectangle; an unequal disposition; an upper limit; a tolerance of the whole part ("all over").
- A centre of several faces, such as a slot's middle plane or the axis of a hole in halves, as one item. A feature can also be a group of centres, and two centres of one group may share faces.

A plain tolerance is still written as the same single instance.

**In the NIST AP242 files**
- 360 of 362 tolerances are read, 348 before: ten are on the centre of two faces and two are all over. Datums stay at 102 of 102 and datum targets at 21 of 21.
- The 24 modifiers, 27 projected zones, 5 values per unit and 3 unequal dispositions are in the records, and none is left in the list of losses.

**How it fits what is on main**
- What a record cannot hold is still named as a `Loss` and the record stays. Of Ⓜ and Ⓛ on one tolerance the first is held and the other named, as before; so is an upper limit that is not above the value.
- What contradicts itself in a record given to the writer does not write, with a typed cause, and is left out or refuses the file as the caller chose.
- A tolerance asks for the edition of AP242 that has its words, read off the four long forms: 19 of the 34 modifiers and nine zone names need edition 2, words that came later need edition 4.
- Entities that are read now are no longer listed as content no reader takes.

**Changes for callers**
- `Tolerance::material` and `DatumRef::material` are now `modifiers`; the method `material()` gives Ⓜ or Ⓛ. `Tolerance::new` and `DatumRef::new` fill in the rest.
- `Item`, `On`, `FileItem` and `Zone` are no longer `Copy`: a centre of several faces holds a list and a zone may hold a name. Most of the edits to existing tests are the `.clone()` this needs.
- `Zone::Width` now only means that the file names no zone. `is_diameter()` and `is_spherical_diameter()` cover the names that mean ⌀ and S⌀.

**Decisions to look at**
- Ⓐ: the schema asks for a feature of the part in editions 2 and 3 and for a centre of symmetry in edition 4. So Ⓐ on faces asks for edition 2 and on a centre for edition 4. A file of edition 4, named or taken there because another tolerance needs it, leaves Ⓐ on faces out and lists it (`step_pmi_modifier_rule`), or is refused where the caller asks for that. This is the one case where a file with no edition named leaves something out for its edition. A tolerance no edition holds takes the file to none.
- Two words in the practice's table differ from the AP242 schema. The schema's are written and both are read.
- The centre of several faces is written only for cylinders about one axis or faces on two parallel planes. Anything else does not write.
- A record holds at most 64 modifiers, projections and planes, because a file's tolerances share them. The rest is named as lost.
- Tolerances may share a zone, and its projections a feature of many faces. Each zone is read once, and the faces handed to the tolerances count against the budget the read already had for losses. A tolerance past it has none of its zone's projections and planes; they are named as lost.
- Edition 4 has `EACH_RADIAL_ELEMENT`, `EACH_ELEMENT` and `INDIVIDUALLY` on a group of features only, one of them at most. On several items such a group is written in every edition. `Tolerance::element_sizes` says how many items each element has, so two slots of two faces stay two elements; it is empty where each item is one. Elements that share an item cannot be told apart in the record and are named (`Loss::Elements`). Two of the three on one tolerance, the last two on a single item, and Ⓐ on several centres or on the whole part fit no edition that has them and do not write.
- A centre of several faces needs two faces or more, each once, and a zone name or an unknown word has at most 200 bytes. Others would read back as something else, so they do not write.
- An affected plane on a part without a body, or with bodies that have no face, leaves its tolerance out; the rest of the file is written.

**Limits**
- `EACH_RADIAL_ELEMENT` on a single item is written on a plain feature, which is right in editions 1 to 3. A file of edition 4 leaves it out and lists it, as that edition's group needs two components.
- A tolerance still copies all items of its own feature, as on main: many tolerances on one feature of many faces are not within the budget.
- A zone definition's `boundaries`, which the practice says is not used, are named as lost and not held.
- Still only named as lost: runout, directed and oriented zones, the offset of a projected zone, and cylindrical or spherical unit areas.
- Still skipped: a common datum with a modifier on the whole compartment.
- Neither read nor named: a tolerance's description text.
- Changed test expectations: the tests that listed these things as lost now expect them in the record, and the NIST read counts went up.

**Checks** at the head 21a31a13
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static` pass.
- With the NIST files present, the library tests of `scx-step` and the test programs `write`, `unused`, `validation_outcomes`, `external_join`, `external_files`, `ids` and `products`: 503 passed, 0 failed. The other test programs were not run again at this commit.
- `the_elements_a_modifier_takes_one_by_one_keep_their_faces` and `an_affected_plane_on_a_part_without_a_body_is_left_out`, which has a body without a face now, fail without their fixes. `elements_that_share_a_face_are_said` is new.

**Checks** at 52d893e9
- `cargo clippy -p scx-step --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static` pass.
- `cargo test -p scx-step --lib --test write` with the NIST PMI corpus files: 190 and 155 passed, 0 failed. The new test `what_edition_4_has_a_rule_against_is_left_out_of_it` fails without the fix.

**Checks** at c3405e03
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo xtask` `lint-static`, `layers`, `located` and `headers` pass.
- The whole tests of `scx-step` and the crates that use it, `cargo test -p scx-step -p scx-iges -p scx-cadir -p scx-rig -p scx-epoch -j 4 --no-fail-fast` with the NIST PMI corpus files: 1383 passed, 0 failed, 9 ignored.
- Among them: a written file for each modifier and zone name with its edition, the issue's eleven named NIST values, and the test asked for in review, `parts_with_the_same_datum_letters_keep_their_own_datum_systems` in `crates/scx-step/tests/write/tolerances.rs`.
- The tolerances of the 17 NIST files are written again and read back equal in what they say, but not on the files' own bodies: the test puts each on one face of a block in place of its items. Centres are written and read back in a test on bodies of its own. The NIST tests pass without checking anything where `SCX_CORPUS_CACHE` is not set.
- For the budget of shared zones, `boundaries`, a projection's feature found in part, centres that share a face, and a chain of 100,000 features there is a test each that failed before its fix.
- Not run: the tests of `scx-difftest`, and the crates that are workspaces of their own (`scx-lab`, `scx-bench`, `scx-pin-record`).

Closes https://github.com/tangency-labs/scx/issues/423

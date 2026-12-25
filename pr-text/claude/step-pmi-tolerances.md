scx-step: complete geometric tolerances, read and written

A tolerance read from a file kept its kind, value, datums and Ⓜ or Ⓛ. Free state, tangent plane, projected zones, values per unit, unequally disposed profiles and the other datum modifiers had no place in the record: an import could only name them as lost, and an export could not write them. Now each has one, is read and is written back.

Base branch: `main`, merged in at 3d2378fa. The fields are in modules of `scx_step::pmi`, beside those of #445.

**What a tolerance holds now** (CAx-IF PMI practice 4.1)
- All 34 tolerance modifiers and all 22 datum modifiers, datum modifiers with a value, and any unknown word as it is.
- Every zone form of Table 13 by its name, and any other name as it is.
- Projected zones, zones that are not uniform, and the planes a zone lies by.
- A value per length, square, circle or rectangle; an unequal disposition; an upper limit; a tolerance of the whole part ("all over").
- A centre of several faces, such as a slot's middle plane or the axis of a hole in halves, as one item. A feature can also be a group of centres.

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
- `Zone::Width` now only means that the file names no zone. `is_diameter()` and `is_spherical_diameter()` cover the names that mean Ø and SØ.

**Decisions to look at**
- Ⓐ: the schema asks for a feature of the part in editions 2 and 3 and for a centre of symmetry in edition 4. So Ⓐ on faces asks for edition 2 and on a centre for edition 4. In a file named edition 4, Ⓐ on faces is written against that rule.
- Two words in the practice's table differ from the AP242 schema. The schema's are written and both are read.
- The centre of several faces is written only for cylinders about one axis or faces on two parallel planes. Anything else does not write.
- A record holds at most 64 modifiers, projections and planes, because a file's tolerances share them. The rest is named as lost.

**Limits**
- Still only named as lost: runout, directed and oriented zones, the offset of a projected zone, and cylindrical or spherical unit areas.
- Still skipped: a common datum with a modifier on the whole compartment.
- Neither read nor named: a tolerance's description text.
- Changed test expectations: the tests that listed these things as lost now expect them in the record, and the NIST read counts went up.

**Checks**
- At the head 24fc01ee: `cargo fmt --all --check`, `cargo xtask lint-static` and `cargo clippy --workspace --all-targets -- -D warnings` pass, and `cargo test -p scx-step --test validation_outcomes`: 24 passed, 0 failed.
- At fc37fb21, which differs from the head in a helper function of that one test program only: the whole tests of `scx-step` and the crates that use it, `cargo test -p scx-step -p scx-iges -p scx-cadir -p scx-rig -p scx-epoch -j 4 --no-fail-fast` with the NIST PMI corpus files: 1375 passed, 0 failed, 9 ignored. `cargo xtask layers` and `cargo xtask located` pass.
- Among them: a written file for each modifier and zone name with its edition, the issue's eleven named NIST values, all tolerances of the 17 files written and read back equal, and the test asked for in review, `parts_with_the_same_datum_letters_keep_their_own_datum_systems` in `crates/scx-step/tests/write/tolerances.rs`. The NIST tests pass without checking anything where `SCX_CORPUS_CACHE` is not set.
- Not run: the tests of `scx-difftest`, and the crates that are workspaces of their own (`scx-lab`, `scx-bench`, `scx-pin-record`).

Closes https://github.com/tangency-labs/scx/issues/423

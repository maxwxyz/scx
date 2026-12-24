scx-step: complete geometric tolerances, read and written

A tolerance read from a file kept its kind, value, datums and Ⓜ or Ⓛ. Free state, tangent plane, projected zones, values per unit, unequally disposed profiles and the other datum modifiers had no place in the record, so they were lost on import and could not be exported. Now each of them has one, is read and is written back.

Base branch: `claude/pmi-model-crate`. `claude/step-pmi-losses` (#421) is merged in, so that one should land first; its lists of what an import loses are the measure here.

**What a tolerance holds now** (CAx-IF PMI practice 4.1)
- All 34 tolerance modifiers and all 22 datum modifiers, datum modifiers with a value, and any unknown word as it is.
- Every zone form of Table 13 by its name, and any other name as it is.
- Projected zones, zones that are not uniform, and the planes a zone lies by.
- A value per length, square, circle or rectangle; an unequal disposition; an upper limit; a tolerance of the whole part ("all over").
- A centre of several faces, such as a slot's middle plane or the axis of a hole in halves, as one item. A feature can also be a group of centres.

A plain tolerance is still written as the same single instance.

**In the NIST AP242 files**
- 360 of 362 tolerances are read, 348 before: ten are on the centre of two faces and two are all over. Datums stay at 102 of 102 and datum targets at 21 of 21.
- The 24 modifiers, 27 projected zones, 5 values per unit and 3 unequal dispositions are in the records, and none is left in the lists of #421.

**Changes for callers**
- `Tolerance::material` and `DatumRef::material` are now `modifiers`; the method `material()` gives Ⓜ or Ⓛ. `Tolerance::new` and `DatumRef::new` fill in the rest.
- `Item`, `On` and `FileItem` are no longer `Copy`, because a centre of several faces holds a list.
- `Zone` is no longer `Copy` either, and `Zone::Width` now only means that the file names no zone. `is_diameter()` and `is_spherical_diameter()` cover the names that mean Ø and SØ.

**Decisions to look at**
- A tolerance that contradicts itself, such as Ⓜ with Ⓛ or an upper limit below its value, is refused by the writer and skipped by the reader, with the same typed cause. Before, the reader kept the first of the two material modifiers.
- Two words in the practice's table differ from the AP242 schema. The schema's are written and both are read.
- The centre of several faces is written only for cylinders about one axis or faces on two parallel planes. Anything else refuses the file with a cause.
- Some zone names and modifiers came with later editions of AP242. They are written as given, whatever edition the file declares.
- A record holds at most 64 modifiers, projections and planes, because a file's tolerances share them. The rest is listed as lost.

**Limits**
- Still only named as lost: runout, directed and oriented zones, the offset of a projected zone, and cylindrical or spherical unit areas.
- Still skipped: a common datum with a modifier on the whole compartment.
- Neither read nor named: a tolerance's description text.
- Changed test expectations: the tests from #421 that listed these things as lost now expect them in the record, and the NIST read counts went up.

**Checks**
- At the head 13a9de52: `cargo fmt --all --check`, `cargo xtask lint-static`, `cargo xtask layers` and `cargo clippy --workspace --all-targets -- -D warnings` pass. `cargo test -p scx-step --test write` with the NIST PMI corpus files: 85 passed, 0 failed.
- At b8f8b407, which differs from the head in one added test and a research note only: `cargo test -p scx-pmi-model -p scx-step -p scx-epoch -j 4 --no-fail-fast` with the NIST files: 868 passed, 0 failed, 11 ignored (they were ignored before).
- Asked for in review: `parts_with_the_same_datum_letters_keep_their_own_datum_systems` in `crates/scx-step/tests/write/tolerances.rs`. Two parts with datum `A` and different modifiers, and a third with the first one's modifiers, each keep their own datum system, in the file and as read back. It passed without a change to the writer.
- Among them: a written file for each modifier and zone name, the issue's eleven named NIST values, and all tolerances of the 17 files put on a face of a block, written and read back equal. The NIST tests pass without checking anything where `SCX_CORPUS_CACHE` is not set.
- Not run: the tests of the other crates, and the crates that are workspaces of their own.

Closes https://github.com/tangency-labs/scx/issues/423

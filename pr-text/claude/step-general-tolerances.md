scx-step: general tolerances are written and read

Part of #425 (its third pull request). Stacked on #455, on `main` at 3d2378facc.

- **Whole part:** `Pmi::overall` holds the geometric tolerances of all of the part, on its `PRODUCT_DEFINITION_SHAPE` (PMI practice 4.1, section 6.3). The two in the NIST files, in `ftc_07` and `ftc_10`, were skipped before and are now read.
- **Unless otherwise specified:** `Pmi::unspecified` holds the tolerances of every face that no other tolerance names. The writer collects the faces into a group. `check_unspecified` reports a face that is missing or named twice.
- **Standard and class:** `Pmi::general` holds the general tolerances of the dimensions: a standard such as ISO 22081 or ISO 2768-1 as a document, a class as text, and optionally a table of values (section 4.1; ISO/TS 10303-1052).

**Decisions**
- A face whose own tolerance does not write stays out of the group. A general tolerance in its place would be another requirement.
- A general geometric tolerance to a datum that is left out goes with it, as other tolerances do.
- A face that only a frame below a tolerance of the whole part names is left out of the group too.
- A face with a tolerance of any kind is left out of the group, as the issue's box has it. Section 6.3 of the practice leaves out only faces with a tolerance of the same type.
- The practice gives the group no mark, so the writer names it `unless otherwise specified`.
- Tolerances of the whole part have a list of their own, because every record of `Pmi::tolerances` has at least one item. Both new lists count as geometric tolerances.
- A general tolerance that cannot be read whole is skipped whole, with its cause. Half a table would give a dimension the wrong tolerance. That includes a table or standard the file refers to and does not have, and a standard without a name.
- A cell with decimal places and no deviations follows Figure 3 of the practice. Rules WR3 and WR4 of the 2014 edition of the module ask a cell for more than that.
- The NIST census test adds the tolerances of the whole part to its sum. Its expected values are unchanged.

**Changes to what `main` has**
- `the_nist_files_say_what_the_records_do_not_hold` counts the two tolerances of a whole part where it counted them as skipped for having no items. Its expected numbers are unchanged.
- The table of general tolerances and its document are no longer reported as unused content.
- `RecordIds` has the entities of both new lists of geometric tolerances.

**Checks of the issue**

| Case | Result |
|---|---|
| Box with a flatness on one face and a general profile tolerance: the group holds the other 5 faces | met, `the_faces_without_a_tolerance_are_the_groups` |
| "All over" with a value is on the whole part (point 7) | met, `a_tolerance_of_the_whole_part_is_on_its_shape` |
| A face missing or named twice is reported (point 8) | met, in the same test as the box |
| A standard and a class are a document and text (point 9) | met, `general_tolerances_read_back_as_they_were_written` |

**Limits**
- A note on a general tolerance is not written. Both are properties in the file, and the practice has no form for a note on a property. The note is left out and listed in `Written::omitted`.
- `Pmi::standard`, which `main` has already, still reads the standard's product and edition only from simple instances. `Pmi::general` reads both forms.
- Another system's "unless otherwise specified" group has no mark, so it reads as an ordinary tolerance of its faces and is not checked.
- No NIST file has a table of general tolerances, so files made in the tests check that part.

**Integration**
- `value` in `crates/scx-step/src/pmi/generals.rs` calls `Reader::unit_scale`, which #537 removes. The two merge without a text conflict, but do not compile together. Once #537 is in, this one call needs `scx_p21::units::unit_factor`.
- That call should check the kind it returns: `UnitKind::Length` for a length measure, `UnitKind::Angle` for an angle measure. This PR adds no other call of `unit_scale`.

**Shared round trip (asked for in review)**

`each_part_of_an_assembly_gets_its_own_notes_symbols_and_general_tolerances_back` in `crates/scx-step/tests/write/assembly.rs` covers all three pull requests (2480de1b). It has two parts of the same block, so only the file's structure tells their faces apart. Each part has its own notes, symbol and general tolerances, and the first is placed twice, once turned. Each part gets its own back, once: on its file entities, on its own imported body, and in a second file written from what came back.

The test found a fault. `check_unspecified` held a part's general tolerance against every imported body, so in an assembly it reported the other part's faces as missing. It now takes the indices of the part's own bodies (50724bca).

**Changed since 98addad0** (1dff6b6f, with c267fc46 of #455 and 215b90c4 of #454 merged in)
- A face that a frame below a tolerance of the whole part names is not in the "unless otherwise specified" group.
- `check_unspecified` reports faces of the frames below too, where another tolerance names them or a frame names them twice.
- A cell whose range or deviations are the wrong way round is skipped on reading, by the check the writer uses.

**Validation**
- Whole tests of `scx-step`, `scx-iges`, `scx-cadir` and `scx-rig`, with the NIST files in place: 1425 passed, 0 failed, 9 ignored (1dff6b6f).
- Clippy for all targets of `scx-step`, warnings as errors: clean (1dff6b6f).
- `step_replay` of `scx-difftest`: passed (1dff6b6f).
- Format, `cargo xtask lint` and Clippy over the whole workspace: clean (1dff6b6f).

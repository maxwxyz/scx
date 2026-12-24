scx-step: general tolerances are written and read

Part of #425 (its third pull request). Stacked on `claude/step-symbol-texts`.

- **Whole part:** `Pmi::overall` holds the geometric tolerances of all of the part, on its `PRODUCT_DEFINITION_SHAPE` (PMI practice 4.1, section 6.3). The two in the NIST files, in `ftc_07` and `ftc_10`, were skipped before and are now read.
- **Unless otherwise specified:** `Pmi::unspecified` holds the tolerances of every face that no other tolerance names. The writer collects the faces into a group. `check_unspecified` reports a face that is missing or named twice.
- **Standard and class:** `Pmi::general` holds the general tolerances of the dimensions: a standard such as ISO 22081 or ISO 2768-1 as a document, a class as text, and optionally a table of values (section 4.1; ISO/TS 10303-1052).

**Decisions**
- A face with a tolerance of any kind is left out of the group, as the issue's box has it. Section 6.3 of the practice leaves out only faces with a tolerance of the same type.
- The practice gives the group no mark, so the writer names it `unless otherwise specified`.
- Tolerances of the whole part have a list of their own, because every record of `Pmi::tolerances` has at least one item. Both new lists count as geometric tolerances.
- A general tolerance that cannot be read whole is skipped whole, with its cause. Half a table would give a dimension the wrong tolerance.
- A cell with decimal places and no deviations follows Figure 3 of the practice. Rules WR3 and WR4 of the 2014 edition of the module ask a cell for more than that.
- The NIST census test adds the tolerances of the whole part to its sum. Its expected values are unchanged.

**Checks of the issue**

| Case | Result |
|---|---|
| Box with a flatness on one face and a general profile tolerance: the group holds the other 5 faces | met, `the_faces_without_a_tolerance_are_the_groups` |
| "All over" with a value is on the whole part (point 7) | met, `a_tolerance_of_the_whole_part_is_on_its_shape` |
| A face missing or named twice is reported (point 8) | met, in the same test as the box |
| A standard and a class are a document and text (point 9) | met, `general_tolerances_read_back_as_they_were_written` |

**Limits**
- Another system's "unless otherwise specified" group has no mark, so it reads as an ordinary tolerance of its faces and is not checked.
- No NIST file has a table of general tolerances, so files made in the tests check that part.

**Shared round trip (asked for in review)**

`each_part_of_an_assembly_gets_its_own_notes_symbols_and_general_tolerances_back` in `crates/scx-step/tests/write/assembly.rs` covers all three pull requests (2480de1b). It has two parts of the same block, so only the file's structure tells their faces apart. Each part has its own notes, symbol and general tolerances, and the first is placed twice, once turned. Each part gets its own back, once: on its file entities, on its own imported body, and in a second file written from what came back.

The test found a fault. `check_unspecified` held a part's general tolerance against every imported body, so in an assembly it reported the other part's faces as missing. It now takes the indices of the part's own bodies (50724bca).

**Checks that ran**
- On 2480de1b, the head:
  - `cargo test -p scx-step --test write` with the NIST corpus: 81 passed.
  - `cargo test -p scx-step --lib`: 152 passed. `cargo test -p scx-pmi-model`: 16 passed.
  - `cargo xtask lint`: passed. `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- On 9c5c414f, before the last two commits: the whole tests of `scx-step` and `scx-pmi-model` with the NIST corpus, 872 passed, none failed, 11 ignored (none of them new). They were not repeated in whole, because the later change to the library is confined to `check_unspecified`, which only the `write` tests call.

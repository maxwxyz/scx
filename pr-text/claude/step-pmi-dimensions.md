scx-step: complete PMI dimensions, read and written

Part of #436. Closes #424.

**Stacked** on #467 (`claude/step-pmi-tolerances`, #423), which lands first. This branch contains it at 21a31a13, and main at 3d2378fa.

A dimension used to keep its value, its deviations and whether it is basic or reference. Everything else a file says of it was dropped on import and could not be exported. Now the record has fields for it, the reader fills them and the writer writes them, following the CAx-IF recommended practice 4.1 (RP).

## What changes

| | RP 4.1 | in the record |
|---|---|---|
| the 24 modifiers of Table 8, any other words kept as text | 5.3 | `Dimension::modifiers` |
| number format of the value, of each deviation and of each limit | 5.4 | `Formats`, `Limit::format` |
| angle of one feature, or of a pattern of them, with its side | 5.1.6 | `Size::Angle(side)` |
| size or distance along a path | 5.1.7 | `Dimension::path` |
| `maximum`, `minimum`, `average` | 5.2.2 | `Dimension::bound` |
| limits written as values | 5.2.4 | `Dimension::range` |
| independency or envelope on one dimension | 5.2.1 | `Dimension::principle` |
| no nominal value | 5.2.1 | `Dimension::value` is an `Option` |
| a standard the practice does not name | 4 | `Standard::Other` |

`Dimension::extremes` gives the smallest and largest value, whichever way a dimension states them. `Dimension::new` makes a plain one. The code is in modules of its own: `pmi/dimensions.rs`, `pmi/dimension_modifier.rs`, `pmi/format.rs` and `write/pmi/dimensions.rs`.

## Decisions

- **A format carries its unit.** 0.425 in with three decimals is 10.795 mm, and three decimals of a millimetre would say something else. A value with a format in inches is written in inches again. Without a format, or with one in millimetres, everything is written in millimetres and radians as before. A format never rounds the value.
- **Formats of deviations** are `MEASURE_QUALIFICATION`s of plain measures, as the schema allows no representation item there (`measure_qualification` WR2, RP Figure 19).
- **A dimension without a nominal value** is read with its limits. Writing it is refused (`step_pmi_no_value`), because the practice always asks for the value.
- **ASME Y14.5-2018** reads as text. The practice has no agreed text for it, so the part is written without a standard, as before, and `Omitted::Standard` now says so.
- **An angle of one feature is a `Size`**, so patterns and datum features work as for any other size. NIST's one `ANGULAR_SIZE` (ctc_04 #19921) is a pattern of 30.
- **A fit written in one word** (`'G6','hole',''`, NIST ftc_10) reads as `G` and `6`.
- `Between` is not a modifier (RP 6.4.3). If a file has it as a note, it is kept as text.

- **Every dimension is in edition 1 of AP242.** The entities, enumerations and selects used are in all four long forms with the same attributes. Only the validation property on a size asks for edition 2, as before.

- **Bounds.** Dimensions may share values and compounds of notes, so a record holds at most 64 notes, of each compound those among its first 64 items. A note or a standard of more than 200 bytes is not cut short: the note is named (`Loss::DimensionNote`), the standard's document is reported as not used, and the writer refuses such a modifier (`step_pmi_dimension_modifier`). Each value representation is read once, however many dimensions share it.

## API changes

`Dimension::value` is an `Option<f64>`, `Dimension` has new fields, `Size` has the variant `Angle`, and `Standard` is no longer `Copy`.

## NIST files

| | result |
|---|---|
| dimensions read | 268 of 268 (262 of 267 before; the angle of ctc_04 was not in that count) |
| without a nominal value | 5, kept |
| modifiers | 7, on the files the issue names |
| basic / reference | 6 / 9 |
| ISO 286 classes | 6 |
| value ranges / principles | 35 / 4 |

Two figures of the issue count entities of the files, not values of dimensions:

- **334 number formats** are all `VALUE_FORMAT_TYPE_QUALIFIER`s. 226 of them are on dimensions and are read; as some are shared, they give 414 formatted values. The others are on tolerances and are not read here.
- **9 qualifiers of Table 6** are all `TYPE_QUALIFIER`s. 3 are of Table 6 and are read. The other 6 are ctc_05's `designed`, which is not in the table; where one is on a dimension it is listed as a loss.

The test checks both the entity counts and what the dimensions hold.

## What the reader still says

The entries of `Loss` for what the records now hold no longer appear for a dimension that is read. As for tolerances, a dimension that is skipped has everything but its qualifier said in `Skipped::lost`.

- `Loss::ValueRange` stands for a limit that is neither in the record's `Range` nor given by its deviations: one in the other kind of unit, or another value where a limit is stated twice.
- `Loss::NumberFormat` is new: a form that is not in Table 9, or a unit scx has no name for.
- `unused.rs`: an `ANGULAR_SIZE`, the two `..._WITH_PATH` and the number formats and type qualifiers of dimensions are used now. A number format on a tolerance's value is still named, as no record holds it.
- `plan` lists `Omitted::Standard` too.

## Limits

- Not read: the orientation of a distance (RP 5.1.3) and a part's default decimal places (RP 4.1).
- The angle selection of an `ANGULAR_LOCATION` is not kept. The writer derives it from the value, as before.
- Number formats of geometric tolerances are not in the records.

## Tests that changed

Tests in `tests/write/losses.rs` took as their example of a loss something a dimension now holds: a modifier, a principle, a range, an angular size, a path. They now check that the record holds it, with the same input and values, and that a skipped dimension still says it. The limits stated twice are checked value by value: each one is held, given by the deviations, or said.

## Checks

At 6363d891:

- With the NIST files present, the library tests of `scx-step` and the test programs `write`, `unused`, `validation_outcomes`, `external_join`, `external_files`, `ids` and `products`: 526 passed, 0 failed. The other test programs were not run again at this commit.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.
- `a_note_too_long_to_keep_is_said_and_not_cut_short`, `a_shared_compound_is_not_gone_through_for_each_dimension` and the new cases on long standards in `another_standard_is_text_and_is_not_written` and `a_document_no_standard_is_read_from_is_reported` fail without the fixes.

At c4c5ff3b, before those fixes, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 1377 passed, 0 failed, 10 ignored.
- The tests of `scx-iges` and `scx-cadir`, which use `scx-step`: 41 and 48 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

What was written before keeps its bytes: `a_file_asked_for_no_edition_is_the_one_written_before_there_were_editions` compares a plate with PMI with the file main's writer made, and `a_plain_dimension_is_written_as_before` one dimension entity by entity.

Not run: `scx-difftest` and `scx-rig` beyond Clippy, and the crates that are workspaces of their own (`scx-bench`, `scx-lab`, `scx-pin-record`). `docs/api` is not regenerated.

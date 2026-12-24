scx-step: complete PMI dimensions, read and written

Part of #436. Closes #424.

**Stacked** on #445 (`scx-pmi-model`), #444 (named losses) and `claude/step-pmi-tolerances` (#423, at 13a9de52). Those land first. This branch contains all three, #444 up to 6391844b, and merges with each without a conflict. The tolerances branch does not have the later commits of #444 (after 271cc866) yet and conflicts with them in `pmi/losses.rs`; the merge commit 563eaece here has a resolution.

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

`Dimension::extremes` gives the smallest and largest value, whichever way a dimension states them. `Dimension::new` makes a plain one. The code is in modules of its own: `pmi/dimensions.rs`, `write/pmi/dimensions.rs`, and `dimension_modifier` and `format` in `scx-pmi-model`.

## Decisions

- **A format carries its unit.** 0.425 in with three decimals is 10.795 mm, and three decimals of a millimetre would say something else. A value with a format in inches is written in inches again. Without a format, or with one in millimetres, everything is written in millimetres and radians as before. A format never rounds the value.
- **Formats of deviations** are `MEASURE_QUALIFICATION`s of plain measures, as the schema allows no representation item there (`measure_qualification` WR2, RP Figure 19).
- **A dimension without a nominal value** is read with its limits. Writing it is refused (`step_pmi_no_value`), because the practice always asks for the value.
- **ASME Y14.5-2018** reads as text. The practice has no agreed text for it, so the part is written without a standard, as before, and `Omitted::Standard` now says so.
- **An angle of one feature is a `Size`**, so patterns and datum features work as for any other size. NIST's one `ANGULAR_SIZE` (ctc_04 #19921) is a pattern of 30.
- **A fit written in one word** (`'G6','hole',''`, NIST ftc_10) reads as `G` and `6`.
- `Between` is not a modifier (RP 6.4.3). If a file has it as a note, it is kept as text.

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

## Limits

- Not read: the orientation of a distance (RP 5.1.3) and a part's default decimal places (RP 4.1).
- The angle selection of an `ANGULAR_LOCATION` is not kept. The writer derives it from the value, as before.
- Number formats of geometric tolerances are not in the records.

## Checks

At 563eaece, with the NIST files present:

- `cargo test -p scx-pmi-model -p scx-step`, run in parts (library, every test program, documentation): 886 passed, 0 failed, 11 ignored. This includes `coil_groove_tip_chamfer` and `coil_groove_tip_feet`.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At 5185df0f, which adds one test here and one of #423 and changes no code: the `write` test program (108 passed, 0 failed), Clippy for both crates, format and `lint-static`, all clean. The test here is `a_part_in_inches_and_one_in_millimetres_each_keep_their_unit_and_decimals` in `crates/scx-step/tests/write/dimensions.rs`: one file with a part in inches and one in millimetres, each with a value and two deviations. It checks the numbers, units and formats in the file itself, on the imported bodies, and once more after those are written again. It fails if the writer drops the unit.

At f8662300, since which the writer has not changed: three files (a part with every kind of record, the same with validation properties, and one plain dimension) written by main at 3e3dc893 and by this branch are identical byte for byte.

Six tests that #444 added take as their example of a loss something the records hold since #423. They now use one the records do not hold, and check the same thing.

The generated API reference (`docs/api`) is not updated. `cargo xtask api --check` fails on main at 3e3dc893 with the same 109 unresolved links as here.

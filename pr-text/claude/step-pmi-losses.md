scx-step: a PMI import names every modifier, zone and note it does not keep

Closes https://github.com/tangency-labs/scx/issues/421

Branch `claude/step-pmi-losses`, head `271cc866b61f0ff717ceddb39014e440e800869e`, based on `main` at `3e3dc89396f2a5fd5b38f0728e25533565440f47`. Not stacked.

## The fault

`scx_step::pmi::read` listed the entities it skipped, but a record it did read lost in silence what it has no field for: a projected zone, a free state, a unit basis, a statistical size. A zone form with an unknown name was read as a width. `ANGULAR_SIZE`, sizes along a path, a `GEOMETRIC_TOLERANCE` without a kind, notes and drawn callouts were not mentioned at all.

## What changes

This only makes losses visible. Nothing more is kept than before, except the zone names and datum ids below, and Ⓜ or Ⓛ written without its list, as in the recommended practice's own examples.

- `Read::partial`: one `Partial { entity, lost: Loss }` for each thing a record that was read does not hold, with its numbers where the file has them (a projected zone's length, a unit basis's size). The code is a new module, `src/pmi/losses.rs`.
- `Skipped::lost`: the same for an entity that was skipped. `Read::losses()` runs over both.
- New causes in `Skip`: `Kind(name)` for a dimension or tolerance without a record here, `Notes(n)` and `Callouts(n)` with one entry each for the file.
- Zone names of the CAx-IF recommended practice 4.1, Table 13: `within a circle` and `within a cylinder` are Ø, `within a sphere` is SØ, the names between lines or surfaces are a width. Any other name is the new `Zone::Unknown` and one entry.
- Datums keep the id of their `DATUM` (`Datum::entity`), and datum references, sizes and targets name it. Two datums of a part with the same letters are one entry.
- `on_bodies` takes the `Read` and returns `OnBodies`: each part on the bodies, and both lists.
- Research note 100, slice 12.

**Public API.** `on_bodies` has a new signature. `Datum`, `DatumRef`, `Dimension`, `Target`, `Skipped` and `Read` have new fields, `Zone` a new variant, and `Skipped` is no longer `Eq` (it holds lengths). For PMI that is made and not read, the new ids are `None`; the writer goes by the letters as before.

## Decisions

- Losses on skipped entities are listed as well. In `stc_07` all 8 projected zones hang on tolerances that are skipped (a centre of several faces), so the counts of the issue only come out with them. They are in `Skipped::lost`, so `partial` stays a list of records that were read.
- Three things the issue does not name turned up in the NIST files and are listed too: a dimension's limits given as a range of values (`ValueRange`), a value qualifier such as `maximum`, and a tolerance principle such as `independency`. Any other record of a complex instance or zone definition is listed by its entity name (`Entity`); the NIST files have none.
- A zone form named `unknown`, or with an empty name, is `Zone::Unknown` without an entry: the file says no more than that.
- The lists are bounded, as records share zones and datum systems: 64 losses for a record, 200 characters for a text, and for a file as many losses as it has entities and 1024 more. What is past that is one `Loss::More` for each record.

## Worth a look

35 dimensions in the NIST files (`ctc_01` 2, `ftc_07` 1, `stc_07` 32) state an upper and a lower limit beside the nominal value and no `PLUS_MINUS_TOLERANCE`. They still read as dimensions without a tolerance; now each is an entry.

## Limits

- Not named: the description text of a tolerance (`stc_07` has 7 such as `4 COPLANAR SURFACES`), the angle selection of an `ANGULAR_LOCATION`, a file's general tolerances, `MEASURE_QUALIFICATION` on a limit, and annotations outside a callout (the tessellated ones of the `ftc_08` `-tg` file).
- An entry names its record by the file's entity id. Of the records themselves only datums carry that id.
- `docs/04-decisions.md` and `docs/api/` are not edited.

## Checks

The 17 AP242 files of the NIST PMI corpus, each file checked by `the_nist_files_say_what_the_records_do_not_hold`:

| What | Number |
| --- | --- |
| Tolerance modifiers but Ⓜ and Ⓛ | 24 (free state 14, tangent plane 6, separate requirement 2, statistical 2) |
| Projected zones | 27 |
| Unit basis | 5 |
| Unequally disposed | 3 |
| Dimension modifiers | 7 (statistical 3, continuous feature 2, controlled radius 2) |
| `ANGULAR_SIZE` | 1 (`ctc_04` #19921) |
| Notes | 96 |
| Drawn callouts | 840 |
| Records read, as before | 102 datums, 262 dimensions, 348 tolerances, 21 targets |
| Skipped before and still | 21 (12 centres of several faces, 5 without a value, 4 without an item) |

`ctc_04` #18891 is reported with a zone projected by 50 mm (#18897), `ftc_07` #14257 with a circular unit area of 25.4 mm. Each single change on a small file written by hand gives exactly one entry, and a file scx writes with a record of every kind gives two empty lists.

No expected value of an existing test was changed. Expected datums gained the id of the `DATUM` in the file under test, and calls follow the new `on_bodies`.

Run at `271cc866`, with the NIST files present:

- `scx-step`, library unit tests: 152 passed, 0 failed.
- `scx-step`, all 41 integration test programs: 694 passed, 0 failed, 11 ignored (all of them ignored before this change). The 41 PMI tests of the `write` program are among them, and so are `coil_groove_tip_chamfer` and `coil_groove_tip_feet`.
- `cargo test -p scx-step --doc`: passed, the crate has no doctests.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check` and `xtask lint-static` (conflicts, layers, headers, test programs): passed.

The test programs were built by `cargo test -p scx-step -j 4`; most were then started side by side and not in one Cargo run. Not run: the tests of any other crate.

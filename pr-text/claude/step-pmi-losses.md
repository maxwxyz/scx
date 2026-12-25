scx-step: a PMI import names every modifier, zone and note it does not keep

Closes https://github.com/tangency-labs/scx/issues/421

Branch `claude/step-pmi-losses`, head `03a74c20c496158a89d0a5e9c2496414f7bd8e63`, based on `main` at `3e3dc89396f2a5fd5b38f0728e25533565440f47`. Not stacked.

## The fault

`scx_step::pmi::read` listed the entities it skipped, but a record it did read lost in silence what it has no field for: a projected zone, a free state, a unit basis, a statistical size. A zone form with an unknown name was read as a width. `ANGULAR_SIZE`, sizes along a path, a `GEOMETRIC_TOLERANCE` without a kind, notes and drawn callouts were not mentioned at all.

## What changes

This only makes losses visible. Nothing more is kept than before, except the zone names and datum ids below, Ⓜ or Ⓛ written without its list, as in the recommended practice's own examples, a common datum with an empty list of modifiers, and the same entities written as complex instances (next to last item).

- `Read::partial`: one `Partial { entity, lost: Loss }` for each thing a record that was read does not hold, with its numbers where the file has them (a projected zone's length, a unit basis's size). The code is a new module, `src/pmi/losses.rs`.
- `Skipped::lost`: the same for an entity that was skipped. `Read::losses()` runs over both.
- New causes in `Skip`: `Kind(name)` for a dimension or tolerance without a record here, `Notes(n)` and `Callouts(n)` with one entry each for the file.
- Zone names of the CAx-IF recommended practice 4.1, Table 13: `within a circle` and `within a cylinder` are Ø, `within a sphere` is SØ, the names between lines or surfaces are a width. Any other name is the new `Zone::Unknown` and one entry.
- Datums keep the id of their `DATUM` (`Datum::entity`), and datum references, sizes and targets name it. Two datums of a part with the same letters are one entry.
- `on_bodies` takes the `Read` and returns `OnBodies`: each part on the bodies, and both lists.
- A datum, a datum system and its references, a value and its notes, a location, a datum target and the links between them are read alike as simple and as complex instances. Before, a complex `DATUM_SYSTEM` gave a tolerance without datums in silence, a complex `APPLIED_DOCUMENT_REFERENCE` or `DOCUMENT_PRODUCT_EQUIVALENCE` a part without its standard, and the others were skipped. Of an id that two `DATA` sections define, the first is read, as references find it.
- Research note 100, slice 12.

**Public API.** `on_bodies` has a new signature. `Datum`, `DatumRef`, `Dimension`, `Target`, `Skipped` and `Read` have new fields, `Zone` a new variant, and `Skipped` is no longer `Eq` (it holds lengths). For PMI that is made and not read, the new ids are `None`; the writer goes by the letters as before.

## Decisions

- Losses on skipped entities are listed as well. In `stc_07` all 8 projected zones hang on tolerances that are skipped (a centre of several faces), so the counts of the issue only come out with them. They are in `Skipped::lost`, so `partial` stays a list of records that were read.
- Three things the issue does not name turned up in the NIST files and are listed too: a dimension's limits given as a range of values (`ValueRange`, unless the nominal value and its deviations give the same limits to 1e-6 mm or rad), a value qualifier such as `maximum`, and a tolerance principle such as `independency`. Any other record of a complex instance or zone definition is listed by its entity name (`Entity`); the NIST files have none.
- A zone form named `unknown`, or with an empty name, is `Zone::Unknown` without an entry: the file says no more than that.
- The lists are bounded, as records share zones and datum systems: 64 losses for a record, 200 characters for a text, and for a file as many losses as it has entities and 1024 more. What is past that is one `Loss::More` for each record. The work is bounded as well: a read looks at 16 members of the lists that records share for each loss it may list.

## Worth a look

35 dimensions in the NIST files (`ctc_01` 2, `ftc_07` 1, `stc_07` 32) state an upper and a lower limit beside the nominal value and no `PLUS_MINUS_TOLERANCE`. They still read as dimensions without a tolerance; now each is an entry.

## Limits

- Of several values, items of one name or tolerance ranges of one dimension the last is read, as before, and the others are not named. No NIST file has such a dimension.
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

Run at `03a74c20`, with the NIST files present:

- All tests of `scx-step`, the two long coil groove programs included: 872 passed (155 unit tests, 717 in 41 integration programs), 0 failed, 11 ignored. The ignored ones were there before this PR.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` and `cargo run -p xtask -- lint-static`: passed.

For comparison, `45f209cd` gave 863 passed, 0 failed, 11 ignored. The 9 tests more are those of the rounds after it.

Not run: the tests of any other crate.

## Review findings

Third round, on `c8154b07`:

- **5051065728**: Fixed in `18bd26b3`. `datum_ref` and `datum_letters` read the identification in one place, so a reference to a complex `DATUM` is read with its letters and entity id. A `DATUM` with an empty identification still does not drop the tolerance, and a `COMMON_DATUM` stays skipped, as it is two datums. Test: `a_reference_to_a_datum_written_as_a_complex_instance_is_read`.
- **5051065734**: Fixed in `83136108`. The index of names takes the first definition of an id, as `Exchange::get` does. The reader's index, its records, the duplicate letters, notes and callouts now walk `in_id_order` too, as they had the same fault. Test: `an_id_defined_twice_is_its_first_definition`.

Found in the same way when reading the whole diff again, each with a test that failed before:

- `2321af71`: a complex `DATUM_SYSTEM`, compartment or element, and a datum system or compartment written without its list. The first gave a tolerance without datums and no entry. Test: `a_datum_system_is_the_same_in_each_way_it_is_written`.
- `ca2ec5d3`: complex notes and compounds of a dimension's value, and qualifiers that are neither a type nor a number of digits. Test: `a_dimensions_notes_are_the_same_in_each_way_they_are_written`.
- `b277265c`: complex locations, datum targets and the relationship to a target's feature. Test: `a_location_and_a_target_are_the_same_in_each_way_they_are_written`.
- `45f209cd`: a complex `ANGULAR_SIZE` is skipped by its kind, and a skipped tolerance of a kind without a record counts for the number the file states. Tests: `a_size_as_an_angle_has_one_cause_in_each_way_it_is_written`, `a_skipped_record_counts_for_the_figure_the_file_states`.

Fourth round, on `45f209cd`:

- **5051228270**: Fixed in `f50f34bb`. Whether an entity is a dimension is told by its own records and no longer by a linked value, so one skipped with `NoValue` names its other records in `Skipped::lost`. Test: `a_dimension_skipped_for_having_no_value_says_its_other_records`.
- **5051228274**: Fixed in `7ed07f28`. Reader and writer both hold signed deviations from the nominal value, as in RP 4.1 section 5.2.3 (the lower one usually negative), so the limits held are the nominal value plus each deviation. `ValueRange` is an entry where a stated limit is not that value to 1e-6. A class of fit has no numbers to compare with, so limits beside one are an entry too. Test: `limits_as_values_are_said_where_the_deviations_do_not_give_them`.
- **5051228277**: Fixed in `bc224159`. The scan for standards takes the first definition of an id. So do the two scans for the figures a file states, in `counts` and `elements`, which had the same fault. Test: `what_a_second_definition_of_an_id_says_of_the_part_is_not_read`.

Found in the same way:

- `034b0068`: the usage that names an aspect's items, the representation of a placed target and the document of a standard as complex instances. Test: `the_links_of_the_pmi_are_the_same_in_each_way_they_are_written`.
- `91018de9`: a target's `movable direction` as a complex instance was left out in silence and is now read. One with another count of ratios than three was left out as well; the target is now skipped as `Broken`, as with a ratio that is no number. Test: `a_targets_movable_direction_is_never_left_out`.

Fifth round, on `91018de9`. These three are about time, which the testing guide keeps out of tests, so the times are measured outside of them (test build, one machine, best of three):

- **5051382332**: Fixed in `6727a67a`. The limits are borrowed from the file, and a fit's class is copied only into a dimension that is read. 4000 skipped sizes on one fit with 1 MiB of text: 193 ms before, 5.7 ms after. Test: `the_class_of_a_fit_is_the_files_own_text`.
- **5051394106**: Fixed in `3598decd`. The reader keeps the one id space it walks and finds every entity in it by one binary search, so no lookup of its own goes through the sections any more. The search for datums with the same letters uses the instance at hand. 8000 sections without PMI: 71 ms before, 1.8 ms after; with an `ANGULAR_SIZE` in each: 141 ms and 2.3 ms. Test: `an_entity_is_found_as_the_exchange_finds_it` (the lookup finds the same as `Exchange::get`; it says nothing of the time).
- **5051394114**: Fixed in `95d8dc97`. Kinds of dimension that are not read go through `skip`, and the composite relationships are kept by their upper frame, as each tolerance went through all of them too. `counts::check` had the same fault for each skipped relationship. 32000 angular sizes beside 32000 relationships in a cycle: read 360 ms before, 33 ms after; check 180 ms and 24 ms. With tolerances in place of the sizes: read 691 ms and 48 ms. A tolerance below such a dimension was also skipped with the dimension's kind as its cause; it now has `ToleranceRelationship`. Test: `a_dimension_that_is_not_read_leads_no_frames`, which failed before.

The other lists and texts that records can share were measured at 4000 and 16000 records in 15 cases. Each takes 4 to 5 times as long for 4 times the records.

Sixth round, on `95d8dc97`:

- **5051547645**: Fixed in `03a74c20`. Whether a datum reference holds its material modifier is now asked of the function that reads the reference (`referred`), so the reader and the list of losses can not differ. Beside a compartment on a `COMMON_DATUM_LIST` this names the modifier of a compartment or element on a `COMMON_DATUM` entity, and on something that is no `DATUM`. The other choices of what is held (a frame's modifiers, a dimension's qualifier and limits, a zone) already use the reader's own function. A common datum with an empty list of modifiers was skipped as one with a modifier of its own; it is now read. Test: `a_material_modifier_is_held_or_said`, which failed before.

As a cross-check outside the tests, the PMI entities of the 17 NIST files and their links (5383 instances of 40 kinds) were rewritten as complex instances by a script. Each file then reads the same as the original: records, skips, losses and count checks.

The answers to the earlier rounds are in `step-pmi-losses.review-444.md` beside this file.

final: `03a74c20c496158a89d0a5e9c2496414f7bd8e63`. The whole tests of `scx-step` passed at this head, and nothing more is pushed to the branch.

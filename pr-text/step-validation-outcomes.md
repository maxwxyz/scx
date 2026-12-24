scx-step: every validation value a STEP file states gets an answer: matches, differs, not checked or not stated

Part of #428 (point 1).

final: `d9ad128d1f210fac2c4433d4e1946ab6ff77d381`

Base: `main` (`3e3dc893`). Head: `claude/step-validation-outcomes`, `d9ad128d`. The first of a stack; `claude/step-validation-assembly` follows on it.

## What changes and why

`validation::check` returns only differences. A value it could not compare (a unit whose size is not known, a value that does not read, a body that did not come in, a name scx does not compare, a total over an assembly) was passed over in silence, so the caller could not tell it from a value that is right.

`validation::compare(&Exchange, &Found) -> Report` gives an `Answer` for each value, with one of four outcomes:

- `Matches`
- `Differs { stated, found }`
- `NotChecked { why }`, with the entity at fault: the unit, the item that does not read, the body that did not come in or could not be measured
- `NotStated`, for a value the CAx-IF practice (section 4.5) asks every file to state of a part and this one does not

`Report::outcome` is the whole file's: the first difference, else the first value not checked, else `Matches`, else `NotStated`. `Answer` has a `Display` for messages.

`read`, `covered` and `check` keep their signatures. They and `compare` use one judgement, one limit (`RELATIVE`, 0.1 %) and one rule for units. Two things change for `read` and `check`:

- A length whose size the file does not state is no length, in a measure and in the context of a centre. It was taken as a millimetre. The same holds for an SI prefix STEP does not define; `scx_p21::units::length_mm` read it as no prefix. A unit converted by a complex measure is sized now.
- A body that did not come in, or could not be measured, keeps only the values of its own kind (solids, or sheets) from being compared.

`needed(&Exchange, &[PartBodies])` says which bodies `compare` wants measured. `covered(read(..))` does the same for `check`.

The walk of the properties is now bounded (four steps for each entity of the file), and a derived unit is sized once for all the values that name it. Before, a file whose properties each list every item asked for a number of steps that grows with the square of its size. `compare` says so with `Why::TooMany`, and then says of no value that the file does not state it.

## Decisions

- A value in a unit whose size the file does not state is never compared. `compare` says `NotChecked` and names the unit, or the context for a centre; `read` gives no figure. #437 and `claude/step-unknown-si-prefix` make the units of the geometry follow the same rule. The area and the curve length a PMI element states (`pmi::elements`) are validation values too and go by the rule: in such a unit they are no figures. On `main` such a unit counted as 1 mm, and an unknown prefix as none.
- Values of names scx does not compare are answered once for each name and property, a cloud of sampling points once.
- A wetted area stands for the surface area when it is decided what a file does not state (figure 21 of the practice).
- `Measured::shells` now says what it always had to be: the shells of the body's solid regions. `Brep::shells` also counts the outside region's, and a caller that passes those gets no wetted area compared. The adapter in `tests/sc_b18_step.rs` counted that way and is corrected; SolidCraft's own should be looked at.

## Limits

- The limits are the same as before. The practice's own (0.5 %, 0.02 mm + 0.1 % of the size) and a way to set them come later in the stack (point 8).
- Values of occurrences, assemblies, single faces or edges, meshes and attributes are `NotChecked` here (points 2 to 7).
- No data file was added, so `tests/data/NOTICE` has no new row; the tests write their files themselves.

## Review findings

Each was first reproduced on `c3e4d50d` by its test, then fixed in a commit of its own.

- 5050263440: valid, fixed in `d4675151`. A sheet that did not come in or was not measured kept the solids' values from being compared, and a solid the sheets'. `check` adds up the same bodies and is fixed with it. Test: `a_body_keeps_only_its_own_kinds_values_from_being_checked`.
- 5050263446: valid, fixed in `aa4b06d4`. An item that is no reference gives `NotChecked` with `Why::Unreadable` and the representation, once for each property. Test: `an_item_that_is_no_reference_is_not_passed_over`.
- 5050263454: valid, fixed in `cb8a9bde`. A centre is compared only where the context names one length whose size the file states. Since `808b0e71` that holds for `read` and `check` too. Test: `a_centre_in_a_context_without_a_sized_length_is_not_checked`.
- 5050263465: valid, fixed in `61610546`. After a walk that was cut off no value is said to be `NotStated`. Test: `a_file_that_lists_its_items_over_and_over_is_cut_off`, extended by a volume behind the cut.
- 5050263967: the same as 5050263454, fixed in `cb8a9bde`.
- 5050263976: valid, fixed in `554e5e8b`. The new `needed` goes by the properties and not by what `read` can size. Test: `the_bodies_a_comparison_needs_are_those_of_the_parts_with_a_property`.
- 5050263986: the same as 5050263465, fixed in `61610546`.

The next two were reproduced on `7c2d9e86`.

- 5050352796: valid, fixed in `af73b1b7`. The bound of six elements for a derived unit is gone, for `read`, `check`, `compare`, the affected area of a PMI element and `unit_name`. The finding proposes to keep it in `compare` with a reason of its own. That would be a second rule for units again, and the bound is not needed: a unit is gone through once for each file, so many values that name a long one cost no more than its length. Test: `a_unit_of_many_elements_is_sized`.
- 5050352803: valid, fixed in `8315835c`. An item is answered for once in each representation, and no longer once for each part. A point stated in millimetres and again in inches gives `Matches` and `Differs`; it gave `Matches` alone. An item a representation lists twice, or that two properties have through one representation, still has one answer. `read` is as on `main`: it gives an item of a part once, so `check` sees such a point only as the first property has it. Test: `an_item_two_properties_share_is_compared_for_each`.

The next three were reported on `7c2d9e86` and `8315835c`, and are fixed in `3bd8159c` and `d9ad128d`.

- 5050456772: valid. `read` took note of a centre before it knew whether the context gives it a size, so a second property that gives one was passed over, and `check` did not see a centre that is off. It is now read from the first property that has a size. Test: `a_centre_is_read_from_the_property_that_gives_it_a_size`; it failed before.
- 5050456779: the finding is right that the affected area of a PMI element follows the strict rule and that this was not said. It is meant so, and is now written down and tested: the maintainers asked for one rule, by which a length whose size the file does not state gives no number. The curve length beside it goes by the same rule now, so `pmi::elements` no longer uses `unit_factor`. No test of `main` expected another value. Test: `a_pmi_elements_figures_need_a_unit_with_a_size`.
- 5050522541: valid. A centre or a volume in a metre of an unknown SI prefix could match. The fix is one condition in `scx_p21`, on the strict path alone, so a density (`material`) in such a unit is not read either. A mass of an unknown prefix (`grams`) is left to `claude/step-unknown-si-prefix`. Tests: `a_value_in_a_unit_of_an_unknown_prefix_is_not_checked` and, in `units.rs`, `an_unknown_prefix_has_no_strict_size`; both failed before.

`a2959430` and `fecc33e5` change a doc comment and tests, so that this branch merges with #437 and `claude/step-unknown-si-prefix`.

## Additions the maintainer asked for

- One rule for units in `read`, `check` and `compare`: `808b0e71`. `geometry_mm`, `geometry_length` and the function parameters of `quantity`, `scale_by` and `properties` are gone. The assertion that `read` keeps its own rule is replaced by one that `read` gives nothing, for a centre and for a volume. `covered(&read(&ex), &parts)` gives `[0, 1]` in `the_bodies_a_comparison_needs_are_those_of_the_parts_with_a_property`.
- The adapter in `tests/sc_b18_step.rs` counts the shells of the solid regions: `7c2d9e86`. The washer's test now states the area of the outer shell too. Before the change a value 10 % off was not named there.

## Checks

On `d9ad128d`:

- `cargo clippy -p scx-step -p scx-p21 --all-targets -- -D warnings`: passed.
- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 858 passed, 0 failed, 11 ignored (those the crate marks so), in 43 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 121 passed, 0 failed.

Together with `claude/step-unknown-si-prefix` (`9277a0b7`, which has #437 in it), in a trial merge that was not pushed and had no conflicts: `validation_outcomes` 22 (with the NIST files), `validation` 9, `sc_b18_step` 60, `unreadable_units` 4, `unknown_prefix` 2, `synthetic` 20, `write` 60 and the whole tests of `scx-p21` passed, 0 failed; 15 of the last are the unit tests of `units.rs`.

Together with #437 alone (`bf737660`), the same way, on `a2959430`: `validation_outcomes` 22, `validation` 9, `sc_b18_step` 60, `unreadable_units` 4, `write` 60 and the whole tests of `scx-p21` passed, 0 failed.

Not run on this head: the tests of other crates, and `cargo clippy --workspace` apart from what `cargo xtask lint` runs.

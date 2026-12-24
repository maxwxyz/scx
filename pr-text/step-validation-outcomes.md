scx-step: every validation value a STEP file states gets an answer: matches, differs, not checked or not stated

Part of #428 (point 1).

final: `8315835ce3d08d52fc9cd763d3322ecfaf7b4618`

Base: `main` (`3e3dc893`). Head: `claude/step-validation-outcomes`, `8315835c`. The first of a stack; `claude/step-validation-assembly` follows on it.

## What changes and why

`validation::check` returns only differences. A value it could not compare (a unit whose size is not known, a value that does not read, a body that did not come in, a name scx does not compare, a total over an assembly) was passed over in silence, so the caller could not tell it from a value that is right.

`validation::compare(&Exchange, &Found) -> Report` gives an `Answer` for each value, with one of four outcomes:

- `Matches`
- `Differs { stated, found }`
- `NotChecked { why }`, with the entity at fault: the unit, the item that does not read, the body that did not come in or could not be measured
- `NotStated`, for a value the CAx-IF practice (section 4.5) asks every file to state of a part and this one does not

`Report::outcome` is the whole file's: the first difference, else the first value not checked, else `Matches`, else `NotStated`. `Answer` has a `Display` for messages.

`read`, `covered` and `check` keep their signatures. They and `compare` use one judgement, one limit (`RELATIVE`, 0.1 %) and one rule for units. Two things change for `read` and `check`:

- A length whose size the file does not state is no length, in a measure and in the context of a centre. It was taken as a millimetre. A unit converted by a complex measure is sized now.
- A body that did not come in, or could not be measured, keeps only the values of its own kind (solids, or sheets) from being compared.

`needed(&Exchange, &[PartBodies])` says which bodies `compare` wants measured. `covered(read(..))` does the same for `check`.

The walk of the properties is now bounded (four steps for each entity of the file), and a derived unit is sized once for all the values that name it. Before, a file whose properties each list every item asked for a number of steps that grows with the square of its size. `compare` says so with `Why::TooMany`, and then says of no value that the file does not state it.

## Decisions

- A value in a unit whose size the file does not state is never compared. `compare` says `NotChecked` and names the unit, or the context for a centre; `read` gives no figure. #437 makes the units of the geometry follow the same rule. The affected area of a PMI element uses the same function (`scale`) and follows the rule too; its curve length does so with #437.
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

## Additions the maintainer asked for

- One rule for units in `read`, `check` and `compare`: `808b0e71`. `geometry_mm`, `geometry_length` and the function parameters of `quantity`, `scale_by` and `properties` are gone. The assertion that `read` keeps its own rule is replaced by one that `read` gives nothing, for a centre and for a volume. `covered(&read(&ex), &parts)` gives `[0, 1]` in `the_bodies_a_comparison_needs_are_those_of_the_parts_with_a_property`.
- The adapter in `tests/sc_b18_step.rs` counts the shells of the solid regions: `7c2d9e86`. The washer's test now states the area of the outer shell too. Before the change a value 10 % off was not named there.

## Checks

On `8315835c`:

- `cargo clippy -p scx-step --all-targets -- -D warnings`: passed.
- `validation_outcomes`: 19 passed, 0 failed. `validation`: 9 passed, 0 failed.
- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 855 passed, 0 failed, 11 ignored (those the crate marks so), in 43 test programs. Doc tests: none in the crate.

Together with #437 (`claude/step-unknown-length-unit` at `bf737660`), in a trial merge that was not pushed:

- `8315835c` + `bf737660`: `validation_outcomes` 19 (with the NIST files), `validation` 9, `sc_b18_step` 60, `unreadable_units` 4 and `write` 60 passed, 0 failed.
- `7c2d9e86` + `bf737660`: `validation_outcomes` 17 (with the NIST files), `validation` 9, `sc_b18_step` 60, `unreadable_units` 4, `products` 19, `extras` 5, `write` 60 and the whole tests of `scx-p21` passed, 0 failed.
- `808b0e71` + `bf737660`: `validation_outcomes` 17 (without the NIST files), `validation` 9, `sc_b18_step` 60 and `unreadable_units` 4 passed, 0 failed.

On earlier heads: `cargo xtask lint` and `cargo metadata --locked` passed on `554e5e8b` and `7c2d9e86`. The whole tests of `scx-step` ran on `c3e4d50d` with the NIST files: 849 passed, 0 failed, 11 ignored (those the crate marks so).

Not run: the tests of other crates, and `cargo clippy --workspace` apart from what `cargo xtask lint` runs.

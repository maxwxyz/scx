scx-step: the numbers of user attributes and of PMI records a STEP file states are compared with those read

Part of #428 (point 5, the last one). Once #425 is in for the numbers of notes, all eight points of the issue are done.

Base: `claude/step-validation-meshes` (`7f94ccb8`, merged in; its newer head is not, see below), the fourth of the stack. It also needs #420: `claude/step-attributes-write` (`79d6d7fc`, merged in), which has #422's `claude/step-export-omitted` (`a20d18af`) in it. Head: `claude/step-validation-attributes`.

not final yet, head `32f7798d4fb6ae975ddeb78007bb74c3ec22a6f3`. What is missing:

- The newest head of `claude/step-validation-meshes` (`ab7efa8a`) with `main` (`f61b022f`) in it, and so the rules that no figure without a proved bound (PF7143) and no centroid whose error is not small enough is written. The merge has one conflict, in `crates/scx-p21/src/units.rs`: `main` (`reading`, the units without a stated size) and #420 (`declared`, `is_bare`, the simple units) both rewrote `factor`. How the two go together is for #420 to settle when it takes over `main`; then this branch merges both.
- The whole tests after that.

## What changes and why

A file can state how many user attributes a part has, by what they are on and by type (CAx-IF practice for user defined attributes 1.8, section 8). #420 writes these numbers. Nothing compared them on reading, so an attribute that got lost did not show.

**Attributes.** `compare` answers for each number of an `attribute validation property` when the caller gives what `attributes::read` read (`Found::attributes`): attributes on the part, on occurrences, bodies, faces, edges, vertices and PMI; whole numbers, real numbers, texts, yes or no, values with a unit; the groups of a part; the attributes in each group (`On::Group`). A part with attributes whose numbers the file does not state gets `NotStated` for each kind it has.

**Notes.** Notes are counted with the PMI records, in the `pmi validation property` of the part. `pmi::counts::check` compares those numbers already. `compare` now has an answer for each of them too, with the PMI read (`Found::pmi`), so that the one report says it all. The counts of notes come with #425 (`claude/step-pmi-notes`) and need no further code here: `compare` knows every name `pmi::counts::Count` knows. Until then they are `NotChecked` (`Why::Unsupported`).

`attributes::Attribute` has a new field, `item`: the entity that gives the value.

## Decisions

- What counts is what the reader gives. An attribute left out because of a limit is missing, and the number `Differs`. A part with more than 256 attributes needs a higher `attributes::Limits::attributes`.
- A number is `NotChecked` (`Why::Attribute`, with the attribute) and not a difference where attributes the file may count another way make up for it: those on items of several kinds, on a part the file does not say, on a geometric set CATIA keeps for itself, a material or a note's text written as an attribute, and a whole number written as `NUMERIC_MEASURE`, the older form for real numbers.
- Attributes on points, curves and surfaces of no body count with the vertices, edges and faces, as section 8 has it. A `GEOMETRIC_SET` or `GEOMETRIC_CURVE_SET` goes by what is in it, not by its name.
- An occurrence's attribute is counted at the assembly in which it is one, also for a use further down (`SPECIFIED_HIGHER_USAGE_OCCURRENCE`).
- A property that stands alone, without `GENERAL_PROPERTY`, is read as an attribute but not counted: section 5.1 defines attributes by the association.
- `geometric set user attributes` is not compared. Section 6.3 tells every other system to ignore these sets.
- A count is also read from a `VALUE_REPRESENTATION_ITEM` of a `NUMERIC_MEASURE`. CTC 05 writes its counts like that.
- Values a file states of one PMI record are not in the report. `pmi::elements` reads them.

## Limits

- The numbers are compared, not the names and values of the attributes. The file states no more than numbers.
- `claude/step-validation-outcomes` and #420 both change `factor` in `crates/scx-p21/src/units.rs` as well. The side of #420 is the right one there: it refuses an unknown prefix too, and reads a simple unit, which has its dimensions first. That is solved in this branch.
- When #425 is merged, `src/pmi/counts.rs` conflicts: its side is the right one, `Count::of` is public there.

## Checks

On the head `32f7798d`: Clippy of `scx-step` and `scx-p21` as CI has it, the whole tests of `scx-p21` (125 passed) and, of `scx-step`, all `validation` tests with the 33 NIST PMI files, `attributes`, `tessellated` and `write` (334 passed, 0 failed). The rest ran on `e851a9a7`, before the last fixes of the pull requests below and newer heads of #419 and #420 were merged:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 1099 passed, 0 failed, 11 ignored (those the crate marks so), in 49 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 124 passed, 0 failed. The whole tests of `scx-mass` passed on `cbf086bc` (214); it was the same.
- Whole tests of `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`, which use `scx-step`: 195 passed, 0 failed. `scx-difftest` compiles.

Nine of the 33 NIST files state 42 numbers of attributes: 40 match, the one of geometric sets and the integers of CTC 05 (two whole numbers written as `NUMERIC_MEASURE`) are `NotChecked`. The PMI numbers differ in the files, and by the numbers, that `pmi::counts::check` gives.

An earlier state together with #425 (`6a5827bb`), in a trial merge that was not pushed and left out that branch's writer: the four numbers of notes that STC 08 states match, and `validation_attributes` 14 passed.

One test of #420 changes: `the_file_states_the_numbers_of_its_attributes` lists every property of the file with whole numbers, and an assembly now states its number of children in one of its own. The test passes over that property.

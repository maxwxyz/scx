scx-step: the numbers of user attributes and of PMI records a STEP file states are compared with those read

Part of #428 (point 5, the last one). Once #425 is in for the numbers of notes, all eight points of the issue are done.

Base: `claude/step-validation-meshes` (`dcc934cc`, merged in), the fourth of the stack. It also needs #420: `claude/step-attributes-write` (`e07e3445`, merged in; it contains #422's `claude/step-export-omitted`). Head: `claude/step-validation-attributes`, `1057e9b6`.

## What changes and why

A file can state how many user attributes a part has, by what they are on and by type (CAx-IF practice for user defined attributes 1.8, section 8). #420 writes these numbers. Nothing compared them on reading, so an attribute that got lost did not show.

**Attributes.** `compare` answers for each number of an `attribute validation property` when the caller gives what `attributes::read` read (`Found::attributes`): attributes on the part, on occurrences, bodies, faces, edges, vertices and PMI; whole numbers, real numbers, texts, yes or no, values with a unit; the groups of a part; the attributes in each group (`On::Group`). A part with attributes whose numbers the file does not state gets `NotStated` for each kind it has.

**Notes.** Notes are counted with the PMI records, in the `pmi validation property` of the part. `pmi::counts::check` compares those numbers already. `compare` now has an answer for each of them too, with the PMI read (`Found::pmi`), so that the one report says it all. The counts of notes come with #425 (`claude/step-pmi-notes`) and need no further code here: `compare` knows every name `pmi::counts::Count` knows. Until then they are `NotChecked` (`Why::Unsupported`).

`attributes::Attribute` has a new field, `item`: the entity that gives the value.

## Decisions

- What counts is what the reader gives. An attribute left out because of a limit is missing, and the number `Differs`. A part with more than 256 attributes needs a higher `attributes::Limits::attributes`.
- A number is `NotChecked` (`Why::Attribute`, with the attribute) and not a difference where attributes the file may count another way make up for it: those on items of several kinds, on a part the file does not say, on a geometric set CATIA keeps for itself, a material or a note's text written as an attribute, and a whole number written as `NUMERIC_MEASURE`, the older form for real numbers.
- Attributes on points, curves and surfaces of no body count with the vertices, edges and faces, as section 8 has it.
- An occurrence's attribute is counted at the assembly in which it is one, also for a use further down (`SPECIFIED_HIGHER_USAGE_OCCURRENCE`).
- A property that stands alone, without `GENERAL_PROPERTY`, is read as an attribute but not counted: section 5.1 defines attributes by the association.
- `geometric set user attributes` is not compared. Section 6.3 tells every other system to ignore these sets.
- A count is also read from a `VALUE_REPRESENTATION_ITEM` of a `NUMERIC_MEASURE`. CTC 05 writes its counts like that.
- Values a file states of one PMI record are not in the report. `pmi::elements` reads them.

## Limits

- The numbers are compared, not the names and values of the attributes. The file states no more than numbers.
- When #425 is merged, `src/pmi/counts.rs` conflicts: its side is the right one, `Count::of` is public there.

## Checks

On `1057e9b6`:

- `cargo clippy -p scx-step -p scx-p21 --all-targets -- -D warnings`: passed.
- With the NIST files: `validation_attributes` 14, `attributes` 30, `validation_meshes` 15, `validation_items` 16, `validation_assembly` 16, `validation_outcomes` 22, `validation` 9, `write` 91, `tessellated` 66 passed, 0 failed.
- `cargo xtask lint`, `cargo metadata --locked` and the whole tests of `scx-step` and `scx-p21`: RUNNING

Nine of the 33 NIST files state 42 numbers of attributes: 40 match, the one of geometric sets and the integers of CTC 05 (two whole numbers written as `NUMERIC_MEASURE`) are `NotChecked`. The PMI numbers differ in the files, and by the numbers, that `pmi::counts::check` gives.

On `df275a98`, before the last correction of the box in `claude/step-validation-items`: the whole tests of `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`, which use `scx-step`, passed, and `scx-difftest` compiles.

Together with #425 (`6a5827bb`), in a trial merge that was not pushed and left out that branch's writer: the four numbers of notes that STC 08 states match, and `validation_attributes` 14 passed.

One test of #420 changes: `the_file_states_the_numbers_of_its_attributes` lists every property of the file with whole numbers, and an assembly now states its number of children in one of its own. The test passes over that property.

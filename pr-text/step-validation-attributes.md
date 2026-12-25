scx-step: the numbers of user attributes and of PMI records a STEP file states are compared with those read

Part of #428 (point 5, the last one). Once #425 is in for the numbers of notes, all eight points of the issue are done.

Base: `claude/step-validation-meshes` (`b761c2d6`, merged in, with `main` (`f61b022f`)), the fourth of the stack. It also needs #420: `claude/step-attributes-write` (`229eccc4`, merged in), which has `main` and #422's `claude/step-export-omitted` (`a20d18af`) in it. Head: `claude/step-validation-attributes`.

final: `33d27dd17daded199ec67868474415d80cbc6995`

## What changes and why

A file can state how many user attributes a part has, by what they are on and by type (CAx-IF practice for user defined attributes 1.8, section 8). #420 writes these numbers. Nothing compared them on reading, so an attribute that got lost did not show.

**Attributes.** `compare` answers for each number of an `attribute validation property` when the caller gives what `attributes::read` read (`Found::attributes`): attributes on the part, on occurrences, bodies, faces, edges, vertices and PMI; whole numbers, real numbers, texts, yes or no, values with a unit; the groups of a part; the attributes in each group (`On::Group`). A part with attributes whose numbers the file does not state gets `NotStated` for each kind it has.

**Notes.** Notes are counted with the PMI records, in the `pmi validation property` of the part. `pmi::counts::check` compares those numbers already. `compare` now has an answer for each of them too, with the PMI read (`Found::pmi`), so that the one report says it all. The counts of notes come with #425 (`claude/step-pmi-notes`) and need no further code here: `compare` knows every name `pmi::counts::Count` knows. Until then they are `NotChecked` (`Why::Unsupported`).

`attributes::Attribute` has a new field, `item`: the entity that gives the value.

**Editions.** The documentation of `EditionChoice::Named` and `docs/research/100-step-pmi.md` now say that the validation properties of sizes and tolerances are an exception with a named edition too. With edition 1 named and validation properties on they are written, although the schema of edition 1 does not allow them; they are not in `Written::omitted`, and `OnUnwritable::Refuse` does not refuse the file (finding 5053261925 of the review of the meshes' pull request). What is written stays as it is.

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
- When #425 is merged, `src/pmi/counts.rs` conflicts: its side is the right one, `Count::of` is public there.

## Checks

On `33d27dd1`: `cargo xtask lint` and `cargo metadata --locked` passed. It differs from `0d1e6d2d` only in the documentation named under Editions.

On `0d1e6d2d`: the tests of `scx-difftest` compile. They were not run.

On `dd26024e`, which differs from `0d1e6d2d` only in `crates/scx-difftest/tests/diff/t_p21.rs`:

- Clippy of `scx-step`, `scx-p21` and `scx-mass` as CI has it, `cargo xtask lint` and `cargo metadata --locked`, that of `prototypes/motor-demo` too: passed.
- Tests of `scx-step` with the 33 NIST PMI files: 1225 passed, 0 failed, 7 ignored (those the crate marks so), in 52 test programs. Not among them are `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, which passed on `4a6e6dd2`. The one doc test of the crate passed.
- Whole tests of `scx-p21`: 140 passed, 0 failed. `scx-mass` is the same as on `06b164c6`; its whole tests passed on `4a6e6dd2` (242), and the one test file changed since on `06b164c6`.
- Whole tests of `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`, which use `scx-step`: 196 passed, 0 failed.

Nine of the 33 NIST files state 42 numbers of attributes: 40 match, the one of geometric sets and the integers of CTC 05 (two whole numbers written as `NUMERIC_MEASURE`) are `NotChecked`. The PMI numbers differ in the files, and by the numbers, that `pmi::counts::check` gives.

An earlier state together with #425 (`6a5827bb`), in a trial merge that was not pushed and left out that branch's writer: the four numbers of notes that STC 08 states match, and `validation_attributes` 14 passed.

One test of #420 changes: `the_file_states_the_numbers_of_its_attributes` lists every property of the file with whole numbers, and an assembly now states its number of children in one of its own. The test passes over that property.

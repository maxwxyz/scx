scx-step: STEP export takes the lowest edition of AP242 that fits, or the one named

Part of https://github.com/tangency-labs/scx/issues/422 (tracker: https://github.com/tangency-labs/scx/issues/436, decision 3). The second half, leaving out PMI records that cannot be written, is https://github.com/tangency-labs/scx/pull/446 (branch `claude/step-export-omitted`), stacked on this one.

## What changes

Every file the writer makes states AP242 edition 1, whatever the receiver asks for: the schema identifier and the protocol year are constants. Reading already knows all four editions.

`WriteOptions::edition` is now a choice, `EditionChoice`:

- **`LowestThatFits`, the default**: the lowest edition that holds everything that is written. Nothing is left out to stay on a lower one.
- **`Named(edition)`** (builder: `WriteOptions::in_edition`): that edition, also where a lower one would do. What it does not hold is left out, together with what would be wrong without it. Each record left out is in `Written::omitted` with its cause.

`Written::edition` says which edition was taken, and `Written::needing` lists what in the file edition 1 does not hold, each with the first edition that does.

The edition sets two places in the file:

| Edition | Schema identifier | Protocol year |
|---|---|---|
| 1 | `{ 1 0 10303 442 1 1 4 }` | 2014 |
| 2 | `{ 1 0 10303 442 3 1 4 }` | 2020 |
| 3 | `{ 1 0 10303 442 4 1 4 }` | 2022 |
| 4 | `{ 1 0 10303 442 7 1 4 }` | 2025 |

The protocol year is in the file's second instance, so the edition is settled before the first one is written (`src/write/edition.rs`). Something that needs a later edition only has to report itself and its first edition there (`Needs::add`), and ask whether the edition taken holds it (`Taken::holds`).

**No file changes.** No record the writer has a form for asks for a later edition yet, so every file with no edition named is in edition 1, as before.

## What goes with a record left out

A tolerance never stands without its datum (`src/write/pmi/records.rs`):

- a tolerance or datum target whose datum was left out (`PmiCause::DatumLeftOut`); a size that establishes a datum takes the datum with it
- a tolerance to a datum one of whose datum targets was left out (`PmiCause::DatumTargetLeftOut`), because the targets establish the datum (ISO 5459, ASME Y14.5)
- a composite tolerance is one record, written whole or not at all

The record itself has the cause `PmiCause::Edition`, which names the first edition that holds it.

This applies only to what the named edition does not hold, and never to the shape, which is all in edition 1. A PMI record that cannot be written in any edition still refuses the file here. Decision 4 changes that, in https://github.com/tangency-labs/scx/pull/446.

## Question for the maintainers: one value does not fit edition 1

The validation property of a single tolerance or size (CAx-IF recommended practice for PMI, 10.1.2) is a `PROPERTY_DEFINITION` on that record. In the schema of edition 1, `characterized_definition` does not take a tolerance or a `DIMENSIONAL_SIZE`; from edition 2 on it does, through `characterized_item`. The writer makes these properties by default today, in edition 1.

This PR leaves that as it is, because the files were to stay the same. Of the six NIST files that state edition 1, one (CTC 04) has such properties too: 7 on tolerances and 6 on sizes.

If you want the strict reading, these properties would report edition 2. Then every file with a size or tolerance and validation properties would be in edition 2 by default.

## Other decisions to look at

- **Edition 2 is dated 2020**, after ISO 10303-242:2020.
- **Only parts the root reaches count** for the edition, because only those are written.
- **No error of its own for "no edition holds this".** Such a record has no form in the file at all and is one that cannot be written.
- **The reference file has no validation properties**, so that a change to how those are computed does not have to touch it.

## Limits

- Entity names, attributes and attribute types were compared with the schemas. The schemas' own rules (`WHERE`, `RULE`) were not evaluated.
- The files were not opened in another CAD system.

## Tests

`tests/write/edition.rs`:

- With no edition named, and with edition 1 named, a plate with a hole and PMI is byte for byte `tests/data/plate_pmi.step`, which the unchanged writer wrote at `3e3dc89396`.
- A bare block, and an assembly with every kind of PMI, are in edition 1 by default. A higher edition is taken when named, and nothing is left out.
- The assembly in all four editions differs in the schema line and the protocol record only, and `Protocol` reads the edition back.
- Every entity in those files is one of a list read off the schema of edition 1.
- `the_assembly_reads_back_as_given`: the assembly read back once is the one given, with its three placements, four bodies, colours, layer, materials, part number, revision and the PMI of both parts.

`src/write/edition/tests.rs`: since no record needs a later edition yet, these tests give one to a record themselves and run the whole write:

- By default the file is in the lowest edition that holds every record, `needing` names the records that asked for it, and nothing is left out.
- For a datum, a size, a size that establishes a datum, a datum target and a composite tolerance in turn: in a lower named edition the record and what rests on it are left out with their causes, and the file is byte for byte the one of the PMI without them. In the same or a higher edition everything is written.
- A part with no record left is the bare part. A part outside the tree does not raise the edition.

One test changed what it compares: `a_file_asked_for_no_edition_is_the_one_written_before_there_were_editions` compared the options for "none named" and "edition 1", which are now two choices. It is now `a_file_with_no_edition_named_is_the_one_written_before_there_were_editions` and compares both files with the reference file. The reference file is unchanged.

## Checks run

**final: `328838dc17505958127ff5dee6bf283ae36ecd49`**, based on `main` at `3e3dc89396`. These ran on that commit:

- `cargo xtask lint` (format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- All 42 test programs of `scx-step` (library and `tests/`): 845 tests passed, 0 failed, 11 ignored (all marked so on `main`). The NIST PMI files were there, so the tests that read them did. The crate has no doctests.
- `cargo test -p scx-iges -p scx-cadir -p scx-cadir-model`: 95 passed, 0 failed.
- `cargo test -p scx-rig`: 100 passed, 0 failed.

The round trip test was tried against seven changed inputs (a placement, an opacity, the layer, the body with the material, the revision, a part without its datum targets, a part without its standard) and failed for each.

By hand on files written at `141cee0c`, with a script that is not part of this PR: the 169 entity names the writer can use are in the published EXPRESS schemas of all four editions with the same attributes in the same order, and the attribute values of a plate and an assembly were checked against their types there. That check found the value described above.

`main` is at `b5333a66` now. Its commits since do not touch `scx-step` or `scx-p21`, and the branch merges without conflict; the tests were not repeated on the merge.

Not run: the tests of `scx-difftest`, which uses `scx-step` too (it passes Clippy), and `scx-bench`, which was not built.

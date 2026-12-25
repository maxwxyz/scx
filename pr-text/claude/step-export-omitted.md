scx-step: STEP export leaves out PMI it cannot write and lists it, or refuses with a strict option

Closes https://github.com/tangency-labs/scx/issues/422 together with https://github.com/tangency-labs/scx/pull/439 (branch `claude/step-export-edition`; tracker: https://github.com/tangency-labs/scx/issues/436, decision 4).

**Stacked on https://github.com/tangency-labs/scx/pull/439; land that one first.** Its head `328838dc` is merged in here. This PR's own change is the difference to that commit.

## What changes

One PMI record that cannot be written stops the whole STEP file today: a dimension of 0 mm is enough. The caller learns about the first such record only, and only by writing.

`WriteOptions::unwritable` says what happens instead:

- **`OnUnwritable::LeaveOut`, the default**: the file is written without what cannot be, and `Written::omitted` lists it.
- **`OnUnwritable::Refuse`, the strict option** (builder: `WriteOptions::refusing_unwritable`): no file, and an error that names the first such record. This also applies when an edition is named that does not hold a record.

The list has, for each part:

| Entry | Meaning |
|---|---|
| `Omitted::Pmi { record, cause }` | one record left out: its list and index in the input, and the reason. Also each record that goes because of another one. |
| `Omitted::TargetSet { datum, given, written }` | a datum has fewer datum targets in the file than it was given |
| `Omitted::WholePmi { records }` | none of the part's PMI is in the file; comes first |

`write::plan(parts, root, options, cx)` returns the same list before anything is written, with the edition the file will be in and what needs it. It runs the code of `write` up to the header and the text, which cannot fail, so the two cannot differ for the same input and options.

A fault in a body, material or colour still stops the export with either setting.

## What stays keeps its meaning

A record that would mean something else without the lost part goes too:

- a tolerance or datum target whose datum was left out; a size that establishes a datum takes the datum with it
- a tolerance to a datum that lost one of its datum targets, because the targets establish the datum (ISO 5459, ASME Y14.5)
- a datum that lost all its targets, or a size that establishes such a datum (new cause `PmiCause::NoTargetLeft`): the file would say that the whole feature is the datum
- everything that names letters given to two datums, because which one was meant is unknown
- a composite tolerance as a whole, if one of its frames cannot be written

A datum that keeps some of its targets stays, and the smaller set is listed.

The counts the file states (CAx-IF recommended practice for PMI, 10.1.1) are of what is in the file.

## How it works

All records are checked before the first instance is written (`src/write/pmi/check.rs`), in the same order and with the same causes as before. The edition is settled after that, from the records that can be written. So a record that cannot be written never raises the edition. Then the records a named edition does not hold go, by the same rules (`src/write/pmi/records.rs`).

## Decisions to look at

- **The caller has to pass the list on.** `write` returns it with the file. A caller that can hand on nothing but the file has to ask for `Refuse`; the documentation of `LeaveOut` says so. No function in this repository exports PMI and returns only the file.
- **Area and curve targets are never written.** A datum given only such targets is therefore left out with the tolerances to it.
- **A datum target too large for its validation property** (`PmiCause::TargetExtent`): a circle of 1e200 mm has no finite area to state. It is left out or refused when validation properties are asked for, and written when they are not.
- **Validation properties that cannot be measured** are listed as before and do not refuse the file with `Refuse`. They are check values, not requirements.
- **`plan` costs nearly as much as a write**, including the measurements for the validation properties.
- The type is called `OnUnwritable` because the module already has an `Unwritable`.

## Calls for the follow-up branches

For composite layers (https://github.com/tangency-labs/scx/pull/463), identifiers (https://github.com/tangency-labs/scx/pull/465), attributes (https://github.com/tangency-labs/scx/pull/469) and drawn PMI (https://github.com/tangency-labs/scx/pull/478), in `instances` in `src/write.rs`, before the first instance is written:

1. **Check** what can be written. What cannot is left out and goes into `Written::omitted` as `(part, Omitted::..)` with its cause, together with everything that would mean something else without it. If `opts.unwritable` is `OnUnwritable::Refuse`, return your `WriteError` instead.
2. **Report** the rest with `needs.add(Element::.., first_edition)`, before `needs.take(opts.edition)`. `Element` needs a variant for your data, and so does the `match` on it at the end of `instances`.
3. **Ask** `taken.holds(first_edition)` and leave out or refuse what it denies, as in step 1. Compare with `taken.edition` where the edition itself is needed, never with `opts.edition`, which is a choice now. `held` has the PMI records of each part that are in the file.

`plan` then covers the new data without further work. `leaving_out_unwritable()` no longer exists: leaving out is the default, and a test that expects a refusal asks for it with `refusing_unwritable()`.

## Limits

- A tolerance with a material condition stays when only the size of its feature is left out, and a position tolerance stays when a basic dimension is. The records do not refer to each other; the list names the dimension.
- A PMI fault is now found before a fault in a body, so with `Refuse` a part with both reports the PMI fault.
- `docs/api` was not regenerated.

## Tests

`tests/write/left_out.rs`:

- Three dimensions, the third of 0 mm: a file with two dimensions by default, one entry `Dimension(2)`, `NotALength { value: 0.0 }`, and a stated count of 2. `Refuse` gives an error with that record and cause.
- Datum A cannot be written, two tolerances refer to it, a third does not: one tolerance in the file, three entries.
- For each case of the existing test `pmi_that_cannot_be_written_refuses_the_whole_write`, the file is byte for byte the one of the PMI with the listed records taken out by hand, and `plan` gives the same list or the same refusal.
- When everything can be written, the list is empty and the bytes are the same with either setting, and equal to `tests/data/plate_pmi.step`, written at `3e3dc89396`.
- A datum and a size that lose all their targets, a set that gets smaller, a part left with no record.
- A record on each edge and vertex of a block, a cylinder, a cone, a sphere and a plate with a hole is either in the file or listed.
- A composite tolerance of 50,000 nested frames next to a record left out.
- Targets of no finite area or length, assemblies, composite tolerances, common datums, the edition in the plan, and a fault in a body.

The assembly with every record is read back by the test in https://github.com/tangency-labs/scx/pull/439; nothing is added for it here.

`src/write/edition/tests.rs`, where a test gives a record a later edition itself: `Refuse` refuses for a named edition too; both reasons for leaving out are one list; a record that cannot be written, and one that goes because of it, do not raise the edition.

**Existing tests:** `pmi_that_cannot_be_written_refuses_the_whole_write` in `tests/write/pmi.rs` and the helper of `dimensions_that_cannot_be_written_refuse_the_export` and `angles_are_written_as_angular_locations_in_the_exports_angle_unit` in `tests/sc_b20_step.rs` relied on refusing being the default. They now ask for it with `refusing_unwritable`. Their expected values are unchanged.

## Review findings

- **5050418188** (copy in `kept()`): confirmed, fixed in `314ccaad`. With one record left out, a composite tolerance of 50,000 nested frames overflowed the stack; without one it was written. The counts are now read off the borrowed records, by the function `Pmi::counts` uses too (`src/pmi/counts.rs`). Test: `a_deep_composite_tolerance_stays_when_another_record_is_left_out`, which aborted before the fix.
- **5050418194** (target of no finite area): confirmed, fixed in `0a393338`. `LeaveOut` returned `Exchange(.. NonFiniteReal(inf))` and no file. The target is now left out as described above. Test: `a_target_whose_area_or_length_is_not_finite_is_left_out`, which failed before the fix. It covers a rectangle and a circular curve too, which had the same fault.

## Checks run

**final: `a20d18af89a6fe505b6baed9bbcbd4056854ab22`**, which has `328838dc` of https://github.com/tangency-labs/scx/pull/439 merged in. These ran on that commit:

- `cargo xtask lint` (format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- All 42 test programs of `scx-step` (library and `tests/`): 861 tests passed, 0 failed, 11 ignored (all marked so on `main`). The NIST PMI files were there, so the tests that read them did. The crate has no doctests.
- `cargo test -p scx-iges -p scx-cadir -p scx-cadir-model`: 95 passed, 0 failed.
- `cargo test -p scx-rig`: 100 passed, 0 failed.

`main` is at `b5333a66` now. Its commits since `3e3dc89396` do not touch `scx-step` or `scx-p21`, and the branch merges without conflict; the tests were not repeated on the merge.

Not run: the tests of `scx-difftest`, which uses `scx-step` too (it passes Clippy), and `scx-bench`, which was not built.

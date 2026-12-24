scx-step: STEP export can leave out PMI records it cannot write, and lists them

Closes https://github.com/tangency-labs/scx/issues/422 together with https://github.com/tangency-labs/scx/pull/439 (branch `claude/step-export-edition`; tracker: https://github.com/tangency-labs/scx/issues/436).

**Stacked on `claude/step-export-edition`; land that one first.** Only the commits after `141cee0c` belong to this PR.

## What changes

One PMI record that cannot be written stops the whole STEP file today: a dimension of 0 mm is enough. The caller learns about the first such record only, and only by writing.

- `WriteOptions::unwritable` is `OnUnwritable::Refuse` or `OnUnwritable::LeaveOut` (builder: `WriteOptions::leaving_out_unwritable`). With `LeaveOut` the file is written without the records that cannot be, and `Written::omitted` lists each one as `Omitted::Pmi { record, cause }` with the index of its part.
- What rests on a record left out goes with it. A tolerance or datum target whose datum was left out is left out too and listed with the new cause `PmiCause::DatumLeftOut`.
- The counts the file states (CAx-IF recommended practice for PMI, 10.1.1) are of what is in the file.
- `write::plan(parts, root, options, cx)` returns the same list without a file, for an export dialog to show before anything is saved.

**The default stays `Refuse`, as today**: same error, same record, no file. Whether applications may leave records out is an open decision in the tracker (decision 4), and this PR does not take it.

All records of a part are now checked before the first one is written (`src/write/pmi/check.rs`). The checks were moved there from the writing functions in `src/write/pmi.rs`, in the same order and with the same causes. So a record left out leaves no entity behind.

## Decisions to look at

- **A tolerance also goes when only a datum target of its datum was left out** (`PmiCause::DatumTargetLeftOut`). The issue does not ask for this. The targets establish the datum (ISO 5459, ASME Y14.5), so with fewer targets it is another datum. The datum itself and its other targets stay in the file. One consequence: area and curve targets are never written, so with `LeaveOut` the tolerances to such a datum are left out too.
- **Letters given to two datums**: the tolerances that name them are left out, because which datum was meant is unknown.
- **A datum target too large for its validation property** (`PmiCause::TargetExtent`): a circle of 1e200 mm has no finite area to state. It is left out when validation properties are asked for, and written when they are not. `Refuse` still gives the exchange structure's error, as today.
- **A composite tolerance is one record.** It is written whole or not at all.
- **A size that establishes a datum** takes that datum with it.
- **A part with no record left** has no PMI in the file: no standard and no counts either.
- **Only PMI records can be left out.** A fault in a body, material or colour refuses the file with either setting.
- **`plan` runs the code of `write`** up to the header and the text, so the two lists cannot differ. It therefore costs nearly as much as a write, including the measurements for the validation properties.
- The type is called `OnUnwritable` because the module already has an `Unwritable`.

## Limits

- If a record that is left out is on the seam of a whole sphere, that seam is still written: the bodies are written before the records are checked.
- When a part has both a PMI fault and a fault that only the exchange layer finds in an earlier record, `Refuse` now reports the PMI fault first.
- `docs/api` was not regenerated.

## Tests

`tests/write/left_out.rs`:

- Three dimensions, the third of 0 mm: `Refuse` gives the error of today; `LeaveOut` gives a file with two dimensions, one entry `Dimension(2)`, `NotALength { value: 0.0 }`, and a stated count of 2.
- Datum A cannot be written, two tolerances refer to it, a third does not: one tolerance in the file, three entries.
- For each case of the existing test `pmi_that_cannot_be_written_refuses_the_whole_write`, the file is byte for byte the one of the PMI with the listed records taken out by hand, and `plan` gives the same list or the same refusal.
- When everything can be written, the list is empty and the bytes are the same with either setting, and equal to `tests/data/plate_pmi.step`, written at `3e3dc89396`.
- A composite tolerance of 50,000 nested frames is written beside a record left out, and the file is the one without that record.
- A circular, a rectangular and a curved target of no finite area or length: left out with what rests on it, refused as today with `Refuse`, written without validation properties.
- Assemblies, composite tolerances, common datums, sizes that establish a datum, datum targets, a part left with no record, and a fault in a body.

The cases of the existing refusal test moved into a function that both tests use. No expected value changed.

## Review findings

- **5050418188** (copy in `kept()`): confirmed, fixed in `314ccaad`. With one record left out, a composite tolerance of 50,000 nested frames overflowed the stack; without one it was written. The copy is gone: the counts are read off the borrowed records, by the function `Pmi::counts` uses too (`src/pmi/counts.rs`). Test: `a_deep_composite_tolerance_stays_when_another_record_is_left_out`, which aborted before the fix.
- **5050418194** (target of no finite area): confirmed, fixed in `0a393338`. `LeaveOut` returned `Exchange(.. NonFiniteReal(inf))` and no file. The target is now left out as described above. Test: `a_target_whose_area_or_length_is_not_finite_is_left_out`, which failed before the fix. It covers a rectangle and a circular curve too, which had the same fault.

## Checks run

On the head, `0a393338`, based on `main` at `3e3dc89396`:

- `cargo xtask lint` (format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- All 42 test programs of `scx-step` (library and `tests/`): 849 tests passed, 0 failed, 11 ignored (all marked so on `main`). The crate has no doctests.
- `cargo test -p scx-iges -p scx-cadir -p scx-cadir-model`: 95 passed, 0 failed.
- `cargo test -p scx-rig`: 100 passed, 0 failed.

`main` has moved to `b5333a66` since. Those commits do not touch `scx-step` or `scx-p21`, and the branch merges without conflict; the tests were not repeated on the merge.

Not run: the tests of `scx-difftest`, which uses `scx-step` too (it passes Clippy), and `scx-bench`, which was not built.

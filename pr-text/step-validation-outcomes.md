scx-step: every validation value a STEP file states gets an answer: matches, differs, not checked or not stated

Part of #428 (point 1).

Base: `main` (`3e3dc893`). Head: `claude/step-validation-outcomes`, `c3e4d50d`. The first of a stack; `claude/step-validation-assembly` follows on it.

## What changes and why

`validation::check` returns only differences. A value it could not compare (a unit whose size is not known, a value that does not read, a body that did not come in, a name scx does not compare, a total over an assembly) was passed over in silence, so the caller could not tell it from a value that is right.

`validation::compare(&Exchange, &Found) -> Report` gives an `Answer` for each value, with one of four outcomes:

- `Matches`
- `Differs { stated, found }`
- `NotChecked { why }`, with the entity at fault: the unit, the item that does not read, the body that did not come in or could not be measured
- `NotStated`, for a value the CAx-IF practice (section 4.5) asks every file to state of a part and this one does not

`Report::outcome` is the whole file's: the first difference, else the first value not checked, else `Matches`, else `NotStated`. `Answer` has a `Display` for messages.

`read`, `covered` and `check` keep their signatures and results. They and `compare` use one judgement and one limit (`RELATIVE`, 0.1 %), so they cannot disagree.

The walk of the properties is now bounded (four steps for each entity of the file, six elements for each derived unit). Before, a file whose properties each list every item asked for a number of steps that grows with the square of its size. `compare` says so with `Why::TooMany`.

## Decisions

- `compare` takes only units whose size the file states. A measure in a `CONTEXT_DEPENDENT_UNIT` is `NotChecked` and names the unit. `read` and `check` still take such a unit as a millimetre, as the geometry reader does.
- Values of names scx does not compare are answered once for each name and property, a cloud of sampling points once.
- A wetted area stands for the surface area when it is decided what a file does not state (figure 21 of the practice).
- `Measured::shells` now says what it always had to be: the shells of the body's solid regions. `Brep::shells` also counts the outside region's, and a caller that passes those gets every wetted area as not checked. The adapter in `tests/sc_b18_step.rs` counts that way; SolidCraft's own should be looked at.

## Limits

- The limits are the same as before. The practice's own (0.5 %, 0.02 mm + 0.1 % of the size) and a way to set them come later in the stack (point 8).
- Values of occurrences, assemblies, single faces or edges, meshes and attributes are `NotChecked` here (points 2 to 7).
- No data file was added, so `tests/data/NOTICE` has no new row; the tests write their files themselves.

## Checks

On `c3e4d50d`:

- `cargo clippy -p scx-step --all-targets -- -D warnings`: clean.
- Whole tests of `scx-step`, one test program at a time, with the 33 NIST PMI files in `SCX_CORPUS_CACHE`: running. Finished so far, 0 failed: `sc_b17_step` 13, `sc_b18_step` 60, `sc_b19_step` 61, `sc_b20_step` 76, `sc_delta_open_hole` 1, `repin_c20_round_trip` 1.
- On the commit before it (`37ae4cda`, the same but for the count of steps on list entries that are no references): `validation` 9, `validation_outcomes` 13, `write` 60, `sc_b18_step` 60 passed, 0 failed. `no_nist_value_that_matched_differs` is one of the 13: the 37 values of the 33 NIST files that `main` finds right all match.
- `cargo xtask lint`: running.

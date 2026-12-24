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

- Whole tests of `scx-step`, all 43 test programs, with the 33 NIST PMI files in `SCX_CORPUS_CACHE`: 849 passed, 0 failed, 11 ignored (those the crate marks so).
- `no_nist_value_that_matched_differs` is among them: the 37 values of the 33 NIST files that `main` finds right all match.
- `cargo xtask lint`: passed (format, Clippy with `-D warnings`, layers and the other checks). `cargo metadata --locked`: passed.

Not run: the tests of other crates, and `cargo clippy --workspace` apart from what `cargo xtask lint` runs.

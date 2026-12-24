scx-p21: a unit with an SI prefix STEP does not define has no stated size

Status: final, head `6eaf5dc7219ed3b93912c7ee8f01cfd844b9931c`.

Part of https://github.com/tangency-labs/scx/issues/292. Fixes finding 5050522541 on https://github.com/tangency-labs/scx/pull/447 and the scx half of `step-si-prefix-unknown-enum-is-one` in `docs/12-solidcore-bugs.md` (PF5701).

Branch `claude/step-unknown-si-prefix`, head `6eaf5dc7219ed3b93912c7ee8f01cfd844b9931c`, stacked on `claude/step-unknown-length-unit` (https://github.com/tangency-labs/scx/pull/437) at `bf7376609f481f222ae1811b16d3c151392a467c`, which has to land first.

## The fault

`si_prefix()` in `crates/scx-p21/src/units.rs` read a prefix that is not one of ISO 10303-41's as factor 1. `SI_UNIT(.BOGUS.,.METRE.)` became a metre. `unknown_prefix()` was only asked for the length unit a context names itself, which is imported as unprefixed and reported (`ImportWarning::UnknownPrefix`). Everything else was read without a word:

- a length unit converted from such a metre: a 20 x 30 x 10 block in an "inch" of 25.4 `.WIBBLE.` metres came in as 9.8e16 mm³ with an empty report;
- a plane angle unit, itself or converted;
- a density, a validation volume or area and a PMI edge length. With #447, a validation value in such a unit was even answered with "Matches".

## What changes

- `si_prefix()` returns `None` for an undefined prefix, and the unit then has no stated size, like the other unreadable units of #437. `unit_factor`, `length_mm` and `grams` return `None` for it and for a conversion of it.
- Geometry in such a conversion or angle unit is refused with `NoUnits`, or read in the units given by `assuming_units`, which the report names. A figure in such a unit is not read.
- `t_p21` compares these units with what the pin reads (no prefix), as it does for the other units of no stated size.
- `docs/12-solidcore-bugs.md` says what scx does now.

## For the maintainers to decide

**The length unit a context names itself is unchanged**: still read as unprefixed, with the warning. `docs/04-decisions.md` accepts that (12-20, pin #34933), and `a_length_unit_with_a_prefix_step_does_not_define_is_named_in_the_warnings` in `crates/scx-step/tests/synthetic.rs` pins the 1000 mm. This leaves one inconsistency: a file in `.BOGUS.` metres is imported with a warning, a file in inches of `.BOGUS.` metres is refused. To refuse both, drop `unprefixed_length()` from `context()` and change that test; `ImportWarning::UnknownPrefix` then has no use left. That changes a ruled behaviour and an expected value, so it is not done here.

## Merging

- Merges without conflict with `main` at `b5333a66`, #447 at `8315835c` and `claude/step-short-names` at `9e834674`.
- One conflict with #460 at `4c40cb37`, which turned `grams_at` into `in_si`. `si_prefix()` now returns an `Option`, so its line becomes `.then(|| si_prefix(si.first())).flatten()`; that covers `seconds` too. The old line does not compile, so it cannot be missed.

## Checks

The fault first, with `units.rs` of `bf737660`: `an_undefined_si_prefix_states_no_size` (`scx-p21`), `a_figure_in_an_undefined_prefix_is_not_read` (`scx-step`, new file `unknown_prefix.rs`) and two tests of `unreadable_units.rs` with the new cases fail.

| Case | Before | Now |
| --- | --- | --- |
| Inch of an undefined metre as the context's length | read, empty report | `NoUnits` (length) |
| Undefined radian, and a degree of it | read, empty report | `NoUnits` (angle) |
| Undefined unit only on the uncertainty | read as unprefixed | read in the context's length unit |
| Validation volume, density, PMI length; unit and conversion | read | not read |
| Undefined gram, and a pound of it | density read | density not read |
| The context's own length unit | 1000 mm and a warning | unchanged |

Finding 5050522541, in a local merge with #447 (`8315835c`), not pushed: a volume and a centre in an undefined metre and in a conversion of it. With the `units.rs` of #437 all four answer `Matches`; with this branch all four answer `NotChecked` for the unit. The 20 tests of `validation_outcomes.rs` run there pass, that probe among them.

At `e159ab98` (the head only adds a doc comment in `report.rs`):

- All test programs of `scx-p21` and `scx-step`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 964 passed, 0 failed, 11 ignored (all marked so in the repository). No expected value was changed.
- `cargo test -p scx-difftest --test diff t_p21`: 9 passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

At the head `6eaf5dc7`:

- `cargo xtask lint`: passed (without a pin checkout, so the header records were not compared).
- `unknown_prefix`, `unreadable_units` and `synthetic` of `scx-step` again: 26 passed, 0 failed, 1 ignored.

The resolution of the conflict with #460 was tried in a local merge: the 16 unit tests of `units.rs` pass there.

Not run: the tests of the other crates.

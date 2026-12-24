scx-p21: a length or plane angle unit of no stated size is missing, not 1

Part of https://github.com/tangency-labs/scx/issues/292 (the unit fault; the short entity names are the follow-up `claude/step-short-names`, stacked on this branch).

Branch `claude/step-unknown-length-unit`, head `bf7376609f481f222ae1811b16d3c151392a467c` (see the follow-up commit below; the change itself is `a037f9c98fecb00d3ef4d19548c8c79a51957f06`), based on `main` at `3e3dc89396f2a5fd5b38f0728e25533565440f47`.

## The fault

`factor` in `crates/scx-p21/src/units.rs` gave a length or plane angle unit the factor 1 when it had neither an `SI_UNIT` nor a `CONVERSION_BASED_UNIT` record it could read. A 20 x 30 x 10 block in metres whose `SI_UNIT` record has an invented name was imported as 6000 mm³ with an empty report. The right volume is 6e12 mm³. A conversion based on such a unit was read the same way.

## What changes

- `unit_factor` returns `None` for a length or plane angle unit whose size no record states: an unknown record name, a `CONTEXT_DEPENDENT_UNIT`, no size record at all, or a conversion of any of these. The context then has `Unit::Missing`, as it already has for an `SI_UNIT` with an unknown base.
- `scx-step` therefore refuses the import with the existing `StepError::NoUnits`. With `ReadOptions::assuming_units` it reads the file in the units the caller names, and the report lists them in `assumed`.
- An uncertainty whose unit is not a length by its record is left out whether or not its size can be read. Without this, an angle uncertainty in an unreadable unit would now have been taken for a length tolerance.
- The `t_p21` comparison with the pin counts these units as a known pin defect and compares the size the pin guesses (follow-up commit below).
- Research note 74 §23.7 records the behaviour.

## Decisions

- Refused, not imported with a warning. The size is unknown and no guess is better than another. This is the rule research note 74 §23.6 already has for an unknown SI base, it needs no new error type, and `assuming_units` is the way to read the file anyway.
- Plane angle units follow the same rule, because the same line guessed for both.
- Units of any other kind (mass, solid angle and so on) keep the factor 1.
- If a context lists one length unit that can be read and one that cannot, the readable one is used, as was already so for an unknown SI base.

## Limits

- An unknown SI prefix in the base unit of a conversion is still read as 1 without a report: an inch based on a metre with an invented prefix gives 25400 mm. The same prefix on the context's own unit is reported. This is not in the issue's table and is not changed here.
- A `LENGTH_UNIT` whose `SI_UNIT` names `.RADIAN.` still reads as 1 mm. The existing test `a_unit_whose_si_base_is_not_its_kind_has_no_strict_size` pins that.
- `docs/04-decisions.md` is not edited.

## Checks

The fault first: with `units.rs` of `main` (`3e3dc893`), 3 of the 4 tests in the new `crates/scx-step/tests/unreadable_units.rs` fail, with the block read as 6000 mm³ and an empty report. The fourth is the control with a readable unit.

At `a037f9c9`:

- All test programs of `scx-p21` and `scx-step`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 961 passed, 0 failed, 11 ignored (all marked so in the repository). No expected value was changed.
- `cargo fmt -p scx-p21 -p scx-step -p scx-difftest -- --check`: clean.
- `cargo clippy -p scx-p21 -p scx-step -p scx-difftest --all-targets -- -D warnings`: clean.

At `bf737660` (only `t_p21.rs` and the research note differ from `a037f9c9`):

- `cargo test -p scx-difftest --test diff t_p21`: 9 passed. The pin's 9 STEP fixtures agree with 0 mismatches (3,814 entities, 85 units, 17 contexts). None of them has a unit without a stated size. `SCX_P21_CORPUS` was not set.
- `cargo clippy -p scx-difftest --all-targets -- -D warnings`: clean, and `cargo fmt -p scx-difftest` leaves no change.

Not run: the tests of the other crates.

## Follow-up commit `bf737660`: the finding on `t_p21.rs`

The finding is right, and it reached further than reported. scx refuses an inch of 25.4 `WIBBLE_UNIT`, the pin reads 25.4, and the excuse for the pin's defect only knew the factor 1. With such a file in the corpus the comparison reported the unit, the context, the geometry read in that unit and the product structure. It was so for a conversion of an `SI_UNIT` with an unknown base already before this PR (from reading the code, not run there); for the other units it came with `a037f9c9`.

- Shown first: the new test `p21_units_of_no_stated_size` compares ten small parts (length and angle, the unit itself and a conversion of it, an unreadable unit only on the uncertainty, one beside a unit that can be read, and a control with every size stated). On the old comparison it fails with 32 mismatches; the control has none.
- The fix does not widen the excuse. The comparison gives a unit of no stated size the 1 mm or 1 rad the pin takes it for, and then compares unit, context, uncertainty, geometry and product with the pin as for any other file. A pin value other than the guess is still a mismatch; the test checks that by doubling it.
- Where a context lists two different units, the geometry is now read in the last one, as the pin does, not in millimetres.
- The pin itself was not run, and its record cannot be extended without its checkout. The test writes the pin's answers out from its rule (factor 1 for a unit of no stated size); the contexts are given as numbers.

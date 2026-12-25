scx-p21: a unit with an SI prefix STEP does not define has no stated size

final: `ecd6403cda2a763bd5c437ec6e44ee0b0df82212`

Part of https://github.com/tangency-labs/scx/issues/292. Fixes finding 5050522541 on https://github.com/tangency-labs/scx/pull/447, finding 5050278947 on https://github.com/tangency-labs/scx/pull/437 and the scx half of `step-si-prefix-unknown-enum-is-one` in `docs/12-solidcore-bugs.md` (PF5701).

Branch `claude/step-unknown-si-prefix`, head `ecd6403cda2a763bd5c437ec6e44ee0b0df82212`, stacked on `claude/step-unknown-length-unit` (https://github.com/tangency-labs/scx/pull/437) at `bf7376609f481f222ae1811b16d3c151392a467c`, which has to land first.

## The fault

`si_prefix()` in `crates/scx-p21/src/units.rs` read a prefix that is not one of ISO 10303-41's as factor 1. `SI_UNIT(.BOGUS.,.METRE.)` became a metre. `unknown_prefix()` was only asked for the length unit a context names itself, which is imported as unprefixed and reported (`ImportWarning::UnknownPrefix`). Everything else was read without a word:

- a length unit converted from such a metre: a 20 x 30 x 10 block in an "inch" of 25.4 `.WIBBLE.` metres came in as 9.8e16 mm³ with an empty report;
- a plane angle unit, itself or converted;
- a density, a validation volume or area and a PMI edge length. With #447, a validation value in such a unit was even answered with "Matches".

## What changes

- `si_prefix()` returns `None` for an undefined prefix, and the unit then has no stated size, like the other unreadable units of #437. `unit_factor`, `length_mm` and `grams` return `None` for it and for a conversion of it.
- Geometry in such a conversion or angle unit is refused with `NoUnits`, or read in the units given by `assuming_units`, which the report names. A figure in such a unit is not read.
- `t_p21` compares these units with what the pin reads (no prefix), as it does for the other units of no stated size.
- `t_p21` counts a unit of no stated size as the pin's known defect only where the pin's recorded size is the guess (finding 5050278947). It was counted before the comparison, so a unit with another size was a mismatch and in that count as well. The run failed either way; only the summary was wrong.
- The importer's warning about the context's own length unit is no longer lost when another length unit is listed after it (finding 5051135921).
- Where the guess for a unit of no stated size makes a conflict the file does not have, `t_p21` compares what the pin reads in the last of the two (finding 5051135913).
- `docs/12-solidcore-bugs.md` says what scx does now.

## For the maintainers to decide

**The length unit a context names itself is unchanged**: still read as unprefixed, with the warning. `docs/04-decisions.md` accepts that (12-20, pin #34933), and `a_length_unit_with_a_prefix_step_does_not_define_is_named_in_the_warnings` in `crates/scx-step/tests/synthetic.rs` pins the 1000 mm. This leaves one inconsistency: a file in `.BOGUS.` metres is imported with a warning, a file in inches of `.BOGUS.` metres is refused. To refuse both, drop `unprefixed_length()` from `context()` and change that test; `ImportWarning::UnknownPrefix` then has no use left. That changes a ruled behaviour and an expected value, so it is not done here.

## Review findings

Both were reproduced on `9277a0b7` by their tests first and are fixed in `ecd6403c`.

- 5051135921: valid. `context()` cleared `unknown_prefix` at every later length unit. Besides the case of the finding, a `.BOGUS.` metre and then a metre, it also happened with a `.BOGUS.` metre and then an inch of it. The inch has no stated size since this branch, so the 1000 mm came from the `.BOGUS.` metre alone, and nothing was reported; before this branch that file was refused as conflicting. The last length unit with an undefined prefix now stays named, as the documentation of `Context::unknown_prefix` says. Test: `an_undefined_prefix_is_named_beside_another_length_unit`.
- 5051135913: valid, and the product structure was passed over as well as the length and the uncertainty. The fix is another one than proposed: the exchange with the guesses lists only the last of the two units, the one the pin keeps, and context, geometry and product are then compared as in any other file. Two different units that the file itself states are still counted and not compared, as research note 74 has it; the proposed change would have altered that too. Test: `p21_units_of_no_stated_size`, with three more cases, and for every case a wrong length, angle, uncertainty and product, each of which must be one mismatch.

## Merging

- Merges without conflict with `main` at `b5333a66`, #447 at `d9ad128d` and `claude/step-short-names` at `d06fcf87`.
- #447 also makes `length_mm` return `None` for an undefined prefix. This branch's version applies: `si_prefix()` returns an `Option`, so every reader has the rule. The extra `unknown_prefix(ex, id)` test that #447 puts on the strict branch of `factor` then changes nothing and can go.
- #460 at `725d5657` has the same rule for its strict readers, with a `stated_prefix()` of its own, and conflicts in `units.rs`, with #437 too. Tried in a local merge, not pushed:
  - keep this branch's side of all five conflicts, which drops `stated_prefix()`;
  - in `in_si` write `return si_prefix(si.first()).filter(|_| si.get(1).and_then(Param::as_enum) == Some(kind.1));`
  - the last line of #460's test `a_prefix_step_does_not_define_states_no_size` states that geometry still reads the unit as 1000 mm. With this branch `unit_factor` gives `None` there. That is the difference between the two branches and has to be changed knowingly. #460's other tests in the files named under Checks hold.

## Checks

The faults first. With `units.rs` of `bf737660`: `an_undefined_si_prefix_states_no_size` (`scx-p21`), `a_figure_in_an_undefined_prefix_is_not_read` (`scx-step`, new file `unknown_prefix.rs`) and two tests of `unreadable_units.rs` with the new cases fail. With the count of `6eaf5dc7`, `p21_units_of_no_stated_size` fails where the pin's size is doubled (2 counted, 1 right).

| Case | Before | Now |
| --- | --- | --- |
| Inch of an undefined metre as the context's length | read, empty report | `NoUnits` (length) |
| Undefined radian, and a degree of it | read, empty report | `NoUnits` (angle) |
| Undefined unit only on the uncertainty | read as unprefixed | read in the context's length unit |
| Validation volume, density, PMI length; unit and conversion | read | not read |
| Undefined gram, and a pound of it | density read | density not read |
| The context's own length unit | 1000 mm and a warning | unchanged |

Finding 5050522541, in a local merge with #447 (`8315835c`), not pushed: a volume and a centre in an undefined metre and in a conversion of it. With the `units.rs` of #437 all four answer `Matches`; with this branch all four answer `NotChecked` for the unit. The 20 tests of `validation_outcomes.rs` run there pass, that probe among them. With #447's newer head `d9ad128d` merged locally into this head, the unit tests of `scx-p21` pass, and of `scx-step` the unit tests, `validation_outcomes`, `validation`, `unknown_prefix`, `unreadable_units`, `synthetic`, `sc_b20_step` and `sc_step_part_number` (320 passed, 0 failed, 2 ignored).

At the head `ecd6403c`:

- All test programs of `scx-p21` and `scx-step`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 965 passed, 0 failed, 11 ignored (all marked so in the repository). No expected value was changed.
- `cargo test -p scx-difftest --test diff t_p21`: 9 passed.
- `cargo xtask lint`: passed (without a pin checkout, so the header records were not compared).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

With #460 at `725d5657` merged locally as described above, the unit tests of `scx-p21` and `scx-step` and `attributes`, `synthetic`, `unknown_prefix` and `unreadable_units` pass (258 passed, 0 failed, 1 ignored).

Not run: the tests of the other crates, and the rest of `scx-difftest`.

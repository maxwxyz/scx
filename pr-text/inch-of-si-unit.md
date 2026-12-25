scx-step: an inch of a simple SI_UNIT is 25.4 mm for the bodies, the PMI, the validation properties and the materials

Part of #436.

## Problem

A STEP unit can be written as a simple or as a complex instance. In a simple one the dimensions come first, because `dimensions` is an attribute of the supertype `named_unit`:

```
#1=SI_UNIT(*,.CENTI.,.METRE.);
#2=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.));
```

The readers took the values by their place in the complex form. An inch given as 2.54 of `#1` went wrong in two ways:

- **Geometry.** `unit_factor` took `.CENTI.` for the base unit. That base is unknown, so the inch had no size and the import was refused with `no_units`.
- **PMI.** `pmi.rs` had a unit reader of its own, `unit_scale`. It took the `*` for a missing prefix and, with no `LENGTH_UNIT` beside it, the metre for 1. A dimension of 1 inch was read as 2.54 mm and a tolerance of 0.02 inch as 0.0508 mm, without a word.

Validation properties and densities in such an inch were not read.

`unit_scale` also disagreed with the geometry where the file reads today. With the factor in `(NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))` the block was 98,322.384 mm³ and the dimension on it 0.0254 mm.

## Change

`scx_p21::units` has one function, `stated`, that reads the size of a unit in either form. `unit_factor`, `length_mm` and `grams` take it from there, and the PMI now uses `unit_factor`. `unit_scale` is removed. Geometry, PMI, validation properties, PMI validation properties, materials and tessellated bodies all get the same size.

Two functions are new and public:

- `units::declared` gives the attributes that a unit's own type declares, in either form.
- `units::listed` gives the length and angle units of a context. The validation reader uses it, so that it finds the unit the geometry finds.

The unit functions take the instances from whatever the caller has, through the new trait `exchange::Lookup`: the `Exchange`, which asks each DATA section in turn, or its `InIdOrder`, which halves one list. So there is one rule for the size of a unit and no second copy of it. The PMI passes the list it uses for every other entity, for the unit of a measure and for the context of a placed datum target. A unit and what it is converted from are looked up once, or twice where the unit's type does not say what it measures.

This contains #485, which changes the same lines, and has to land after it. #485 conflicted with `main`. The conflicts are resolved so that a prefix STEP does not define reads as #485 has it, and an uncertainty in a unit without a size of its own stays unread, as `main` has it. One expectation of #485's test `an_undefined_si_prefix_states_no_size` changed with that.

## Before and after

The block of 1 x 2 x 3 inches with a dimension of 1 inch, a flatness of 0.02 inch and its validation properties. "Before" was run on `main` at 3d2378facc with the same test files.

| The inch in the file | Volume before | Dimension, flatness before | Validation volume before | After |
|---|---|---|---|---|
| 2.54 of the complex centimetre | 98,322.384 mm³ | 25.4 mm, 0.508 mm | 98,322.384 mm³ | the same |
| 2.54 of `SI_UNIT(*,.CENTI.,.METRE.)` | refused | 2.54 mm, 0.0508 mm | not read | 98,322.384 mm³, 25.4 mm, 0.508 mm, 98,322.384 mm³ |
| 0.0254 of `SI_UNIT(*,$,.METRE.)` | refused | 0.0254 mm, 0.000508 mm | not read | as above |
| 25.4 of `SI_UNIT(*,.MILLI.,.METRE.)` | refused | 25.4 mm, 0.508 mm | not read | as above |
| 25400 of `SI_UNIT(*,.MICRO.,.METRE.)` | refused | 25,400 mm, 508 mm | not read | as above |
| 2.54 of `(NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))` | 98,322.384 mm³ | 0.0254 mm, 0.000508 mm | not read | as above |
| `CONVERSION_BASED_UNIT(#9,'INCH',#8)`, the inch itself a simple instance | refused | not read | not read | as above |
| the factor as `(LENGTH_MEASURE_WITH_UNIT()MEASURE_WITH_UNIT(..)..)`, an empty record first | refused | 25.4 mm, 0.508 mm | 98,322.384 mm³ | as above |
| the factor as `MEASURE_REPRESENTATION_ITEM('inch',..,#8)` | refused | not read | not read | as above |

An SI unit that is the context's own unit in one of these forms was a missing unit and is now read. A degree of `SI_UNIT(*,$,.RADIAN.)` had no size for the geometry and is now read.

### What changes for a file that is read today

- **PMI in the forms of the table.** The old value was wrong by the prefix, by 1,000, or both.
- **A `LENGTH_UNIT` whose `SI_UNIT` names the radian** (or a plane angle unit that names the metre). The geometry read the radian as 1 mm, the PMI as 1,000 mm and the validation properties not at all. No size can be right there. The unit is now one without a size for all of them, so the import names it as missing. An existing test expected 1 mm from the geometry; it now expects none.
- **An uncertainty in a simple SI unit** was left out as one that is no length. It is now the uncertainty the file states.
- **A PMI value in a unit that is neither a length nor an angle**, such as the steradian, was read by its prefix alone and is now skipped with `NoValue`. A chain of five conversions, which the PMI followed and the geometry did not, is skipped too.
- **A PMI value with one of the SI prefixes** other than milli, centi, deci, kilo and micro was skipped. It is now read, as the geometry reads it.

## Limits

- A unit whose size cannot be told has none for any reader and is never taken for 1. A conversion that comes back to itself, or that has more than four steps, ends in the same refusal.
- `Context::unreadable` names such a unit where its type or its SI base says that it is a length or an angle. A simple unit that says neither is not in that list. The import is still refused for the missing length unit.
- A unit without `LENGTH_UNIT` or `PLANE_ANGLE_UNIT` is not taken for a second unit of a context that lists one with it. So a context that reads today keeps its unit.
- The length unit of a context with a prefix STEP does not define is still read as one without a prefix, with the warning, but only where `LENGTH_UNIT` says that it is a length.
- The validation properties, the materials, the PMI validation properties and the import look their entities up in the exchange, as on `main`, and so does the PMI for the axis placement of a placed datum target. In a file of very many DATA sections that is still one look through the sections for each entity.
- Other quantities (time, force, temperature) are not read here. #460 adds its own readers for plane angles and seconds and a `units::declared` with the same name and signature. The one that lands second has to be merged by hand in `units.rs`.

## Checks

All on 2e375e7e6b, on Linux x86-64, except where another commit is named.

- `crates/scx-step/tests/inch_of_si_unit.rs`, 7 tests. The block of 1 x 2 x 3 inches in 160 spellings: the inch as a simple and a complex instance, of the metre, centimetre, millimetre and micrometre in four forms, with the factor in four forms, and of a foot and a mil that are converted themselves. In each the volume is 98,322.384 mm³, the dimension 25.4 mm with its deviations, the flatness 0.508 mm, the validation volume, area and centre agree, and `compare` answers `Matches`. The same for contexts in an SI unit, a degree of a radian in four forms (PMI angle, and a cone's half angle in the geometry), a density per cubic inch, and nine units without a size and a length in radians, which every reader refuses. On `main` 6 of the 7 fail; the one that passes is the block in millimetres.
- `scx-p21`: seven new tests in `units.rs`, on the forms above, the bound on conversions, cycles, units beside one another in a context, uncertainties, and how many instances a unit asks for. The last one counts: 1 for an SI unit, 3 for an inch, 5 for a foot of inches, 10 for a context with the foot, a radian, a steradian and an uncertainty, the same in one DATA section and in 515, from the exchange and from the list. Three existing ones have a new expectation: `a_complex_inch_factor_is_read_for_a_density_and_not_for_geometry` (geometry now reads it), `a_unit_whose_si_base_is_not_its_kind_has_no_strict_size` (the length in radians, above) and `an_undefined_si_prefix_states_no_size` (a unit of the metre without a type is now a length, so its undefined prefix leaves it without a size). The first two have new names.
- `scx-step`: a new test in `pmi/losses.rs` reads 1,000 tolerances with each entity in a DATA section of its own, 500 in one inch that the last sections define and 500 each in an inch of its own. Read again by a reader that has the list but an empty exchange, the PMI is the same, so no unit is looked for section by section. The test fails when `measure` asks the exchange.
- Lookups counted at 7a8e1422f3, after which only tests and a document changed, with a counter in `Exchange::get` that is not part of this, over the 33 NIST files and the 128 STEP files in the repository. No file asks more often than on `main` in any of the five readers:

  | Reader | `main` | This |
  |---|---|---|
  | PMI | 383 | 76 |
  | Validation properties | 3,316 | 3,201 |
  | Materials | 2,548 | 2,548 |
  | PMI validation properties | 12,305 | 11,506 |
  | Import | 604,376 | 601,924 |

  16,000 tolerances in 16,001 DATA sections: `pmi::read` asks the exchange 0 times on both and takes 18 ms on both.
- The 33 NIST files (17 AP242, 16 AP203) and the 128 STEP files in the repository, read with `main` and with this: the size of every unit, every context, the PMI, the validation properties, the PMI validation properties, the materials, the import report and the volume of every body are the same to the bit.
- The same 33 NIST files with each of their 668 named SI and conversion based units rewritten as a simple instance, by a script that is not part of this: all of the above is the same to the bit as for the original. On `main` 32 of the 33 are refused. The other one has no solids.
- All tests of `scx-p21`, `scx-step`, `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`, with the NIST files in `SCX_CORPUS_CACHE`: 1,545 passed, none failed, 10 are marked as ignored.
- `scx-difftest`, on the recorded answers of the pin: the 863 tests that the `difftest` job runs pass, and so does the rig corpus (`rig_corpus_progress`). `booleans_corpus_progress` ran out of memory beside two other corpus tests on this machine (16 GB) and passed by itself. `t_p21` has a new test, `p21_units_in_forms_the_pin_does_not_know`. Where a unit is in one of these forms, the comparison takes what the pin's reader makes of it (a simple centimetre is 1, so its inch is 2.54 mm) and counts it as the pin's defect. The recorded files have no such unit, so the pin's values in the new test are written by hand from its code as ported here.
- `cargo xtask lint`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo metadata --locked` pass.
- `scx-lab`: `step_round_trip`, its one test file that reads STEP, passed on 9ad8f7573b (2 tests).

Not run here: the form twins of `scx-difftest`, the other tests of `scx-lab`, and `scx-bench` and `scx-pin-record`, which need the pin's sources.

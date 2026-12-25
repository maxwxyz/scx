scx-p21: read every short entity name of ISO's list, and write none

final: `d06fcf872e3edc90f454967930cc5c1a5b3f3440`

Closes https://github.com/tangency-labs/scx/issues/292 (together with its base, `claude/step-unknown-length-unit`).

Branch `claude/step-short-names`, head `d06fcf872e3edc90f454967930cc5c1a5b3f3440`, stacked on `claude/step-unknown-length-unit` at `bf7376609f481f222ae1811b16d3c151392a467c`. That branch has to land first; it is based on `main` at `3e3dc89396f2a5fd5b38f0728e25533565440f47`.

## The fault

ISO 10303-21 §12.2.11 lets a file write any entity by its short name. `crates/scx-p21/src/text.rs` knew 36 of them. Among the missing ones are `ABSR` (`ADVANCED_BREP_SHAPE_REPRESENTATION`), `GUAC` (`GLOBAL_UNIT_ASSIGNED_CONTEXT`), `CYLSRF` (`CYLINDRICAL_SURFACE`) and `SUNT` (`SI_UNIT`), so a plain block or cylinder written in short names was not imported.

## What changes

- New module `crates/scx-p21/src/short_names.rs` with all 2,407 pairs of ISO's public list, sorted and looked up by binary search. Its header records the address, date, size, SHA-256 and terms of the list. The 36 pairs in `text.rs` are gone.
- `write` refuses an entity given by its short name (`Unwritable::ShortName`). It would read back under the long name, which breaks `parse(write(x)) == x`. That was already so for the 36 names, but the generated round trips never drew one; with the whole list they did (`SL`). The generator now draws another name in that case, and a new test pins the refusal. A HEADER record is no entity and keeps its name. No crate in the repository writes a short name.
- Research note 74 §23.8 records this.

## Decisions

- The whole list, not only the names a B-rep needs, so the next missing name does not cost another change.
- A Rust table in a module of its own, no data file read at run time and no new dependency.
- Forty entities, `LINE` for one, are their own short names. Those pairs stay in the table so that its count is ISO's.

## For the maintainers to decide

**Terms of the list.** The list itself carries no terms. The portal it is on says of its files: "You are permitted to use the electronic insert(s) available on this site, in their original format without any modifications for the purposes specified in their respective ISO standard(s)." This change takes the names and not the file, and the 36 earlier pairs cited the same source. Whether that is enough for the repository's licence policy is not settled here.

## Limits

- Only entity names are mapped. The names of typed parameters are read as written, as before.
- `docs/04-decisions.md` is not edited.

## Review findings

- 5051128282: valid, fixed in `d06fcf87`. The refusal stood in `record()`, which writes HEADER records too, and those are read with the name as written. A file with a HEADER record `SL(1)` was read and then not written. The refusal is now in a new `entity()`, which only the records of instances go through. Test: `a_header_record_with_a_short_name_is_written`; it failed before with `ShortName`.
- 5051128291: the assertion is added in `d06fcf87`, because the issue's table asks for closed bodies and the tests did not say so in one place. The gap the finding describes is not there, so no test can fail without it: `scx-brep` finishes no body in which the face at an open edge has material on one side only (`StructureCause::SidesDisagree`), and a face with the same shell on both sides counts for no volume. A solid of 6000 mm³ and 6 faces is therefore closed. Tried with the block's bottom face on edges of its own, at 0 to 5 mm from the walls: it was not built, each time with `SidesDisagree`. With one edge written twice the import joins the two copies.

## Merging

No conflict with `main` at `b5333a66`, #447 at `d9ad128d` or `claude/step-unknown-si-prefix` at `ecd6403c`. #460 at `725d5657` has a conflict in `units.rs` with the base branch (#437), not with this one.

## Checks

The fault first: with the 36 names (`a037f9c9`), all 4 tests in the new `crates/scx-step/tests/short_names.rs` fail (`WrongType` with `ABSR` found, `NoBodies`).

The issue's table as tests, all passed at `d06fcf87`:

| Case | Result |
| --- | --- |
| Block 20 x 30 x 10 mm, all names short | 6000 mm³, 6 faces |
| The same numbers in metres | 6e12 mm³ |
| Cylinder r 5, h 20, all names short | 1570.796 mm³, 3 faces |
| `CRTPNT`, `MNSLBR`, `ADVFC`, `LNGUNT`, `NMDUNT`, `ABSR`, `GUAC`, `CYLSRF`, `SUNT`, each alone | same exchange and import as with the long name |
| Length unit with an invented record name (`unreadable_units.rs`, base branch) | refused, `NoUnits` |

- `the_table_is_isos_list` (ignored by default, needs a copy of the list) passed against the downloaded file at `c0446f8c`; the table is unchanged since.
- At `d06fcf87`: all test programs of `scx-p21` and `scx-step`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 969 passed, 0 failed, 12 ignored (all marked so in the repository). No expected value was changed.
- At `d06fcf87`: `cargo xtask lint` passed (format, Clippy, layers, headers and source lints; without a pin checkout, so the header records were not compared), and `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- At `d06fcf87`: `cargo test -p scx-difftest --test diff t_p21`, 9 passed; the pin's 9 STEP fixtures agree with 0 mismatches. `SCX_P21_CORPUS` was not set.

Not run: the tests of the other crates.

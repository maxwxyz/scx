Damaged STEP files no longer keep the import busy for half a minute over a sign it cannot decide

Part of https://github.com/tangency-labs/scx/issues/436. Found by the fuzz targets of https://github.com/tangency-labs/scx/pull/498, where it is listed as a known limit. Base: `main` at `f61b022f77`.

## The problem

When a STEP solid is built, the import proves which side of each shell is material: it encloses the shell's volume between two bounds and refines them until both have the same sign (`scx_mass::volume_sign`). In `crates/scx-step/tests/data/spindle_pin_end_in_halves.step` (2.9 KB), change one number:

```
#15=CARTESIAN_POINT('',(0.3500000000000000,3.141592653589793,0.));
```

The import then worked for 25 s (the fuzz report) to 35 s (measured here) and refused the body with `SignUndecided`.

**Cause.** The changed point is a vertex 3.14 mm off its edges, on a pin 0.35 mm in radius. The enclosure allows for such a gap with a fixed bound for each corner, which no refinement narrows. Here these bounds add up to ±21.75 mm³. After 336 cells the volume itself was known to be 0.8587 ± 0.0001 mm³, so the sign was already out of reach. The search still went on to its cap of 131,072 cells.

## What changes

**`scx-mass`: a sign that cannot be decided any more ends the search.** Once everything but the corners' bounds is proved to lie within those bounds, every later enclosure holds zero too. `volume_sign`, `solid_sign`, `net_volume_sign` and `net_volume_certified` then stop and answer `SignUndecided`, the answer they gave at the cap. This is a proof and not a limit on the work, so it cannot stop a search that would have decided. `solid_sign` also makes sure first that its other answer, `NoVolume`, is out of reach.

**`scx-step`: a shell whose faces lie on one another ends at the resolution.** A changed control point can make both faces of a shell the same patch. They enclose nothing, and the enclosure closes in on zero up to the cap. The import now asks `solid_sign`, as the sewing in `scx-stitch` does: the search ends once the volume is within ± resolution × area / 6. The body is still refused with `SignUndecided`, as the area in that test is an estimate and proves nothing.

| One number changed in | Work before | Work after | Time before | Time after | Answer, before and after |
|---|---|---|---|---|---|
| `spindle_pin_end_in_halves.step`, `#15`: as above | 21,692,779 | 185,013 | 34.9 s | 0.09 s | `SignUndecided` |
| `b19_torus_patch_and_rest.step`, `#37`: second coordinate `0.1` | 7,352,046 | 66,864 | 8.5 s | 0.2 s | `SignUndecided` |

Times are from the optimized dev build on a 4-core cloud machine. The unchanged files take 119,547 and 5,204 units, before and after.

**Compared more widely.** In seven small STEP files of the test data, one coordinate at a time was changed: 3,978 files, imported with the code before and after, with a stop at 3 s.

- 3,844 of them finished within 3 s before. All of these give the same number of bodies or the same refusal, with the same number of work units.
- 134 took longer before. 127 of them now end with `SignUndecided`, each within 500,000 units. 6 are bodies that need 2 to 6 s; they are built as before, with the same work. 1 is still slow (see Limits).
- 2 of the 127 were built as solids before, after 3.5 million units (see the first limit).

**Callers.** None had to change: `SignUndecided` is an answer all of them already handle. The STEP import lists the body under `unbuilt` with the reason, and the other bodies of the file are built. Under `Proofs::Sample` it keeps the sides the file gives, as before.

## Limits

- **Bodies thinner than the resolution.** A shell whose volume is below resolution × area / 6 (1e-5 mm by default, so less than about 3e-6 mm thick on average) is now undecided even where the long search found a sign in the end. This is the case in 2 of the 3,978 changed files, both from the torus file. They were built as solids of almost no volume and are refused now. A solid at least as thick as the resolution is not affected.
- **One slow kind is left.** When a face's boundary in parameter space runs along a break line of its surface, splitting the cells does not narrow the enclosure. One changed torus file (`#67=CARTESIAN_POINT('',(0.0,0.0,-0.02))`) shows it: 2,397,225 units, about 7 s, `SignUndecided` at the cell cap, as before. A fix would change how cells are split, for sound bodies too.
- With a small budget a call can now answer `SignUndecided` where it ran out (`Exhausted`) before.
- The bound for a corner is generous. A tighter one could decide more bodies with a large gap (row PF4363). That would change which bodies import, so it is not part of this.

## Checks

At `2aadf29e`. The final commit `8209e26a` only wraps a comment in `seam_vertex_off.rs`; there `cargo fmt --all --check`, `cargo xtask lint-static` and the 11 tests of that file passed again.

- `cargo nextest run -p scx-step -p scx-mass`: 1145 passed, 9 skipped (marked as ignored)
- `cargo nextest run -p scx-stitch -p scx-check`, the crates that used `solid_sign` before: 838 passed, 3 skipped
- `cargo fmt --all --check`
- `cargo clippy -p scx-mass -p scx-step --all-targets -- -D warnings`
- `cargo xtask layers`
- `cargo xtask lint`, with Clippy over the workspace. No pin checkout was there, so it did not compare the derivation records.
- The comparison of the 3,978 changed files, `f61b022f77` against `2aadf29e`, with a small program that is not part of this change. Files that hit the 3 s stop only because the machine was busy were run again without it.

The tests of the other crates did not run here.

New tests, all on counted work units and not on time:

- `a_gap_that_may_hold_the_volume_is_undecided_without_the_cell_cap` (`scx-mass`): a box with one vertex moved 3.6 mm is decided as before; moved 3.7 mm it is undecided in fewer than 20,000 units. With the new stop switched off the test fails with 7,262,570 units.
- `a_vertex_far_off_its_edges_leaves_the_sign_undecided_in_little_work` (`scx-step`): the reported file, at most 3 times the work of the sound one.
- `a_shell_folded_onto_itself_leaves_the_sign_undecided_in_little_work` (`scx-step`): the torus file, at most 40 times the work of the sound one.

`a_tube_whose_seam_gap_holds_its_sign_undecided_keeps_its_sides_under_sample` also checks now that the same tube is refused under `Proofs::Prove`. No expected value changed.

final: 8209e26aeee0784fe0d6fbbf3912693f4d2b0a39

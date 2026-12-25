scx-step: Keep the right side of a ball or a ring where PF8246 does not tell (#417)

Part of https://github.com/tangency-labs/scx/issues/417 (steps 1 and 2).
Steps 3 and 4 follow in a branch stacked on this one, step 5 waits for SolidCraft's writer.

This was written before PF8246 landed. `main` is merged in, its seam pass is the base, and what it
already solves is gone from here. What is left are the cases that still come in wrong on
f61b022f7.

## What is still wrong on main

| File or body | f61b022f7 | now |
|---|---|---|
| `ball_through_hole_and_flat_axes_turned.step` | 24086.091, no finding | 41363.755933 |
| `ball_through_hole_seams_in_two_and_three_edges.step` | 5326.652, no finding | 2854.578745 |
| `ball_two_flats_seam_runs_on_to_a_pole.step` | 0.600407, no finding | 3.588384 |
| `ball_through_hole_beside_flat_axes_turned.step` | `LoopOrientation` | 2.936399 |
| Ball of radius 5 cut at z = 3, axis x or y, plane 1e-5 to 3e-3 mm off its rim | the cap, 54.454, no finding | 448π/3 = 469.1445 |
| The same cut by a spline surface | the cap, 34.348 or 74.560, no finding | 489.251, 449.038 |
| Ring (20, 5) cut at x = 23, plane 5e-6 mm or more off its edge | the cap, 131.036, no finding | 9738.568 |
| Ring with two flats joined by an edge | 262.073, no finding | 9607.532 |
| Two balls of radius 5 joined, 6 apart, axes x or y | the lens in both, 108.909, no finding | 938.289 |
| Ball of radius 5 cut by six planes like a die | `LoopOrientation` | 491.027 |
| Ball of radius 5 on a bulging post, its wall a spline or a turned profile, axis across the post | the cap inside the post, 230.174, no finding | 753.773 |

What `main` reads right today stays, but for a file that is also the right one of another body
(last point but one under Limits).

## What changed

- **Joined rims** (`seam::joined`, new). Where a face runs out and back along edges between its
  rims, and those edges are no seam of the sphere or the ring, they lie in the face and say which
  side of every rim it is. The loop is taken apart before the faces beside each other are read,
  the edges are left out as an inner slit's are (`Note::SlitDropped`), and the face is settled.
- **A hair off** (`seam::near`, new). A flat, or an open spline surface, whose edge lies off it
  within its proved gap is now judged by its loops too. The seam pass writes them as the body's
  are written later, on a draft of these loops alone.
- **A bulging wall.** A spline or a turned profile that closes round one way and has no pole
  settles the ball beside it as a cylinder's wall does: two rims that wind have one region between
  them, and each must have it on its left. Which rim lies above the other is taken only where the
  two curves are proved to be apart.
- **What only confirms.** A flat a hair off, a spline and a bulging wall say whether the rim of the
  ball beside them is right, and never turn it. A face turned over as a whole, sense and loops, is
  right in itself and still runs the rim the wrong way, so where the two disagree they do not tell
  which is wrong. Planes the edge lies in, cylinders and cones turn a rim as on `main`.
- **Each rim is turned once**, whatever asks for it again.
- **Two rims across from each other**: which side one is on is also read about the axis towards the
  middle of the other, as on a ball cut like a die.
- **Another ball or ring beside the rim** settles it where both runs of kin agree and the two
  cross. Where they are tangent, within what each may be off by the allowance over its own radius,
  they still say nothing. Nor where the two are inside out there, as the lens in two balls with the
  wrong sense on one of them is: it stays the lens.

A sphere whose flat contradicts itself is read as PF8246 rules it.

The first volume differs from the 41363.564 in the issue. That figure takes off the hole and the
cap whole, but the flat clips the end of the hole, and the 0.192204 mm³ in both is taken off
twice. The test computes the overlap on its own.

## Limits

- One rim with nothing beside it that settles it stays as read: a body whose faces share no edges,
  read with `closing_gaps`, or a face beside with several loops that contradict its own sense. The
  stacked branch makes that a finding where the shell was turned too.
- A wall with a pole of its own, a spline dome for one, does not settle the ball beside it.
- With both rims of the bulging wall wound one way the file may still be refused; it never comes in
  with the wrong side of the ball. #479 turns the rim first: with both merged the file reads as the
  ball and the post, 753.773.
- How two faces lie to each other along a rim turns neither. A cone's round tip whose ball has the
  wrong `same_sense` is read by that sense, as on `main`: the same file with a deeper foot is a
  cone with a hollow ball that opens where the two touch, and right. Nor does the curvature tell:
  it only parts a knife edge from a slot, and both are bodies.
- A file with one wrong `same_sense` can be, entity for entity, the right file of another body, and
  is then read as that one. With the ball's sense wrong, a dome on a block whose flat lies a hair
  off the rim is a block with a hollow ball, a ball scooped out of another is the two joined, and a
  round hollow within a rounded rim is a ball standing in that rim. `main` has no answer beside such
  a flat, ball or ring. It reads twelve such files of the comparison below as they were meant, and
  others of the same kind that are written right, wrong: the hollow ball as the dome, the two joined
  as the lens.
- A ball's face with one of its two bounds run the wrong way contradicts itself.
  `ball_through_hole_beside_flat_axes_turned.step` with the longer bound turned is refused, as on
  `main`.

## Tests

`tests/closed_surfaces.rs`, 35 new tests. 21 of them fail on f61b022f7. The other 14 pass there and
hold what is right today: bodies PF8246 reads right too, hollows and domes tangent to the wall
beside them, a slit in a tip with the wrong sense, faces turned over as a whole, the lens in two
balls with one wrong sense. One unit test holds that a rim is turned once.

Besides, 5470 generated files were read with `main` and with this branch: bodies of revolution and
the balls and rings above, their axes in several directions, as they should be and with one mistake
each (a sense, the loops, or both). Of the 425 written right whose volume is known `main` reads 372
right and this branch all. Of those with a mistake 124 are read as meant by this branch alone and 12
by `main` alone, the ones named under Limits. The files and the program are not part of this PR.

16 test files are copied from SolidCraft, named in `NOTICE`.

## Review findings

- 5052576861: right, fixed in `56db3c5d4`. The rule that turned a face by how it folds against the
  one beside it is gone, and each rim is turned once at most. Tests:
  `a_slit_in_a_tip_with_the_wrong_sense_comes_to_an_end`, which overflowed the stack before, and
  `a_rim_is_turned_once`.
- 5052576866: right, fixed in `56db3c5d4` with the same rule. The curvature on both sides is no
  proof either, see Limits. Test: `a_ball_tangent_to_the_wall_it_looks_away_from_keeps_its_side`.
- 5052691144: the order is explicit since `56db3c5d4`. The faces that may turn a rim are asked
  first, as on `main`. A flat a hair off or a spline only confirms, so its answer cannot reverse an
  exact flat's.
- 5052691138: right, fixed in `56db3c5d4`: the sum of what each face may be off by its own radius.
  Test: `a_dome_nearly_tangent_to_a_small_round_is_the_dome`.
- 5052691157: right, fixed in `56db3c5d4` and `8b6999991`. The test takes the bounds of the ball's
  face, both where it has two.

## Checks

final: `8b6999991cdb00b0101ff841097c91f01b370ea7`

On 8b6999991, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` left out:

- `cargo test -p scx-step --lib --test … -j 4 --no-fail-fast` with every other test file, and
  `--doc`: 932 passed, 0 failed, 7 ignored.
- `cargo xtask lint`: passed.

The two coil tests last ran on 131d23381, with all of `scx-step`: 931 passed, 0 failed, 9 ignored.

Overlaps in three places of text with #479, which turns the rims of bands before the faces beside
are read. Both steps are needed, that one first:
`self.turn_band_rims(&mut work)?; self.read_neighbours(&mut work)?;`
Merged that way with #479 at 920a5645f, not pushed, `--lib`, `closed_surfaces` and `rims_and_slits`
pass: 224 passed, 0 failed.

Base: `main` at f61b022f7.

scx-blend: the round between two boss walls that share no edge

Part of #610.

## Problem

Two faces of one body can stand near each other without sharing an edge, such as the walls of two bosses on a plate. `blend` starts at an edge, so there is no way to ask for one round that fills the gap between them.

## Change

`blend_between(body, asks, cx)` stands beside `blend`. A `BetweenAsk` names:

- **side A and side B**, one or more faces each;
- **size and section**, the types `blend` takes;
- **a point near the wanted round**, optional. Without one, every round that closes the gap is built. With one, the ask is for the round on the point's side, so front and back can differ in size.

`BlendAsk` and `blend` are unchanged.

This PR covers straight bosses with parallel axes, of equal or different radius and height, with or without a plate. A ball that touches two parallel cylinders runs along a line, so each round is an exact cylinder with the ball's own radius. Nothing is sampled or fitted. The filling is one extrusion, united with the body.

- At the bottom it ends on the plate. At the top it ends in the plane of the lower top face and becomes one face with it.
- Without a plate it runs over the height both walls have and ends flat in the plane of the first rim at each end.
- `BlendedBetween` gives the body and its changes like `Blended`. `MadeBetween` names each new face, the two faces it lies between, the ask it was made for and its definition, so names and later rounds go on.

| Before: 90,411.500823 mm³ | After, ball 10 mm on both sides: 94,160.464547 mm³ |
|---|---|
| ![Two bosses on a plate](images/blend-between-faces-before.png) | ![The two bosses joined by two rounds](images/blend-between-faces-after.png) |

Both pictures are drawn from the bodies' own meshes, with the same view: plate 100 × 60 × 8 mm, bosses R 15, height 30 mm, axes 40 mm apart. The new faces are coloured. The filling adds 3748.963723 mm³.

## Expected and measured

Added volume, as the difference of the two bodies' volumes:

| Bosses | Ball | Height | Expected, mm³ | Measured, mm³ |
|---|---|---|---:|---:|
| R 15 and 15, 40 mm apart, on a plate | 10 mm on both sides | 0 to 30 | 3748.963723 | 3748.963723 |
| R 15 and 15, 40 mm apart, on a plate | 10 mm in front, 8 mm behind | 0 to 30 | 3178.667999 | 3178.667999 |
| R 15 and 10, 35 mm apart, on a plate | 10 mm on both sides | 0 to 30 | 3043.741623 | 3043.741623 |
| R 15 and 15, 40 mm apart, no plate | 10 mm on both sides | 0 to 30 | 3748.963723 | 3748.963723 |
| R 15 and 15, 40 mm apart, no plate, one wall 0 to 30, the other 10 to 40 | 10 mm on both sides | 10 to 30 | 2499.309149 | 2499.309149 |

The tests do not only hold the written numbers. They work each one out from the area of the section (the triangle of the three centres less the three sectors, on each side) times the height, and compare to 1e-10 of the value.

With a ball of 5.8 mm the first case is refused: "the ball rolls through the gap and leaves no material in it: the radius must be above 5.8333… mm".

## Refusals

Each is a named error with the face or edge it is about, and the body stays as it was:

- the ball does not reach across the gap, or rolls straight through it (both name the radius it must be above), or is too large for the body's resolution;
- the same face on both sides, sides that share an edge, no ball that touches both, no common height;
- another face of the body in the way;
- a filling that would stand past the end of the face under it, such as over the plate's edge, a hole or a step;
- only one of the two rounds asked for, or one round at two sizes;
- NaN, zero, negative and huge sizes, a point that is not finite, a face that is not in the body.

## Decisions

- **One round alone is refused.** Two rounds close the filling; with one it would have no end on the other side.
- **A point picks a side** of the plane through both axes. A point on that plane is refused, not guessed.
- **What is in the way is read from the union.** The filling may touch the two sides and the flat faces at its ends. If the union swallowed or cut any other face, or left it flush with the filling, that face is named. As in `blend`, only the space the round fills is asked to be free, not the space the ball rolls in.
- **Every face the wall goes on to in the gap has to be named.** A wall split in two halves needs both; a half that is missing is refused with its face.
- **Asks that name the same two sides are one gap**, in either order. Several gaps are filled one after another in one call.

## Limits

Refused by name, not built:

- tapered bosses, leaning axes, flat and spline walls, bores;
- walls in two separate solids;
- a wall that ends across the gap on a slanting or curved face, a chamfer or a round;
- another section than a circle, and a size that changes along the round.

`docs/api` is not regenerated: it is behind on `main` already, and doing so rewrites many files this change has nothing to do with.

## Checks

On 575ae0f6d6394a0c936f474d3db373ae977e8e74:

- `cargo xtask lint`: passed.
- The 20 tests of `tests/between_faces.rs`: passed. Every body they build is checked with `scx-check` at full scope, and both rounds are proved tangent to their walls along the whole edge. They cover the table above, face counts, unequal heights, swapped sides, a body turned and moved far from the origin, walls of several faces, several gaps in one call, a post on a grid over the gap and around it, a stop, a spent budget, equal bytes on a second run, and each refusal.
- A later ordinary round of 2 mm along the rim of the joined top, and one along the foot on the plate, both through the new edges: built, with the closed-form volume.
- A random sweep that is not part of the change: 2098 pairs of bosses with radii from 0.001 to 10,000 mm and balls up to 1e8 mm, turned and moved by up to about 30 m on each axis. 1241 were built, all with a clean check and, for balls up to 100 m, the closed-form volume to the resolution; the others were refused by name for the size or the width of the gap.

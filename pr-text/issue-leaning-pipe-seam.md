scx-blend: A blend wider than a slanted pipe's wall is refused or built by where the rim's seam lies

On main e12f3222c0, and the same on 40e3be1075 (release 0.10.0).

A pipe that leans by 20° is cut off flat at z = 0. Its bore has radius 12, its wall is 5 thick. The bore's rim on that end is rounded by
4. Whether the round is built depends on the seam of the pipe's two cylinders, turned about the pipe's axis from the side it
leans to:

| Seam | Round 4 |
| --- | --- |
| 0 | built, as `a_blend_of_a_leaning_pipe_s_rim_wider_than_its_wall` asks |
| 1.9 rad | `Unrolled { overflow: Leaves { chain: 0, run: 0, leave: Leave { rail: 1, .. } } }` |

The solid is the same in both cases.

**Cause.** The route for a blend wider than the wall at an open end (PF12949, `past_mouth::read`) collects its faces from
`Overflow::Off` alone: a rail that is off the end from its trace's start. The end is 5 wide or more by where it is cut, so the rail
is on it for a part of the way round. A trace that starts there leaves the end on the way and is told `Overflow::Leaves`, which the
route does not take. No other route takes it either.

The new start of #3641 does not change this: it is for circles between a flat and a cylinder, and this rim is an ellipse.

**Expected.** The same body at every seam.

**A way to do it.** Take `Overflow::Leaves` of a closed convex chain over a sharp edge as well, on the face the rail leaves, but only
where no other route has built the blend. Asked before the trim of the traced sheet (PF5366), it changes bodies that are built
already, by 3e-6 of what the blend takes off. Tried so on 40e3be1075, on 1487 calls of rims past a plate's side, its corner, two sides
and a disc's rim: 1405 built before, 1463 after, none lost, no volume changed.

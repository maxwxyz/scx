Say how a gap changes under a small motion, and name every place that is nearest

## Goal

A tolerance study needs two things from a gap between two parts: its size, and how much it changes when one part shifts or turns a little. The second number is the effect of a tolerance. With it a study ranks the tolerances and finds the worst position. Today `contact` gives the size and one pair of nearest points. A caller can work out the change from that pair, but cannot know whether the pair is the only one. Where a second place is just as near, the result is wrong without any sign of it.

## Today

At scx `f61b022f77`:

- `contact` (`crates/scx-bodyq/src/contact.rs:284`) and `faces_contact` (`:328`) return a proved bracket of the gap and one `Witness` (`:151`): a point and its face, edge or vertex on each body. The search orders its pairs so that the same input gives the same witness, but it does not say how many places are as near.
- `faces_contact` compares chosen faces, so a study can ask about the faces it means.
- No query returns a rate of a distance. A text search of `scx-bodyq`, `scx-surface` and `scx-boolean` finds rates of curves and of curvature (`section_rates.rs`), and none of a gap between bodies.

For one nearest pair with points a and b, the change follows from the pair. With n = (b − a) / |b − a| and the second body moved by a shift t and a small turn ω about a point o, the rate is n · (t + ω × (b − o)). Checked with a release build of that commit:

| Case | From the pair | From two more `contact` calls |
|---|---|---|
| ⌀9.8 pin tilted 0.5° in a ⌀10 hole through 10 mm, tilted further | −5.043442 mm per radian | −5.043442 mm per radian |

Where several places are nearest, one pair gives a wrong answer:

| Case | Nearest places | True change | What one pair says |
|---|---|---|---|
| The same pin, centred and straight, shifted by 0.001 in any direction | the whole wall | −1 per mm in every direction | between −1 and +1, by the direction |
| Two parallel faces of 10 × 10 mm, 3 mm apart, one turned about its middle | the whole face | −5 mm per radian for either sense | 0, because the witness is the middle |
| A ball ⌀2 midway between two walls 4 mm apart that belong to one body | one point on each wall | −1 per mm for either sense | −1 for one sense and +1 for the other |

The first two rows were run: `contact` names the point (5, 0, 0) of the wall for the pin and the middle of the two faces for the squares, and each change was taken from a second call. The third follows from the geometry.

In all three the gap has no derivative. It has a different rate for each sense of the motion, and both are well defined.

## Proposed

One new query in `scx-bodyq`, beside `contact`, and one method on its answer.

1. **`nearest_places(a, faces_a, b, faces_b, within, budget, stop)`** returns the gap's bracket and every place where the two boundaries come within `within` of the least distance. A place is one of three:
   - a pair of points
   - a run along two curves, such as a pin beside a wall
   - an area, where two faces keep one distance: parallel planes, or a pin centred in its bore

   Each place names its entities. The list is proved complete: outside the listed places the boundaries are farther apart than the gap plus `within`. When the budget ends first, the answer says so and gives what it has, as `contact` does with `Short`.
2. **`rate(motion)`** on that answer gives the rate of the gap for a motion given as a shift and a turn about a point. It is the least of n · (t + ω × (b − o)) over the listed places. For straight runs, planes and cylinders the least value has a closed form, and for the rest it comes back as a bracket. Two numbers come back: the rate for the motion and the rate for the opposite motion. They are equal and opposite exactly when the gap has a derivative along that motion.

The rule behind the second step is known from J. M. Danskin, [The Theory of Max-Min, with Applications](https://doi.org/10.1137/0114053): the one-sided derivative of a least value is the least derivative over the places that reach it.

At a gap of 0 there is no direction between the points. If the surfaces have a common normal there, it takes the place of n. If they do not, as for an edge on an edge, the rate is refused with a typed cause.

`within` matters in use. A place that is 0.01 mm farther away takes over as soon as the part moves by that much, and a study wants to see it before that.

## Not part of this

- Ranking tolerances, choosing which face a study means, and the range over all positions a part may take. These belong to the application.
- Second derivatives.

## Acceptance

Lengths in mm, rates in mm per mm or mm per radian.

| Case | Places | Rate |
|---|---|---|
| ⌀9.8 pin tilted 0.5° about the middle of the hole, more tilt | 2 pairs, one at each rim | −5.043442, and +5.043442 for less tilt |
| The same pin straight and centred, any shift across the axis | 1 area, the whole wall | −1 and −1 |
| Pin shifted by 0.05 toward +x, moved along +x | 1 run along the wall | −1 and +1 |
| The same, moved along +y | the same run | 0 and 0 |
| Facing squares of 10 × 10, 3 apart, one turned about an axis through its middle and parallel to an edge | 1 area | −5 and −5 |
| Ball ⌀2 midway between walls 4 apart, across the walls | 2 pairs | −1 and −1 |
| The ball 0.01 off the middle, `within` 0.001 | 1 pair | −1 and +1 |
| The ball 0.01 off the middle, `within` 0.05 | 2 pairs, 0.99 and 1.01 apart | as above |

- [ ] Every rate agrees with differences of two proved gaps on seeded random poses of a pin, a ball and a block, wherever only one place is listed.
- [ ] Each case above in three turned and moved frames.
- [ ] A budget that is too small never gives a list called complete.
- [ ] Swapping the two bodies gives the same places with the sides swapped.

## Order

It uses the search of `contact`. It needs no other issue of the tracker. The tilted pin is slow today, so the issue about the pin in its bore helps its tests.

## Open question

Should `rate` use only the places at the least distance, or every listed place with its own distance? The recommendation is the first, so that the number is a rate of the gap itself. The list gives the caller the rest.

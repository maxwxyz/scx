scx-bodyq: every nearest place of two bodies, and how fast the gap changes (#523)

Closes #523. Part of #526.

## Problem

`contact` brackets the gap between two bodies and names one pair of points that reaches it. It does not say whether that pair is the only one, and how the gap changes under a small motion depends on that:

- A pin centred in its bore comes nearer to the wall whichever way it is shifted. One pair of points says anything between −1 and +1, by the direction.
- Of two parallel faces, one turned about its middle, `contact` names the middle. The change taken from there is 0, the true one −5 mm per radian for either sense.

A tolerance study that takes the change from the one pair gets a wrong number without a sign of it.

## Change

`scx_bodyq::nearest_places` is new, beside `contact`. Nothing calls it yet, and no existing result changes.

- `nearest_places(a, faces_a, b, faces_b, within, budget, stop)` gives the gap's bracket and every place where the two boundaries are nearest, to within `within` of the gap. A `Place` is a pair of points, a `Run` along two curves, or an area where two faces keep one distance. It names its faces, edges and vertices on both bodies.
- The list is proved complete: any two points of the boundaries no farther apart than the gap and `within` can be brought nearer along them until they end in a listed place.
- A search that ends first is a `ContactError::Short` with a `SomePlaces`: the bracket and the places found so far. It is a type of its own and has no rate, so it cannot be taken for a list.
- `NearestPlaces::rate(&SmallMotion)` gives how fast the gap changes for a shift and a turn about a point, one bracket for the motion and one for the opposite motion. It is the least of n · (t + ω × (b − o)) over the nearest places (Danskin's rule for the one-sided derivative of a least value).
- `BodyqRefusal` has two new names. `Crossing`: the boundaries cross, so the gap is 0 all along the crossing and no place is nearest. `NoCommonNormal`: the bodies touch at two edges or at a vertex, where the rate has no direction to follow.

The search asks `contact`'s own search for the gap first and then reads the pairs of faces, edges and vertices near enough, one by one: in closed form where two parts share an axis or a direction or are planes, cylinders, spheres and lines, else with intervals over at most two parameters. The notes of the module and its files hold the argument. `contact.rs` itself only declares the module.

### Choices the issue leaves open

- `rate` uses only the places at the least distance, as the issue recommends, so the number is the rate of the gap itself. Two places whose brackets overlap count as equally near.
- At a gap of 0 the common normal of the two boundaries, out of the first body, takes the place of the direction. A rate below 0 then presses the bodies into each other.
- The boundaries count and not the solids: beyond a wall thinner than `within`, its far side is a place too.
- Boundaries that cross by no more than coincidence count as touching.

## Result

Lengths in mm, rates in mm per mm or mm per radian, for the motion and against it. Every row holds in the world frame and in three turned and moved ones, and with the bodies swapped. Work in units, the most of the four frames, of which the bracket of `contact` is the larger part.

| Case | Expected places | Expected rate | Measured | Work |
|---|---|---|---|---|
| ⌀9.8 pin tilted 0.5° about the middle of the hole, more tilt | 2 pairs, one at each rim | −5.043442, and +5.043442 for less tilt | 2 pairs, 0.0561769 apart; −5.0434423 and +5.0434423 | 14,338 |
| Same pin straight and centred, any shift across the axis | 1 area, the whole wall | −1 and −1 | 1 area, 0.1 apart; −1 and −1 | 795 |
| Pin shifted 0.05 toward +x, moved along +x | 1 run along the wall | −1 and +1 | 1 run, 0.05 apart; −1 and +1 | 1,950 |
| The same, moved along +y | same run | 0 and 0 | same run; 0 and 0 | the same list |
| Facing squares 10 × 10, 3 apart, one turned about an axis through its middle parallel to an edge | 1 area | −5 and −5 | 1 area, 3 apart; −5 and −5 | 6,505 |
| Ball ⌀2 midway between walls 4 apart (one body), across the walls | 2 pairs | −1 and −1 | 2 pairs, 1 apart; −1 and −1 | 94 |
| Ball 0.01 off the middle, `within` 0.001 | 1 pair | −1 and +1 | 1 pair, 0.99 apart; −1 and +1 | 92 |
| Ball 0.01 off the middle, `within` 0.05 | 2 pairs, 0.99 and 1.01 apart | −1 and +1 | 2 pairs, 0.99 and 1.01 apart; −1 and +1 | 94 |

The brackets of the rates are narrower than 1e-9 in all rows.

| Promise | Measured |
|---|---|
| Rates agree with the differences of two proved gaps | on seeded random poses of 11 kinds of body, at any lean, at quarter turns on a grid, and about one axis. 700 poses in all, 142 of them in the test suite |
| No place is missing | walks from random points of the one boundary to the nearest point of the other and back end in a listed place every time: 1694 random pairs of the same kinds, and 242 with one body in a room of the other. The suite runs every fifth |
| A budget too small never gives a list | 40 budgets each for several pairs: always `Short`, with a bracket that holds the gap and places that are on the whole list |
| The bodies swapped | the same places with the sides swapped, the same rates |
| Bad requests | refused by name: a `within` that is not finite or below 0, an empty list, a face the body does not have, a motion that is not finite |

## Limits

These end in `Short`, never in a list:

- Two spline faces that follow each other at nearly one distance along a line, and spline faces with a sharp bend inside.
- Coincident spline or ellipse outlines in parallel planes.
- Of the NURBS images of four pairs of bodies, once of one body and once of both, seven give the list of the exact bodies. The leaning pin in its bore with both as NURBS does not within 200,000 units.

And:

- Where the distance grows with the fourth power about its least value it is level to rounding over a length below a micron. Any point of that is the place, and the bracket of a rate there is up to 5e-4 wide.
- The gap of the leaning pin takes `contact` most of the work of that row. #521 makes that bracket about five times cheaper and touches neither the new files nor the result.

## Checks

At f85338a5c8, on x86-64 Linux:

- `cargo test -p scx-bodyq`: 158 library tests and 882 in `tests/all.rs` passed, 0 failed, 3 ignored as on main.
- The same with every random case instead of every fifth, at 3d44adb7be, which differs in the test file alone: 882 passed, 0 failed.
- `cargo clippy -p scx-bodyq --all-targets -- -D warnings`, `cargo xtask lint`, `cargo xtask test-list` and `cargo xtask located`: passed.
- The 25 crates that use scx-bodyq build with their 274 test programs. 76 of the programs have run so far: 4381 tests passed, 0 failed. The others are running.

No row in `docs/04-decisions.md`: the ruling is the maintainers'. The pages under `docs/api` are not regenerated, as they are behind the code for other changes too.

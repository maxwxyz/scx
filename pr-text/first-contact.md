scx-bodyq: the first contact of two bodies along a motion, proved for the whole way (#524)

Closes #524. Part of #526.

## Problem

To learn where a moving body first touches another, a caller today asks `contact` at a number of positions. That misses what lies between them: a cube of 2 mm shifted by 20 mm in steps of 5 mm has a gap above 0 at every step and passes through a wall 0.4 mm thick. Smaller steps make the error rarer and never prove that the way is free.

## Change

`scx_bodyq::first_contact` is new, beside `contact`. Nothing calls it yet, and no existing result changes.

- `Travel` is the motion of the second body: a shift, a turn about a line, or both at once along one axis. Places on it are numbers from 0 to 1.
- `first_contact(a, b, way, clearance, leave_out, aim, budget, stop)` gives one of four answers:
  - `Clear`: the gap stays above the clearance on the whole way, with a bracket of the least gap and the place and points of the nearest pair found.
  - `At`: the first place at which the bodies are within the clearance, between two places no farther apart than `aim`, with the points and their faces, edges or vertices. The way before the first of the two is proved clear.
  - `Already`: the bodies are within the clearance at the start, or one lies in the other.
  - `Short`: the search ended first. It says how far the way is proved clear, the nearest pair found and why it ended.
- `leave_out` lists pairs of faces that may slide on each other. With pairs left out the answer is about the boundaries only.

Nothing is sampled. A span of the way is proved clear as a whole, over both boundaries, or it is cut. The spans are taken from the start on, so what lies before the span at hand is always proved. For a clearance of 0 the meeting itself is proved, by an interval Newton step on its equations, as two bodies about to touch have a gap above 0 at every place that can be computed. The notes of the module and its files hold the argument.

### Choices the issue leaves open

- **Not in steps of the gap.** The gap divided by the greatest speed is a safe step, and the simple way the issue names. A ball 0.001 above a wall that is shifted by 100 along it would need 100,000 of them, each a call of `contact`. A bound along one direction over a whole span loses nothing to a motion across it and proves that way in one piece.
- **No `Placed` operand.** C14 names one for bodies read at a place without being copied. This search needs only boxes and directions carried over by the motion, so it keeps both inside its own files and leaves the operand to the first query that has to hand a placed body on.
- **A way that grazes** ends in `Short`, never in `Clear`.
- It needs nothing from #523 and stands on main by itself.

## Result

Lengths in mm. Every row holds in the world frame and in three turned and moved ones. Work in units, the most of the four frames.

| Case | Expected | Measured | Work |
|---|---|---|---|
| Block 3 from a stop, shifted by 5 toward it, clearance 1 | `At` 2 | 1.9999999 to 2.0000002 | 1,740 |
| The same, clearance 0 | `At` 3 | 3.0000000, bracket 3e-8 wide | 1,612 |
| Stop 0.2 closer, clearance 1 | `At` 1.8 | 1.7999995 to 1.8000001 | 1,653 |
| The same, clearance 0 | `At` 2.8 | 2.7999999 to 2.8000000 | 1,521 |
| Cube of 2 and a wall 0.4 thick, 10.3 ahead, shifted by 20 | `At` 10.3, not `Clear` | 10.2999999 to 10.3000000 | 1,386 |
| Pin of radius 1 on an arm of 100, turned from 0° to 60° toward a flat wall 50 from the arm's axis, clearance 0 | `At` 29.340582° | 29.3405815° to 29.3405816° | 770 |
| The same, clearance 0.5 | `At` 29.012472° | 29.0124723° to 29.0124728° | 584 |
| Ball of radius 1 shifted by 100 along a wall, centre 1.001 from it, clearance 0 | `Clear`, least gap 0.001 | `Clear`, 0.00099999999 to 0.00100000001 | 2,641 |
| The same, clearance 0.01 | `Already` | `Already` | 361 |
| Ball of radius 1 shifted by 100 along a wall, centre 1.5 from it, clearance 0.5 | `Short` | `Short`, names the place | 353 |
| ⌀9.8 pin centred in a ⌀10 hole, shifted across by 0.2, clearance 0 | `At` 0.1 | 0.0999998 to 0.1000000 | 1,544 |
| The case #526 shares: the same pin tilted about the middle of the 10 mm hole | `At` 1.134753° | 1.1347504° to 1.1347542° | 11,934 |
| The same from a lean of 0.5° on | `At` 1.134753° | 1.1347523° to 1.1347551° | 45,098 |

| Promise | Measured |
|---|---|
| No position on the way is nearer than the answer says | 972 random pairs of nine kinds of body (blocks, cylinders, cones, balls, tori, bowls and others) on random shifts, turns and screws, 12 positions each read with `contact`: 697 `At`, 258 `Clear`, 16 `Already`, 1 `Short`, none contradicted. The suite runs 21 more with 16 positions each |
| A budget too small never calls a way clear | 16 budgets each for four pairs: always `Short`, proved no farther than the whole answer, and no less with more budget |
| The way back | a body moved to just before the contact goes back `Clear` to its start, and forth again meets at the same place |
| Ways of more than a turn | the arm turned by 400°, 700°, −700° and 1,000° meets the wall at the angle it does in its first turn. A ball on a screw of 2.5 turns passes under a post and meets it a turn later, at 1.468 turns. An arm that passes a wall by 0.5 stays `Clear` over 360° and 1,000° |
| Pairs left out | a pin that fills its bore and slides in it: `Short` with the wall counted, as it touches all along the way, and `Clear` with the least gap 4 of its upper end over the plate with the wall left out |
| Bad requests | refused by name: numbers that are not finite, no direction, more than 1,024 turns or 1e9 mm, a body without faces, a face the body does not have, a clearance below 0, an aim that is not above 0 |

## Limits

- A way that only grazes ends in `Short` and names the place. Where a turn grazes a flat wall the search takes the whole budget before it says so, as the spans it can prove shrink with the distance to the place.
- One of the 972 random ways ends in `Short` after 200,000 units: the apex of a cone meets a torus first, and the way is proved up to 8e-5 of its length before a place where the two are proved to have met.
- The random ways take 6,500 units on average, tori against each other and the rims of bowls up to 130,000.
- The start is asked of `contact`, which takes most of the work of the pin that leans by 0.5°. With #521 merged in, that row takes 14,725 units instead of 45,098, and nothing here has to change for it.
- The bracket of the least gap of a `Clear` way is narrowed to the aim only as long as that takes no more than about four times the work of the proof. It holds the least gap either way, but can stay wide.
- Bodies that touch at the start without crossing, with a clearance of 0, end in `Short`.
- With pairs left out nothing is said about one body lying in the other.

Not part of this, as in the issue: joints, bending, friction, and where the bodies overlap past the first contact.

## Checks

At a2ef9824a5, on x86-64 Linux:

- `cargo test -p scx-bodyq`: 159 library tests and 869 in `tests/all.rs` passed, 0 failed, 3 ignored as on main.
- The 972 random ways of the table, in a run of their own: passed.
- `cargo clippy -p scx-bodyq --all-targets -- -D warnings`, `cargo xtask lint`, `cargo xtask test-list` and `cargo xtask located`: passed.
- Merged with #521 (161fce83e0) and with the change for #523 (e646c9d309) without a conflict: 159 library tests and 914 in `tests/all.rs` passed, 0 failed.
- The tests of the crates that use scx-bodyq have not run on this change. They build in the workspace clippy of `cargo xtask lint`, and none of them calls the new query.

No row in `docs/04-decisions.md`: the ruling is the maintainers'. The pages under `docs/api` are not regenerated, as they are behind the code for other changes too.

scx-blend: `blend_between` rounds between a tapered boss and a flat wall

Part of #610. Builds on #3235, two flat walls. New here are the last three commits: a small one that follows two remarks in the review of #3235, this change, and a correction of what it pays for. All of it stands on 0.6.0.

## Problem

Beside a flat wall `blend_between` took a straight boss only. A boss that tapers, or a wall that leans to the boss's axis, was refused (`BetweenError::Wall`), though two tapered bosses are built.

## Change

The tapered path reads a flat wall as a side now: the plane of a wall that leans by `t` per height, beside a cone, a cylinder or a cone that widens upwards.

- **Where the ball runs.** Its centre keeps the distance `r` from the plane and from the cone, so at each height it is a line and a circle that meet: `x = d + t h - r sqrt(1 + t²)` and `x² + y² = (R(h) + r sqrt(1 + k²))²`, `k` the boss's taper. The contacts, the height where the chain crosses the middle and the least height where the two rounds meet follow from that in closed form, as for two bosses.
- **What is made.** Two rounds where they stay apart, one round over the middle where the ball gets that far, and a ridge where the two cross below it: the same three shapes, and the same nets, as between two tapered bosses.
- **Walls that draw apart downwards** are read upside down.
- An upright wall beside a straight boss stays on its own path and is an exact cylinder, as before.
- A part of a wall that goes on over a level line onto a face that is not named is `RunsOn` with that face, beside bosses too. It was `EndNotSquare`.

The small commit is about two flat walls. Two places there took a budget that ran out for an answer about the walls:

- A ball that is too small is `TooSmall` with the least radius that fits. Where the budget ran out in the search for that radius, the whole call ended as spent. Now it says `TooSmall` and names no radius.
- Where the budget or a stop ended the reading of a filling between slanting ends, the end was `EndNotSquare`. Now the budget or the stop is passed on.

## Expected and measured

The volume between the walls, the plate and the ball was added up from the plane geometry alone (the least `y` any ball of the chain covers, at each height and place), not with scx. Volumes in mm³. The boss of the first rows is 25 at the foot and loses 0.5 of radius per height, the wall is upright, 45 from the axis.

| Shape | Radius | Expected | Main | Now | Round faces |
|---|---:|---:|---|---:|---|
| Over the middle, both 30 high | 14 | 2544.660915 | refused | 2544.660756 | 1 |
| Wall 15 high, ends below its contact | 14 | 2535.073336 | refused | 2535.073324 | 1 |
| Both end at 8, below their contacts | 14 | 2252.285135 | refused | 2252.285095 | 1 |
| 4 and 5 high, rounds apart | 14 | 1520.820338 | refused | 1520.820338 | 2 |
| The same, 14 in front and 17 behind | 14, 17 | 2144.971387 | refused | 2144.971388 | 2 |
| Wall at 40, both 30 high: a ridge | 14 | 7151.350360 | refused | 7151.350101 | 3 or more |
| The same, wall 25 high | 14 | 7142.667338 | refused | 7142.667160 | 3 or more |
| Wall at 38, leaning away by 0.3, 20 high | 12 | 1576.190462 | refused | 1576.190488 | 1 |
| Wall at 40, leaning over by 0.5 | 18 | 17856.888880 | refused | 17856.888880 | 2 |
| Straight boss of 15, wall at 27 leaning away by 0.2, 12 high | 14 | 5042.556562 | refused | 5042.556574 | 2 |
| The same, 40 high: a ridge | 8 | 1343.583641 | refused | 1343.583640 | 3 or more |
| Straight boss of 15, wall at 32 leaning away by 0.8, 40 high | 12 | 536.269428 | refused | 536.269376 | 1 |
| Boss of 15 widening upwards by 0.3, wall at 40, 20 high | 17 | 11032.977474 | refused | 11032.977548 | 2 |

The two agree to 1e-7 of the volume or better. That is as far as the adding up goes; the tests hold them to 2e-6.

- **Taper to nothing.** A boss of 15 beside a wall 27 from its axis, 10 high, r 14, with a taper of 0.1, 0.01, 1e-3, 1e-4, 1e-6 and 1e-8, of the boss, of the wall, of both, and of both in one direction: the difference to the straight pair, which is 4150.164537 in closed form, falls with the taper all the way, and from 1e-6 on it is less than 2e-6 of the volume.
- **At random.** 40 pairs with tapers from -0.4 to 0.6 and walls leaning by -0.4 to 0.7: 39 are built with the volume added up, within 1e-5. One is refused as `Grazes`: its top is 0.0006 below the place where the two rounds would meet.
- Every body passes the full check, and each round is tangent to both walls along every edge it has there.

## Decisions

- **One path for all of it.** The flat wall is a side of the tapered path, not a cone of a huge radius, so nothing is lost to rounding.
- **A ball whose filling doesn't reach a top doesn't care for it.** Where the round has left the boss below a slanting top, it is built. A slanting top that leaves the wall in a level line ends the filling flat at that line.
- **What is paid for.** Each rim is asked whether the wall goes on over it. The outline of the face across is paid for only where it is read: a cap or a floor beside a round wall is told by its kind. It was paid for at every rim at first, so a cylinder with its top rim in 64 edges cost 134 units instead of 67.
- **Right under the place where two rounds would meet** their edges on the top turn too sharply to be fitted. That gave the unspecific `Definition`, between two tapered bosses too, and is `Grazes` now, which tells the caller to change the radius a little. It holds up to 1/64 of the radius below that place, and only where no body came out.

## Limits

| Case | Refusal |
|---|---|
| A ball too small, or one that rolls through | `TooSmall`, `RollsThrough`, with a radius that builds |
| An end that slants where the filling would reach it | `EndNotSquare` |
| A radius that varies | `Wall` |
| A cone and a plane that lies square to its axis, or faces away | `Wall` or `NoBall` |
| A ridge that is nearly flat | `Ridge` |
| A top right under the place where the two rounds would meet | `Grazes` |
| Another section than the circle | `Section` |

## Changed tests

- `between_tapered::a_flat_wall_beside_a_tapered_boss_is_named` is gone: that pair builds now.
- `between_flat::other_flat_walls_are_refused` no longer holds the leaning wall. Its other cases are unchanged.

## Checks

On commit `7bddaf65954071263b70ce3fd1a80a11136eeb98`:

- `cargo xtask lint`
- the 121 tests of `scx-blend` in `between_flat_tapered` (15, new), `between_flat`, `between_flat_walls`, `between_faces`, `between_faces_beside` and `between_tapered`: all pass

The rest of the workspace is left to CI.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

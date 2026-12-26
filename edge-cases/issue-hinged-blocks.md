Joining or cutting two equal blocks fails when one is tilted by a tiny angle about their shared edge

## What happens

Stack one cube on another of the same size and tilt the upper one a little about one shared edge, so that it dips slightly into the lower one. That is what a slightly wrong assembly angle, an imported part or a rounded angle in a sketch gives. For angles from 0.00001 to 0.001 rad (0.0006° to 0.06°) both the join and the cut end with `Defect(Build)`, an internal error without a place or a reason. Smaller and larger angles work.

![Side view: the two end walls run almost on top of each other in a low strip](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/hinged-blocks.png)

## Smallest example (mm)

- Cube A: 20 x 20 x 20, x and y from −10 to 10, z from 0 to 20.
- Cube B: the same size, standing on A (z from 20 to 40), turned by φ = 0.0001 rad about the edge x = −10, z = 20, so that its bottom goes into A.
- `BooleanOp::Union` of A and B, or A minus B.

## Expected

B's bottom cuts a wedge out of A: 20 long, 20 sin φ high at its thick end. Its volume is 4000 φ to first order.

| φ (rad) | join | A minus B |
|---|---|---|
| 0.00001 | 15999.960000 | 7999.960000 |
| 0.0001 | 15999.600000 | 7999.600000 |
| 0.001 | 15995.999999667 | 7995.999999667 |

Each is one closed solid.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| φ (rad) | join (both orders) | cut (both orders) | common part (both orders) |
|---|---|---|---|
| 0.000001 | right | right | right |
| **0.00001** | `Defect(Build)` | `Defect(Build)` | right |
| **0.0001** | `Defect(Build)` | `Defect(Build)` | right |
| **0.001** | `Defect(Build)` | `Defect(Build)` | right |
| 0.01, 0.1, 0.5 | right | right | right |

The same tilt with an upper block that is narrower than the lower one, flush on one side only, or wider on all sides is right at every angle. So the fault needs the two end walls at x = 10 to be flush.

## Where

At the wall x = 10 the two end walls cross at a tiny angle. In the strip between z = 20 − 20 sin φ and z = 20 they are at most 10 φ² apart: 1e-9 mm at φ = 0.00001, 1e-7 mm at 0.0001 and 1e-5 mm at 0.001, never more than the resolution of 1e-5 mm. Within the resolution the two walls are one there, so the result needs that strip from one of them.

I printed the draft just before the error for the join at 0.0001. Two edges have a face on one side only:

- the edge from (10, −10, 20) to (10, 10, 20), used only by B's end wall;
- the edge from (9.9999999, −10, 19.998) to (9.9999999, 10, 19.998), used only by A's end wall.

The strip between these two edges is in no face: both copies were dropped. [`build::edges`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-boolean/src/build.rs#L4665) then finds an edge with one face and [gives up](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-boolean/src/build.rs#L4679). I did not trace which step before it drops the second copy.

## Suggested steps

1. Take the example with φ = 0.0001 and follow the two strip pieces through the selection. They lie on each other within the resolution and face the same way, so exactly one must be kept for the join and for the cut.
2. Decide "on each other" for the piece, by its largest distance, and not for the whole wall: the whole walls part by 20 φ, the pieces do not.
3. Add the three angles, both operations and both orders as tests.
4. Independently of that: when `build::edges` finds a lone edge, put its place into the error. "Defect(Build)" alone gives the user nothing to act on.

## Done when

- All cells of the table give the expected volumes with a clean full check.
- The two operand orders give the same volume.
- The narrower, one-sided and wider blocks stay right.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a3_boolean -- --only hinge
```

## Related

#290 (bar joined to a copy of itself turned by 0.001°), #399 (closed), #297 and #70. The repository has tests for close relatives, `hair_slope_wedge.rs`, `wedge_tip.rs` and `tilted_film.rs`, but none with two flush end walls. #309 ends in the same `Defect(Build)` on scx, with a different shape; whether it is the same cause is not checked.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

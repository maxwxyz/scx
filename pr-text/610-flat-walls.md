scx-blend: `blend_between` rounds between two flat walls and takes what lies between them

Part of #610.

## Problem

`blend_between` refused two flat walls that share no edge (`BetweenError::Wall`): a groove whose floor is so narrow that the ball rests on both walls, and a corner whose chamfer is smaller than the round asked for it. Rounding the edge does not help there, because the walls have no edge in common.

## Change

New module `between/flats.rs`. The planes of the two walls cross in a line. A ball of radius `r` that touches both touches each `r / tan(a / 2)` from it, `a` the angle between the walls, so the round is an exact cylinder along that line. There is one round, not one in front and one behind.

- **Walls that face each other**: the ball rolls in the open, and the round adds material.
- **Walls that face away from each other**: it rolls in the material, and the round takes some off.
- **The faces between the walls go**: a floor, a chamfer, an earlier round, or several in a row. A strip may lean against both walls, narrow along the round, and stop before the round does. Past its end the walls share an edge, which goes with it.

The faces between are deleted, the walls run on to the line they cross in, and that edge is rounded as `blend` rounds any. Where the walls cannot run on that far, as over a thin floor, the filling is made on its own and united with the body or taken from it.

What does not fit is refused by name, and the body stays as it was:

| Case | Refusal |
|---|---|
| The ball reaches the floor or the strip | `TooSmall`, with the least radius that builds |
| The walls end before the ball touches them | `TooLarge` |
| A hole in the floor, a pin on it, a floor that reaches in under a wall, a bore the round would cut | `InTheWay`, or `WallCut` for a hole in the wall |
| A wall goes on over a line onto a face that is not named | `RunsOn` |
| Walls with nothing across from them | `Apart` |
| Walls with only an edge between them | `SharedEdge`, as before |
| Two flat walls side by side | `Wall`, as before |

## Expected and measured

The area the round changes is `r² (1 / tan(a / 2) - (π - a) / 2)` less the corner behind the faces between the walls. I worked the values out by hand from that, not with scx. Volumes in mm³.

| Body | Radius | Expected | Main | Now |
|---|---:|---:|---|---:|
| **Groove, floor 4 wide, walls 30° off upright, 30 long: added** | 10 | **1846.713672** | refused | **1846.713672** |
| The same groove, 0.1 to 4 of material under the floor | 10 | 1846.713672 | refused | 1846.713672 |
| **Block 30 x 10 x 40 with a chamfer of 1: what is left** | 2 | **11965.663706** | refused | **11965.663706** |

The next rows give the volume the round changes. The tests hold each to 1e-9 of the volume or closer.

| Body | Radius | Expected change | Main |
|---|---:|---:|---|
| Groove with a floor of three flats | 10 | +1891.713672 | refused |
| Groove 60 long, one end cut on a slant to 40 on average | 10 | +2462.284896 | refused |
| Groove with a sharp bottom, a floor 3 above it for 20 of its 40 | 10 | +2635.489977 | refused |
| Corner 40 high, strip 1 wide below and 1.6 above, 1.5 times that on the other wall | 5 | -163.001837 | refused |
| The same corner | 9 | -643.709951 | refused |
| Corner, strip leaning to both walls and gone at half height | 5 | -211.268503 | refused |
| The same corner | 9 | -691.976617 | refused |
| Corner, strip 1.5 wide for 20 of 40, at one end, in the middle or in two parts | 5 | -192.101837 | refused |

- The block with the chamfer comes out as the round on its sharp edge does, to 1e-12 of its volume and with as many faces.
- 120 corners and grooves drawn at random, at angles from 1 to 179 degrees with the strip askew: each has the volume of the closed form within 1e-6, or is refused as `TooSmall` or `TooLarge`. None is refused for another reason.
- Every body passes the full check. The round is tangent to both walls all along.

## Decisions

- **Deleting, then rounding.** What `blend` does at an edge's ends, on slants, on bores and where walls are split, holds here too. The own filling is only for walls that cannot run on.
- **A hole, a pin or a notch between the walls is refused**, though the union would be sound. That is how the module treats it beside round walls, and a caller should not lose a hole without a word.
- **One round**, so `near` has nothing to choose between. Two asks for the same walls are `AskedTwice`.
- **Volume only grows or only shrinks**: faces between that lie outside the walls' planes are `InTheWay`.

## Limits

- The own filling, over a thin floor or beside a bore, needs flat faces between that run along the line, and flat ends. Otherwise the refusal names the face.
- The walls must reach the contact all along. A round that runs off a wall is `TooLarge`.
- A radius that varies is still `SizeKind`, a section other than the circle `Section`.
- Walls at less than 1e-9 to each other or to one plane have no line to roll along: `Wall`.

## Changed test

`between_flat::other_flat_walls_are_refused` no longer holds the groove, which builds now. Its other cases are unchanged.

## Checks

On commit `6b05173883a948213c993a328391042976779410`:

- `cargo xtask lint`
- `cargo test -p scx-blend --test all -- between blend_end_over_two_faces notch_that_narrows`: 345 passed, 0 failed, 3 ignored as before
- `cargo test -p scx-blend --lib between`: 118 passed, 0 failed
- `cargo test -p scx-offset --test all between_faces`: 1 passed

The rest of the workspace is left to CI.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

scx-blend: `blend_between` rounds beside a side of several faces that run smoothly into each other

Part of #610. Builds on #3235 and on the round between a tapered boss and a flat wall: of the changes only the last one is new here, and a merge brings the correction of the payment for faces across a rim from the first of those. All of it stands on 0.6.0.

## Problem

A side had to be one cylinder, cone or plane. A boss with a slot's outline, one with rounded corners, or a rib that leaves a boss in fillets was refused (`BetweenError::SeveralWalls`), though the gap beside it is as plain as between two round bosses. Naming only the face the ball touches first builds only as long as the filling stays on that face.

## Change

`between/chain.rs` reads such a side square to its axis as a chain of lines and arcs, each running smoothly into the next. All its faces stand along one axis, flat ones and cylinders, bulging or hollow.

- **Where the ball runs.** The chains, each moved out by the radius, cross in front of the narrowest place and behind it. Of the crossings whose contacts lie on the chains and whose ball is clear of the rest of them, the nearest counts. In front the ball may touch another face than behind.
- **What is made.** The filling runs along every face between the two contacts. The rounds are exact cylinders, as between two plain walls, and it is united with the body the same way.
- **Which faces to name.** Every one the filling lies on. The chain is read on past the faces named: where the filling would lie on the next one, `RunsOn` names that face and the edge to it. Faces the filling doesn't come to may be named as well and change nothing.
- **Which round is in front** is told by the way across the gap where it is narrowest.
- The path is taken only where a side was refused before, so what built is built as it was.

## Expected and measured

The area between the two outlines and the two arcs, from distances alone: halfway between the outlines the ball's centre is where both are `r` away, found by halving, its contacts are the nearest points, and the area is that of a polygon of many thousand corners on the outlines and arcs. For the slots it is checked against the closed form too. Volumes in mm³.

| Shape | Radius | Expected | Main | Now |
|---|---:|---:|---|---:|
| Slot's outline 10 wide and 38 long beside a boss of 4, 12 high | 3 | 249.017605 | refused | 249.017604 |
| Box 16 x 16 with corners of 2, its corner towards the flat of one with corners of 3, 11 high | 2 | 64.626086 | refused | 64.626085 |
| The same | 6 | 510.238549 | refused | 510.238547 |
| The same | 30 | 1226.618996 | refused | 1226.618989 |
| The same boxes, corner to corner | 2.5 | 56.708200 | refused | 56.708200 |
| The same | 9 | 415.040039 | refused | 415.040036 |
| Rib 8 wide that leaves a wall in fillets of 3, beside a boss of 5.5, 10 high | 2 | 102.062733 | refused | 102.062733 |
| The same | 4 | 136.763545 | refused | 136.763544 |
| The same with fillets of 6 | 5 | 147.225822 | refused | 147.225821 |
| Slot's outline 8 wide beside a boss of 5, 12 high, a ball far larger than both | 1000 | 1084.777514 | refused | 1084.777508 |

The two agree to 1e-8 of the volume.

- **At random.** 60 pairs of slots, rounded boxes and bosses, turned at will, with balls of 0.4 to 6 times the gap: 58 are built with the area above, 2 are refused by name. 40 ribs that leave a wall in fillets, beside bosses of 2 to 25: all are built.
- Every body passes the full check, and each round is tangent to both sides along its edges.

## Decisions

- **All faces of a side are named, none is added by scx.** The refusal says which one is missing. Taking neighbours in unasked would change a side the caller chose.
- **The faces may be named in any order,** and two of them may lie on one plane or cylinder with others between them, as a wall on both sides of a rib does.

## Limits

| Case | Refusal |
|---|---|
| Faces of a side that meet in a sharp edge, or don't meet | `SeveralWalls`, with one that is off |
| A side that ends at a sharp edge before the ball touches it | `WallCut`, with the edge |
| Tapered faces in a chain, or a chain beside a tapered boss | `SeveralWalls` |
| Sides that touch or cross | `WallsCross`, `SharedEdge` |
| A slanting end, something in the way | `EndNotSquare`, `InTheWay` |
| Free-form faces | as before, by the path for them |

## Checks

On commit `10aecc9ec91984b0fc0f8f8bc8fb08b064c46a7d`:

- `cargo xtask lint`
- the 98 tests of `scx-blend` in `between_chains` (10, new), `between_flat`, `between_flat_walls`, `between_flat_tapered`, `between_faces` and `between_faces_beside`: all pass

The rest of the workspace is left to CI.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

No display mesh when a round's outline touches the middle of an edge exactly at its own start point

## What happens

A post stands on a plate, 1 mm from the plate's side. Round its foot with r = 1. The outline of the round on the plate then just touches the plate's edge, in one point in the middle of that edge. The solid is right. But if the start point of the round outline (the seam) lies exactly at that touching point, the display mesh is refused: the body exists and cannot be shown. Turn the post by 1° and the mesh works.

![Plate from above: the round's outline touches the plate's edge](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/mesh-touch-on-edge.png)

## Smallest example (mm)

- Block: 20 x 20 x 10, x and y from −10 to 10, z from 0 to 10.
- Post on it: radius 5, height 8, its wall 1 from the block's side, its seam on the line towards that side (180° in my program).
- Join them, round the foot with r = 1. The outline on the block is a circle of radius 6 that touches the block's edge.
- `tessellate` with any chord from 0.5 to 0.001.

## Expected

A closed mesh. The body is right: volume 4000 + 200π + 2π(5(1 − π/4) + 5/6 − π/4) = 4635.361631807, 9 faces, clean full check.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| shape | seam 0°, 179° | seam 179.999°, 179.99999°, 180.001° | seam 180° |
|---|---|---|---|
| wall 1 from the side, r 1 (4635.361631807) | right | `Defect(Duplicate { face: 0 })` | `Defect(Crack { edge: 0 })` |
| wall 2 from the side, r 2 (4657.695677294) | right | `Defect(Duplicate { face: 0 })` | `Defect(Crack { edge: 0 })` |
| hole R5 through the block, wall 1 from the side, rim round r 1 (3207.558735514) | right | not run | `Defect(Crack { edge: 0 })` |

The chord makes no difference.

## Where

At 180° the seam vertex of the outline lies on the block's edge, but the edge has no vertex there. The edge is cut into chords without knowing about that vertex, so on the flat top one vertex lies in the middle of a chord. [`meet`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/face.rs#L1715) finds it and, because the face is plane, [reports a crack](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/face.rs#L1751): only curved faces may be split there. Close to 180° the vertex and the nearest point of the edge almost coincide. The triangle between them has no height, and [`flat`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/face.rs#L1664) reports two points in one place.

## Suggested steps

1. Before the edges are cut into chords, collect for each face the vertices of one loop that lie on an edge of another loop within the resolution.
2. Give each of these places to that edge as a point it must pass through. Both faces of the edge use the same points, so the mesh stays closed.
3. For a vertex that lies near the touching point but not on it, use the same point of the edge if the two are closer than the resolution, and otherwise cut the edge at the nearest point.
4. Tests: the table above, at chords 0.5, 0.05 and 0.001.

## Done when

- Every cell gives a closed mesh whose volume comes within the chord's error of the body's.
- Seams at 0° and 179° keep their meshes.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only at-side-touch
```

```bash
cargo run --release --bin a2_edges -- --only foot-touch
```

## Related

I found no issue on meshing a loop that touches an edge. The mesh of a ball that rests on a face fails for another reason (separate issue).

🤖 Generated with [Claude Code](https://claude.com/claude-code)

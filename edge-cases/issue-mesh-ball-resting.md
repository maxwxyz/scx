No display mesh for a ball that rests on a plate, depending on how the ball is turned

## What happens

A ball that rests on a plate touches it in one point. scx joins the two into one body with that point as a common vertex, which is right. The display mesh of the ball then depends on how the ball is turned about its own axis: with the axis level and the seam at 0°, 45°, 90°, 135° or 180° the mesh is refused, at other angles it works. 0° is what a user gets who draws the ball in the ordinary way.

## Smallest example (mm)

- Block: 20 x 20 x 20, z from 0 to 20.
- Ball: radius 5, centre (0, 0, 25), axis along x, seam at 0°. It touches the block at (0, 0, 20), on the ball's own equator.
- Join them, then `tessellate` with chord 0.03.

## Expected

A closed mesh of both lumps. The body is right: 8000 + 4/3 · 125π = 8523.598775598, clean full check.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| ball's axis | seam | mesh at chord 0.03 |
|---|---|---|
| level | 0°, 45°, 90°, 135°, 180° | `Defect(Duplicate { face: 6 })` |
| level | 15°, 22.5°, 30°, 60°, 90.0001°, 120° | about 2420 triangles |
| level | 270° | 2422 triangles |
| tilted by 30° | 0°, 15°, 22.5°, 30°, 45°, 60°, 90°, 90.0001°, 120°, 135°, 180°, 270° | about 2420 triangles |

At 0°, 90° and 180° I also tried other chords; it fails at all of them. It also fails mirrored, turned in space, up to 1e6 mm from the origin and in sizes from 1/1000 to 10000 times.

## Where

The touching point is a loop of the ball's face that consists of one point. A [note in the code](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/curved.rs#L2602) says what follows from that: "A one-point loop has no segments". The mesh lays a grid of its own points on the ball, in rows, and [keeps them clear of the boundary](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/curved.rs#L6106-L6160) by testing against the boundary's segments. A single point has none, so it is not kept clear. When a grid point falls exactly on it, the face has two points in one place, and [`flat`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/face.rs#L1664) refuses the mesh.

The table fits this. The grid has a row on the equator and columns at even fractions of the turn. The failing seams are the multiples of 45°, where the touching point is a grid point. With the axis tilted, the point lies off the equator's row and no angle fails. I drew this from the table and the code; I did not print the grid.

## Suggested steps

1. In the clearance test, treat a loop of one point as a segment of length zero, so that grid points near it are left out.
2. Check that the point itself still becomes a corner of the mesh.
3. Tests: the table above, and a ball resting in a corner (two or three such points).

## Done when

- Every row of the table gives a closed mesh.
- The other rows do not change by more than a few triangles.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a3_boolean -- --only ball-on-face-join-equator
```

## Related

I found no issue on meshing a face with a touching point.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

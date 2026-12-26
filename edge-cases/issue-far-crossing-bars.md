Two crossing round bars, turned and 100 m from the origin, give a failed check or an internal error

## What happens

Two equal round bars that cross at a right angle are an everyday joint. scx joins them and finds their common part correctly in every place I tried, except when the pair is turned in space and also stands about 1e5 mm (100 m) or more away from the origin. Then the answer depends on where the seam of one bar lies: at 0° the operation ends with an internal error, at 180° it returns a body whose volume is right but which the full check rejects, and at 37° and 90° everything is right.

## Smallest example (mm)

- Bar 1: radius 5, length 20, along the local z axis, centred. Bar 2: the same along the local x axis, its seam at the local +y side (0°).
- Local axes: x = (0.8, 0.6·12/13, 0.6·5/13), y = (−0.6, 0.8·12/13, 0.8·5/13), z = (0, −5/13, 12/13).
- Local origin at (1e5, −0.7e5, 0.3e5).
- Common part, or join.

## Expected

Common part 16/3 · 5³ = **666.666666667 mm³**, join 2 · 500π − 666.666666667 = **2474.925986923 mm³**. At 1.3e5 mm from the origin a double still resolves about 1.5e-11 mm, so there is ample room below the resolution of 1e-5 mm.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| distance along x (mm) | bar 2's seam | common part | join |
|---|---|---|---|
| 0 (turned only) | 0°, 37°, 90°, 180° | right | right |
| 1e3, 1e4 | 0° | right | right |
| 1e5 | **0°** | `Defect(Loops { cause: "pcurve_loop_winds" })` | the same |
| 1e5 | 37°, 90° | right | right |
| 1e5 | **180°** | volume right, full check: `TrimShape { fault: Sharp }` | the same |
| 1e6 | **0°** | `Defect(Loops { cause: "pcurve_loop_winds" })` | the same |
| 1e3 to 1e6, not turned | 0° | right | right |

## Where

The two cut curves cross each other in two points, at local (0, ±5, 0). At 0° and 180° the seam of bar 2 runs exactly through one of them. So four pieces of curve and the seam meet in one vertex, and each piece has to be put on the right side of the seam. The error comes from the test that each loop closes in the cylinder's own coordinates ([`pcurve_loop_winds`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-brep/src/pcurve.rs#L301)). It says that one piece ended a whole turn away from the next. I did not trace which step picks the wrong side. That it happens only with both a turn and a distance speaks for a comparison with a limit that does not grow with the size of the coordinates.

## Suggested steps

1. Run the example at 1e5 with the seam at 0° and look at the four pieces that end at (0, 5, 0): on which side of the seam is each put, and against which limit.
2. Compare angles there with the rounding of the coordinates divided by the radius, not with a fixed number.
3. Add the table as a test; the seam position must not change the answer.

## Done when

- All cells of the table give the volumes above with a clean full check.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a6_across -- --only steinmetz
```

## Related

#50 (ball and cylinder far from the origin). The tests `issue_31833_crossing_cylinders_far_from_origin_seam_test_36`, `far_cylinders.rs` and `figure_eight_far.rs` cover neighbouring cases; none of them has the seam through the crossing point, a turn and this distance together.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

# scx 2399: causes of the three open points

Measured on main 40e3be107542faed67797190b543470b6c5bea1c (0.10.0).

## 1. Case B at 2.4 on the turned body

Place: `scx-boolean`, `imprint_curves/uv.rs`, `once_met` (the residual test `MET`).

The sheet of the round is cut by the groove's cylinder. That cut touches the groove's rim where the rail crosses it: a touch, no crossing. The search for the crossings gives two places there, the touch and one 1.46e-5 mm beside it. `once_met` keeps every place that meets to a thousandth of the coincidence, and near a touch the residual falls with the square of the way: 6.4e-9 mm at that place, so it was kept. The rim was cut a second time there and the sheet's own edge was not, and the stitch refused the body (`NotSolid`, an open edge).

It is not only the turned body. On main these are refused as well: 2.41 on the body as it stands, in both modes, and 2.39 on the turned one under `Sample`.

## 2. Case A at 2 on the other body

Place: `scx-blend`, `crease_sheet/corner.rs`, `at_end`.

At 2 two rails leave at once: the flat's rail over the left side at the top, the cone's rail over the groove's rim at the foot. `at_end` took only a plan with exactly one leave. With two, nothing is carried on and no corner is cut.

"Cone slope 1.5" can be read in two ways. The body used first: groove 3, the cone widens by 1.5 mm in radius per mm of height, foot at z 16 (radius 9 at the top), flat at x + y = 4. There 1 and 1.5 build on main and 1.6 to 2.5 are refused. The other reading (1.5 mm of height per mm of radius, foot at z 13) needs the same and is tested too.

## 3. Cone with the leaning flat

Two causes, one after the other.

**The size is not asked for.** Place: `scx-blend`, `insert.rs`, `answered`, the arm for `Unrolled` with `wholly_off`. At 1.5, 1.9 and 1.95 the run is taken along the ball's centre, and its middle reads as off the face. Then only `reaching_fit` looked for a size, for a ball that is off the face all along. This one does reach the face, so no side edge bounds it, and the function gave up there. What bounds it is the end at the top, and `ends_past_side_before_trace` gives 1.150048908 for that.

**The trace creeps to a stop under `Prove`.** Place: `scx-surface`, `blend/rail.rs`, `PROBE`, read by `Tracer::step` in `scx-blend`, `trace.rs`. On some copies (mirrored 1.25 to 1.7, the cone's seam at 0.4 rad with 1.25, at -1.4 rad with 1.7) the trace ends as `Stalled` after 65536 steps, at a place where nothing is wrong with the ball. The step rule reads how fast the box test's contraction grows over 1/1024 of the edge's parameter. This edge is a hyperbola with an axis of 98.6 m, and its parameter runs over only 0.0073 from end to end. So the test is a seventh of the edge long, and its box on the cone is 23 degrees wide. The square of the cone's normal is between 4 and 2372 there. The contraction read is a thousand and more, the step asked for shrinks to 1e-12, though the rails' own shape allows 3e-4.

How wide the box comes out depends on where the cone's seam lies, so it was one row on one copy and another on the next.

## Do they belong together?

1 and 2 are in the same path, the cut of the round's sheet at a corner (#2477), with a cause of their own each. 3 is separate from both.

## Overlap with other drafts

- 3984 (#3841) and 4052 (#4037) held only their claim commits when I looked, so there is nothing to compare yet.
- 4052 is about the size a refusal names. The new call in `answered` is in that area. It covers only a run read as wholly off its face. The cases found beside it (see the report) are left to 4052.

## Proposal

One pull request with three commits. Each point has its own tests.

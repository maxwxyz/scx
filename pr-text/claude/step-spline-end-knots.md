scx-p21: read a B-spline with an unused control point at its end

Part of #418 (https://github.com/tangency-labs/scx/issues/418), case 2.

## What was wrong

Some programs write a B-spline whose first or last knot has the multiplicity degree + 2. The control point at that end has no effect on the curve: its basis function is zero everywhere. The reader refused such a file with `BadParam "knot multiplicities from 1 to the degree + 1"`, and the body with it. solidcore reads it and leaves the point out.

## What changes

- `src/part42/end_knots.rs` (new): a knot at an end may have the multiplicity degree + 2. It is lowered to degree + 1, and the control point outside the net in use is left out together with its weight.
- `src/part42/read.rs`: this holds for curves (also in the parameter plane) and for both directions of a surface, for a first knot, a last knot or both.
- `Reader::unused_points()` gives, for each such entity, how many control points were left out.
- Knot counts, point counts and weights are checked against the list as the file writes it, before anything is dropped or expanded.
- Still refused, with the same message: degree + 3 at an end, degree + 2 at an inner knot, and degree + 2 at an end when the control points do not match the knots or the list is wrong in another way.
- Refused too: an end multiplicity of degree + 2 that leaves no more control points than the degree, such as (5, 3) on a cubic of four points. Such a list fits the points as written, but what remains is no spline. This holds for curves, pcurves and both directions of a surface.

## Decisions to review

- Exactly one unused point per end is accepted, as the issue asks. solidcore accepts more.
- `scx-step` does not pass `unused_points()` on as an import note yet. That would touch the notes other open work changes, so it is left out here.

## Limits

- The ledger rows (29248 to 29257 and 39934, PF4947) are not changed here.

## Base

`main` at 3e3dc893. Not stacked, independent of the branch for case 3.

## Checks

On bb7c35ce, the current head:

- `cargo test -p scx-p21`: all pass (28, 30, 36, 6, 14, 6 and the 9 in the new `tests/spline_end_knots.rs`).
- The whole tests of `scx-step` and `cargo xtask lint` are running on this commit. Do not mark the PR ready before their result stands here.

The review finding on multiplicities (5, 3) was right. At 86975647 the two new tests for it fail: the reader gives a cubic of three points, and a surface of one row or one column. bb7c35ce mends it.

On 86975647, the commit before:

- `cargo test -p scx-step`: 41 of the 43 test programs ran, 834 tests pass, 0 fail, 7 are ignored. The two coil tests had not finished.

On 9e901802:

- `cargo test -p scx-step --test spline_end_knots`: 2 of 2 pass. The block 20 x 30 x 10 with one edge a cubic B-spline and an unused last control point builds as one solid of 6000 mm³ with 6 faces, 12 edges and 8 vertices. With degree + 3 it is refused.
- The same with `part42/read.rs` and `part42/mod.rs` of 3e3dc893: the block is not built and the test fails. The refusal of degree + 3 passes on both.

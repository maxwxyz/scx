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
- `cargo test -p scx-step`: all 43 test programs pass, the two long coil tests included. 838 tests passed, 0 failed, 11 ignored (none of them touched by this branch).
- `cargo xtask lint` (format, Clippy as in CI): passed. No pin checkout, so the derivation records were not compared.

On 9e901802:

- `cargo test -p scx-step --test spline_end_knots`: 2 of 2 pass. The block 20 x 30 x 10 with one edge a cubic B-spline and an unused last control point builds as one solid of 6000 mm³ with 6 faces, 12 edges and 8 vertices. With degree + 3 it is refused.
- The same with `part42/read.rs` and `part42/mod.rs` of 3e3dc893: the block is not built and the test fails. The refusal of degree + 3 passes on both.

## Review findings

- **5050226262** (multiplicities (5, 3) on a cubic of four points): right, mended in bb7c35ce. At 86975647 the two new tests for it fail: the reader gives a cubic of three points, and a surface of one row or one column.
- **5050485252** (no more control points than the degree, no end trimmed, such as degree 3, three points, (4, 3)): no change.
  - `main` reads such a list the same way, and this branch does not touch it. The refusal comes one step later, when the kernel spline is made ("7 knots, at least 8 needed").
  - Measured on 3e3dc893 and on bb7c35ce with the same result: a block with one edge or one face on such a spline, degrees 1 to 5, 1 to degree points, every list of multiplicities that fits them, as a plain, a trimmed and a rational curve and in either direction of a surface. 12375 files, all refused with that error, none built, no panic. The same block with enough points builds.
  - Refusing in `scx-p21` would lose files that read today. A `SURFACE_CURVE` whose 3D curve is sound and whose `PCURVE` is such a spline builds on both commits, because `scx-step` computes its own parameter curves. With the check moved to the front, the whole body would be refused.

final: bb7c35ce

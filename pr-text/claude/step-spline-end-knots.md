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

## Decisions to review

- Exactly one unused point per end is accepted, as the issue asks. solidcore accepts more.
- `scx-step` does not pass `unused_points()` on as an import note yet. That would touch the notes other open work changes, so it is left out here.

## Limits

- The ledger rows (29248 to 29257 and 39934, PF4947) are not changed here.

## Base

`main` at 3e3dc893. Not stacked, independent of the branch for case 3.

## Checks

On 86975647:

- `cargo test -p scx-p21`: all pass (28, 30, 36, 6, 14, 6 and the 7 new ones in `tests/spline_end_knots.rs`).
- The whole tests of `scx-step` are running. An earlier commit of this branch (9e901802) failed one of them, `sc_b20_step knot_multiplicities_are_checked_before_they_are_expanded`: a knot list without the matching point was refused for its count instead of its multiplicity. 86975647 mends that; the expected value was not changed.

On 9e901802:

- `cargo xtask lint`: passed. No pin checkout was present, so the derivation records were not compared. It runs again on the final commit.
- `cargo test -p scx-step --test spline_end_knots`: 2 of 2 pass. The block 20 x 30 x 10 with one edge a cubic B-spline and an unused last control point builds as one solid of 6000 mm³ with 6 faces, 12 edges and 8 vertices. With degree + 3 it is refused.
- The same with `part42/read.rs` and `part42/mod.rs` of 3e3dc893: the block is not built and the test fails. The refusal of degree + 3 passes on both.

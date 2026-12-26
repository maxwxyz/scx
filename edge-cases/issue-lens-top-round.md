Rounding or chamfering the whole top of a lens-shaped body by half its thickness gives a broken solid instead of an error

## What happens

Take the common part of two round posts: a thin lens with two sharp ends. Round the whole outline of its top with exactly half the thickness of the lens. The two rounds then meet in the middle of the top face, and nothing of the flat top is left. scx answers with a solid and no error, but the solid is broken: the flat top is still there as a sliver about 2.4e-5 mm long and 2e-11 mm wide, volume and area are not a number, and the full check finds two edges on top of each other. A caller that does not run the full check goes on with that body.

![Lens seen from above: the outline and the two arcs its rounds leave on the top face](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/lens-top-round.png)

## Smallest example (mm)

- Post 1: radius 10, height 5, foot centre (0, 0, 0). Post 2: the same at (18, 0, 0).
- Common part of the two: a lens 2 thick in the middle (x from 8 to 10), with its ends at (9, ±4.358899).
- Round both arcs of the top outline (z = 5) with r = 1.

## Expected

One closed solid of volume **55.383877369 mm³**, or an error that names the largest radius that fits.

At the height s above z = 4 the body is the lens with its outline moved in by 1 − √(1 − s²). Moving the outline of the lens in by w gives the common part of two circles of radius 10 − w with the same centres. With A(w) = 2(ρ² acos(9/ρ) − 9√(ρ² − 81)), ρ = 10 − w:

V = 4 A(0) + ∫₀¹ A(1 − √(1 − s²)) ds = 55.383877369

A(1) = 0, so the top face ends in the single point (9, 0, 5). It has no area and is not a face of the result.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| lens | asked for | expected volume | result |
|---|---|---|---|
| 2 thick (axes 18 apart) | r 0.5 | 57.820638133 | right |
| | r 0.99 | 55.444447706 | right |
| | r 0.9999 | 55.384485035 | right, but the full check cannot decide one face pair (`SsiRefused`, `Unresolved`) |
| | **r 1** | 55.383877369 | **broken solid, no error**: `EdgesWithinCoincidence`, volume NaN |
| | r 1.0001, r 1.5 | none | error `CornerSolve { cause: Apart }`, reported as a defect and without a size that fits |
| | **chamfer 1** | 51.630013213 | **broken solid, no error** |
| 0.1 thick (axes 19.9 apart) | r 0.04, 0.049, 0.0499 | 0.664927767, 0.664360663, 0.664299483 | right |
| | **r 0.05** | 0.664292639 | **broken solid, no error** (seams at 0° and 37°) |
| | r 0.0501, r 0.06 | none | error `CornerSolve { cause: Apart }` |
| | **chamfer 0.05** | 0.662168110 | **broken solid, no error** |

A finer walk at the thick lens: the result is broken from r = 0.999999 up to 1.000000000001.

## Where

[`Insert::consume`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L32677) removes the faces a blend uses up. It returns at once [when no edge collapsed and no support was bared](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L32693). Here neither happened: the old outline is not shrunk to a point, it is replaced by two new rails that share both their ends. The face between those two rails has no width, but nobody looks at it. The tools for the decision exist: [`no_width`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L33077), and [`rings`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L34720) does the same job for a face between two whole circles.

## Suggested steps

1. In `consume`, also look at each support that is left with one loop of exactly two uses, both of them new rails. Ask `no_width` with the body's resolution.
2. Where it has no width, remove the face and merge its two edges as for a collapsed edge. Here the two arcs touch in one point only, so the two round faces meet in the vertex (9, 0, 5) and in the two mitre edges that run to it.
3. Where the case cannot be decided, refuse with `TooLarge` and the size that fits, not with a body.
4. For r above half the thickness, answer `TooLarge` with the fitting size in place of the defect `CornerSolve`.

## Done when

- The two lenses with r equal to half the thickness and the two chamfers give the volumes above, closed, with a clean full check, for seams at 0° and 37°.
- r from 0.999999 to 1.000001 at the thick lens gives a sound body or an error, never a body with a volume that is not a number.
- r 1.0001 names a fitting size of 1.
- All rows marked "right" keep their volumes.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only lens
```

## Related

#319 (chamfer or round of the foot of a raised shape round its sharp tip), #38 (a face that narrows to a point) and #86 (a rim whose next face is narrower than the round). They ask for a body where solidcore refuses or errs at a sharp end or at a narrow neighbour; here the rounded face itself vanishes in its middle, and scx answers with a broken body.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

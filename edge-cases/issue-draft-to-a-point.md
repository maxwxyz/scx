Drafting a round post until its walls meet in a point is refused, while a square block becomes a pyramid

## What happens

Draft the wall of a post by just the angle at which it ends in a point. The result is a cone, which scx can store and which it makes itself when extruding with a taper. The draft refuses it. The same draft on a square or an oblong block works and gives a pyramid or a ridge. An angle that is 0.0005° smaller also works on the post.

## Smallest example (mm)

- Post: radius 5, height 10.
- Draft its wall inward about the bottom by atan(5/10) = 26.565051177°.

## Expected

A cone with base 5 and height 10: 250π/3 = **261.799387799 mm³**, two faces.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| body | angle | expected (mm³) | result |
|---|---|---|---|
| cube 10 | 26.565051° | 333.333333333 | right, 5 faces |
| block 16 x 10 x 10 | 26.565051° | 633.333333333 | right, 5 faces |
| post R5 x 10 | 26.564593° | 261.804623892 | right |
| **post R5 x 10**, seams 0°, 37°, 90°, 180° | 26.565051° | 261.799387799 | refused: `ClosesBand` |
| **slot shape 30 x 10 x 10**, same seams | 26.565051° | 1261.799387799 | refused: `GapDoesNotClose { NoCurve }` |
| **block 20 x 20 x 10, upright edges round R2** | 11.309932° | 3241.887902048 | refused: `GapDoesNotClose { NoCurve }` |
| **block 20 x 20 x 10 with a hole R2**, drafted closed at the bottom | 11.309932° | 3958.112097952 | refused: `ClosesBand` |
| post, slot shape | 27.021582° | none | refused, rightly: `ConePastApex` |

## Where

The top circle shrinks to a point. The replacement knows this case by name: [`ClosesBand`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-local/src/replace.rs#L258) means "a closed edge between these faces would shrink to a point". It is raised [here](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-local/src/replace.rs#L6409-L6416) when the new cone and the plane at the top meet in a point only. When only part of the top's outline is an arc that shrinks, as on the slot shape and the rounded block, the lines below end in the general "no curve" refusal.

## Suggested steps

1. For a closed edge that shrinks to the cone's tip: drop the edge and the top face, and close the cone with a collapsed edge at its tip, as the cone primitive has.
2. For an arc between two walls that shrinks to a point: merge its two end vertices into one at the tip and drop the arc. The slot shape's top then becomes a ridge between two tips.
3. For the hole: the wall becomes a cone whose tip lies on the bottom face; the bottom loses its hole.
4. Tests: the table above.

## Done when

- Every row gives its expected volume with a clean full check.
- Angles past the tip keep `ConePastApex`.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a4_hollow -- --only draft-
```

## Related

`ClosesBand` refers to solidcore #19904, where the same case is refused on purpose. The [tapered extrusion](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-taper/src/lib.rs#L8-L9) already closes in "an apex or a ridge". I found no issue on a draft that ends in a point.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

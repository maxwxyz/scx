A sketch curve with a small loop is extruded into a solid that runs through itself, without an error

## What happens

A spline in a sketch can cross itself in a small loop, for example when two handles are pulled a little too far at a sharp tip. scx refuses such an outline when the loop is large. When it is small the outline is accepted, and `extrude` gives a solid whose wall runs through itself, without an error. Small does not mean below the resolution: a loop 0.056 mm tall and 0.0025 mm wide is accepted, 250 times the resolution. In a sketch 1 m wide one of 0.56 mm is.

![The outline, and the loop at its top](https://raw.githubusercontent.com/maxwxyz/scx/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2/images/small-loop.png)

## Smallest example (mm)

- Outline: the line from (0, 0) to (10, 0), closed by one cubic curve from (10, 0) back to (0, 0) with the handles (−0.05, 10) and (10.05, 10).
- The curve passes the point (5, 7.4442) twice. Between the two passes it makes the loop.
- `Region::drawn`, then `extrude` by 5.

## Expected

A refusal, as for the larger loops: `Touching`, with the curve named twice.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

The curve's handles are (−e, 10) and (10 + e, 10), everything times the scale.

| scale | e | loop, tall x wide | `Region::drawn` and `extrude` |
|---|---|---|---|
| 1 | 0.1 and more | 0.111 x 0.0070 | refused, right |
| 1 | **0.05** | 0.056 x 0.0025 | solid of 149.25 mm³, no error |
| 1 | 0.02, 0.01 | 0.022 x 0.0006, 0.011 x 0.0002 | solid, no error |
| 0.1 | 0.5 and more | 0.052 x 0.0076 | refused, right |
| 0.1 | **0.2** | 0.022 x 0.0020 | solid of 1.47 mm³, no error |
| 10 | 0.05 and more | 0.558 x 0.0249 | refused, right |
| 10 | **0.02** | 0.224 x 0.0063 | solid of 14970 mm³, no error |
| 100 | 0.01 and more | 1.123 x 0.0223 | refused, right |
| 100 | **0.005** | 0.562 x 0.0079 | solid of 1499250 mm³, no error |

Every solid in the table passes `contract`. The mesh is refused with `Defect(Crossing)`. The full check finds the crossing on each of them (`LoopsCross`), but `extrude` does not run it, so nobody hears of it at that point.

## Where

A cubic that turns by half a turn or more is [cut in two](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-planar/src/drawn.rs#L645) at its middle, here the top of the loop. The two halves are then asked whether they touch elsewhere than at their shared joint. [`contact_hulls`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-planar/src/general.rs#L965) drops every pair of pieces that both lie within [`joint_reach`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-planar/src/contact.rs#L343) of the joint, `4 sqrt(R res) + 4 res`. That is right for two curves that leave a joint side by side. Here the crossing itself lies within that reach, and it is never looked at.

## Suggested steps

1. Ask each cubic for its own crossing before it is cut. There is a closed form. With `B(t) = a t³ + b t² + c t + d` and `×` the 2D cross product, the two parameters have the sum `s = −(a × c) / (a × b)` and the product `s² − (b × c) / (a × b)`. The curve crosses itself where both are real, different and in [0, 1]. For the example this gives 0.45686 and 0.54314.
2. Refuse the outline with `Touching` where the two passes are farther apart along the curve than the resolution can tell.
3. For Béziers of higher degree, which have no such form, do not drop a pair near the joint of two halves of one curve unless the direction of the curve turns by less than half a turn over both pieces together. Two pieces that turn less than that cannot meet again.
4. Tests: the table above, and a loop off the middle. With the handles (−0.1, 11) and (10.3, 9) the two parameters are 0.39913 and 0.55239, and the outline is refused today as well.

## Done when

- Every row of the table is refused with the curve named.
- Outlines without a loop build as before: with the handles (0.1, 10) and (9.9, 10) the volume is 151.5 mm³, with (1, 10) and (9, 10) it is 165 mm³.
- The outline with e = 0, which has a sharp tip in the middle of the curve, stays refused (`Degenerate`).

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- small-loop
```

## Related

I found no issue about an outline that crosses itself in one curve. #274 asks which point a connector of a loft joins at a crossing.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

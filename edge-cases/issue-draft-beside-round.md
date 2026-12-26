Drafting one side of a block is refused when an upright edge next to it is rounded

## What happens

Take a block, round one upright edge and draft one of the two sides next to the round, starting at the bottom edge. This is a common step for moulded parts. scx refuses it with "a loop of a face crosses or touches itself on the new surface". No loop crosses itself: the same body builds when the leaning plane is used to cut the block, and the draft itself works as soon as it starts 0.001 mm below the bottom.

![Block from above with a drafted side beside a round, and the round's wall unrolled](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/draft-beside-round.png)

## Smallest example (mm)

- Block: 20 x 20 x 10, one corner at the origin, the upright edge at (20, 20) round with r = 2.
- Draft the side y = 20 by 5° inward about the plane z = 0, pull direction +z.

## Expected

One closed body with 7 faces. At height z the side has moved in by d = z · tan 5°. It cuts off a strip over the flat part (18 · d) and half a segment of the round's circle:

- cut off at height z: 18d + ½ (4 acos(1 − d/2) − (2 − d) √(4d − d²))
- volume: 4000 − 40(1 − π/4) less the integral of this from z = 0 to 10 = **3908.522958980 mm³** (numeric, error below 1e-6)

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| body and step | angle | expected (mm³) | result |
|---|---|---|---|
| **block, drafted from the bottom edge** | 0.5° | 3983.424895473 | refused: `LoopCrossesItself` |
| | 2° | 3958.907493004 | refused: `LoopCrossesItself` |
| | 5° | 3908.522958980 | refused: `LoopCrossesItself` |
| block, drafted about a plane 0.001 below the bottom | 0.5° | 3983.423290487 | right |
| | 2° | 3958.900939422 | right |
| | 5° | 3908.506194503 | right |
| block, drafted about a plane 0.1 or 2 below | 0.5°, 2°, 5° | in `matrix.tsv` | right |
| block, cut by the leaning plane | 0.5°, 2°, 5° | as in the first three rows | right, 7 faces, clean full check |
| **slot shape 30 x 10 x 10, one flat side** | 0.5° | 2776.237312900 | refused: `LoopCrossesItself` |
| (seams 0°, 37°, 90°, 180°) | 5° | 2684.369976039 | refused: `LoopCrossesItself` |

Drafting all four sides of a block 20 x 20 x 10 together with its four rounds is right.

## Where

The new edge between the leaning side and the round starts at the corner where the draft starts. There it runs in the same direction as the bottom edge of the round: at a distance s from the corner it is only about s²/(2r · tan a) higher. The loop of the round's face comes in along one of the two edges and goes out along the other, and close to the corner they are nearer to each other than the resolution (for 5° and r = 2 over a length of about 0.002 mm).

The check of the new loops, [`uv_boxes_apart`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-local/src/loops.rs#L1999-L2022), cuts both edges into pieces and wants the pieces of one loop to stand apart by the resolution, unless the loop runs on in one direction there. At this corner it turns back, so the check answers `NearItself`, which becomes the refusal [here](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-local/src/replace.rs#L2079-L2081). Extra output in the source confirmed that the refusal comes from this line.

## Suggested steps

1. In `uv_boxes_apart`, treat two edges that meet at a common corner separately: near the corner they may be as close as they like, if they do not cross away from it.
2. Prove that from the two curves: both leave the corner in one direction, and their curvatures differ. Then they only meet in the corner, up to a distance that follows from the curvatures. From there on the boxes stand apart as now.
3. Keep the refusal for loops that really cross.
4. Tests: the table above, and a loop that touches itself at a place that is no corner, which must stay refused.

## Done when

- Every row gives its expected volume with a clean full check.
- A slot's floor that is moved through the far wall stays refused with `LoopCrossesItself`.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a4_hollow -- --only draft-beside-round
```

```bash
cargo run --release --bin a4_hollow -- --only draft-one-flat
```

## Related

- #97 (closed): draft of a pocket's walls together with their rounded corners. Here only one wall is drafted and the round stays as it is.
- #96 (closed): draft of a side that already leans.
- A text from the same search is about a draft whose walls meet in a point at the other end. It fails for another reason.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

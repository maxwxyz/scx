Rounding the foot of a post fails when the round reaches a few thousandths past the plate's side, depending on the post's seam

## What happens

A post stands on a plate, close to one side. Round its foot. If the round is a little wider than the strip that is left between the post and the side, it is cut off at the side. scx can do that: with an overlap of 0.01 mm or more it always builds. With an overlap between about 0.00002 and 0.005 mm it depends on the seam of the post (the start line of the cylinder, which is no part of the shape). For some seams the body builds, for others the rounding is refused or ends in an internal error.

![Plate from above: the outline of the foot round reaches a little past the plate's left side](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/foot-round-past-side.png)

Such small overlaps come up when a size is meant to fit exactly and is off by a rounding, such as a round of 1 on a strip that measures 0.9999.

## Smallest example (mm)

- Post: radius 5, height 8, centre at (0, 0), standing on z = 0, seam at 37°.
- Plate: 20 x 20 x 10, y from −10 to 10, z from −10 to 0, its left side at x = −5.9999. The strip between post and side is 0.9999 wide.
- Join both, then round the foot with r = 1. The round reaches e = 0.0001 past the side.

## Expected

One closed body. The volume is the plate, the post and the ring of the round (Pappus), less the part of the ring that would lie beyond the side:

- 4000 + 200π + 2π(5(1 − π/4) + 5/6 − π/4) = 4635.361631807
- The part beyond the side is an integral over the radius from 6 − e to 6: height of the round there, 1 − √(1 − (6 − ρ)²), times the arc 2ρ · acos((6 − e)/ρ). It is less than 1e-9 up to e = 0.001.

| e | expected (mm³) |
|---|---|
| up to 0.001 | **4635.361631807** |
| 0.005 | 4635.361631802 |
| 0.01 | 4635.361631754 |
| 0.2 | 4635.359753450 |
| 0.5 | 4635.314691333 |

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

The nearest point of the side lies at 180° on the post. "right" means the expected volume, 9 faces and a clean full check.

| e | seam 0° | 1° | 37° | 90° | 179° | 180° |
|---|---|---|---|---|---|---|
| 0.00002 | right | `LoopSense` | `LoopSense` | right | `LoopSense` | `Nurbs … AfterFoot(Piece)` |
| 0.0001 | right | `LoopSense` | **`LoopSense`** | right | `LoopSense` | `Nurbs … AfterFoot(Piece)` |
| 0.0002 | right | `LoopSense` | `LoopSense` | right | `LoopSense` | **`Defect(Piece)`** |
| 0.0005 | right | right | right | right | right | **`Defect(Piece)`** |
| 0.001 | right | right | right | right | **`Defect(Piece)`** | **`Defect(Piece)`** |
| 0.005 | right | right | right | right | `Nurbs … AfterFoot(Piece)` | right |
| 0.01, 0.2, 0.5 | right | right | right | right | right | right |

All errors come wrapped in `Crease { cause: Boolean(…) }`. `Defect` is the kind scx keeps for its own faults.

With `Proofs::Sample` every cell is right. The same plate with a hole instead of the post, and its rim rounded at e = 0.0001, is right for the seams 0°, 37°, 90° and 180°.

## Where

On the side of the plate the round leaves a strip that is about 2√(12e) long and only e²/2 high: at e = 0.0001 it is 0.07 long and 0.000000005 high. Up to e = 0.0045 the strip is lower than the resolution of 0.00001.

The rounding makes the ring of the round as a solid of its own, cuts it at the plane of the plate's side and joins it to the body. Extra output in the source showed where the three errors come from:

1. `LoopSense` comes from [the cut of the ring, `keep_side`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/crease.rs#L10551-L10583). The error means that the area of a traced loop is too small for its sign to be proved ([description](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-boolean/src/error.rs#L363-L372)). That fits the strip.
2. In the other two cases this cut succeeds and the error comes after it. The Boolean that follows is [the join with the body](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/crease.rs#L3337).

I did not trace why the seams 0° and 90° pass both steps.

## Suggested steps

1. Turn the ring's own seam away from the place where the side cuts it. The seam of the round is free, and 0° and 90° already work.
2. In the cut, treat a loop whose whole height lies within the resolution as an edge, not as a face. The strip then is one edge on the side of the plate.
3. If a case stays unsolved, refuse with the size that fits. An internal error does not tell the user anything.
4. Tests: the table above.

## Done when

- Every cell of the table has the expected volume with a clean full check.
- No seam gives another result than the others.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only foot-past-side
```

## Related

- #275: a chamfer beside a round post depends on the post's seam. Same kind of fault, but a chamfer of the plate's edge and another step.
- #319, #38: rounds of a foot at a place where the strip beside it runs to zero in a sharp tip.
- Two texts from the same search are close: foot rounds of two posts that touch each other with both seams at the contact, and the round that just touches the side (e = 0), where the body builds and the display mesh fails.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

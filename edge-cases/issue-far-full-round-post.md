Rounding a post's rim with the post's own radius fails when the post is turned and far from the origin

## What happens

Rounding the top rim of a post with the post's own radius turns its end into half a ball. scx has a closed form for that and it works, also turned, mirrored, very small and very large, and along the axes up to 1e6 mm away. But if the post is both turned in space and 1e5 mm or more from the origin, the same round is refused with `StandsStill`.

## Smallest example (mm)

- Post: radius 5, height 10, foot centre at (1e5, −0.7e5, 0.3e5), axis (0, −5/13, 12/13).
- Round the top rim with r = 5.

## Expected

A half ball on a post of height 5: 125π + 2/3 · 125π = **654.498469498 mm³**.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| placement | result |
|---|---|
| at the origin, turned or not, all seams | right |
| along the axes, 1e3 to 1e6 mm away | right |
| turned, 1e3 and 1e4 mm away | right |
| **turned, 1e5 mm away, seams 0°, 37°, 90°, 180°** | refused: `Plan(Trace { cause: StandsStill { .. } })` |
| **turned, 1e6 mm away** | the same |

## Where

The refusal comes from the [step before the march](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/trace.rs#L7658-L7669): a ball as wide as the face it rolls in stands still, so it cannot be traced and must be built by the closed form ([`closed/still.rs`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/closed/still.rs)). The comment there says that the refusal is meant for balls "that the closed form did not build". So the closed form declined. I did not trace which of its tests does; since only turned and far posts fail, the likely one is a test that the post's axis stands square on its top, or runs through the ball's centre, to a limit below the rounding of coordinates of 1e5 mm (about 1.5e-11 mm).

## Suggested steps

1. Find the test in `closed/still.rs` that declines the example.
2. Give it the rounding of the stored coordinates as a floor, as other places already do (for example row PF5303 for traces).
3. Add the placements of the table to the tests.

## Done when

- All rows give 654.498469498 with a clean full check.
- A ball that really is not as wide as the post (radius 4.9999) keeps its present result.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a6_across -- --only post-dome
```

## Related

Row PF3263 introduced `StandsStill`. I found no issue on a full round far from the origin.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

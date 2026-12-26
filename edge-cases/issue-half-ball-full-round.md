Rounding the rim of a half ball with half its radius is refused, although a whole ball is the answer

## What happens

Round the flat rim of a half ball. With half the ball's radius, the rolling ball just touches the middle of the flat and the top of the dome at the same time, so it cannot roll at all: it stands still in one place. What is left of the body is that ball itself. scx refuses, with an error that reads like a numerical failure. For a radius that is 0.0001 smaller it builds the right body.

## Smallest example (mm)

- Half ball: radius 10 over the plane z = 0.
- Round the rim (circle of radius 10) with r = 5.

## Expected

The ball of radius 5 about (0, 0, 5): 4/3 · 125π = **523.598775598 mm³**. A clear refusal would also do: "at this radius nothing of the body's faces is left", with the size that fits.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| r | result |
|---|---|
| 1 | right, 2078.830062016 |
| 4.9999 | right |
| **5** | refused as unsupported: `Plan(Trace { cause: Station { cause: Undecided { residual: about 1e-7 } } })`, with the ball's axis along z, x, y or a diagonal |

## Where

The round is traced from station to station; at each one the ball's two touching points are found and then [proved](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-surface/src/blend/station.rs#L2564). The ball's centre lies where the dome moved in by 5 (a ball of radius 5) meets the flat moved up by 5. These two touch in the single point (0, 0, 5). Every station has the same centre there, the equations have no single solution, and the proof cannot succeed.

## Suggested steps

1. Before the march, recognise a dome and a flat (and a dome in a dome) for which the two moved faces touch in one point.
2. Answer with the ball as the whole body, if the dome and the flat are the body's only faces.
3. Otherwise refuse with the largest size that fits, just below 5, in place of `Undecided`.

## Done when

- r = 5 gives 523.598775598 as one closed ball, or a refusal that names the fitting size.
- r = 4.9999 keeps its result.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only half-ball
```

## Related

#610 meets the same place: a rounding between two faces is at its limit when the ball only just fits. Row PF3263 (`StandsStill`) covers a ball as wide as one face; here it is as wide as neither.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

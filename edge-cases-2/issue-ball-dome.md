The full check calls a spherical dome faulty once it is almost a whole ball

## What happens

Put a spherical dome on the end of a rod, higher and higher. The more it exceeds half a ball, the more it looks like a knob on a stick. The bodies are all right, but from a certain height on the full check reports a fault in the dome's face (`SurfaceFlaw`, `Folds`: the surface doubles back on itself). On a rod of radius 5 a dome 40 high is clean and one 45 high is not.

## Smallest example (mm)

- Rod of radius 5, 10 high.
- `dome` on its top with `Profile::Spherical`, 45 high. That is a ball of radius 22.8 on the rod.
- `check` with `Scope::Full`.

## Expected

A clean check. The volume is 250π + π · 45 · (3 · 25 + 45²) / 6 = 50265.482457 mm³, and scx measures that.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

| dome on a rod R5 | radius of the ball | volume | full check |
|---|---:|---|---|
| 5 high | 5.00 | right | clean |
| 20 high | 10.63 | right | clean |
| 40 high | 20.31 | right | clean |
| **45 high** | 22.78 | right | 1 finding, `SurfaceFlaw` `Folds` |
| 50 high | 25.25 | right | 1 finding |
| 100 high | 50.13 | right | 1 finding |

The contract is proved and the mesh works in every row.

## Where

[`spherical_meridian`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-local/src/dome/cap.rs#L47) makes the profile of the dome, from the rim to the top, as one rational curve of degree 2, however long the arc is. Close to half a circle its middle control point runs far away: for the dome 50 high it lies 252 mm from the axis. The check [reports a fold](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-surface/src/health.rs#L18) where a line of control points turns back by more than 170°. In the corner rows of the net the turn is about 169.8° at 40 high and 171.0° at 45 high, which is where the finding starts.

## Suggested steps

1. Cut the profile into pieces of at most a quarter circle. Then no control point is farther from the axis than about 1.42 times the ball's radius.
2. Or make the spherical dome on a round face a face on a sphere. It is one exactly, and every later step (rounds, cuts, measuring) then sees a ball instead of a spline.
3. Tests: the table above. For 100 high also a cut through the ball and a round at its foot.

## Done when

- Every row of the table is clean and keeps its volume.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- high-dome
```

## Related

I found no issue about this. #63 and #291 use domes that are lower than half a ball.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

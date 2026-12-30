A smooth round of a given middle radius is refused beside a round wall though the radius is reachable

## What happens

`Fullness::MiddleRadius` asks for a smooth section whose radius of curvature at its middle is a given length. Between two flat walls it works. Where a wall is round and bulges towards the ball, every radius is refused with `section_middle_radius_unreachable`, also those a section can have.

## Example

Two cylinders of radius 15, 30 high, their axes 28 apart, united. One of the two upright edges between them, rounded with `blend`, a radius of 10 and `SmoothOrder::G2`:

| Fullness | Middle radius of that section (mm) | Result on 0.6.0 |
|---|---:|---|
| `EqualArea` | not asked | built, 662.526 mm³ added |
| `Unimodal` | not asked | built, 488.811 mm³ added |
| `MiddleRadius(14)`, `MiddleRadius(15)` | below the least one, 15.34 | refused, right |
| `MiddleRadius(16)` | reachable | refused, `section_middle_radius_unreachable` |
| `MiddleRadius(20)` | reachable | refused, `section_middle_radius_unreachable` |
| `MiddleRadius(25)` | reachable | refused, `section_middle_radius_unreachable` |

## Why

`middle_weight` in `crates/scx-surface/src/blend/section.rs` looks for the weight. It takes the middle radius to fall as the weight grows, starts at the top (`MIDDLE_TOP`, 1 - 1e-9) and gives up if the radius there is larger than the one asked for.

That holds between flat walls, where the section shrinks into the corner. A section that takes the curvature of a round wall doesn't: its middle radius falls to a least value and grows without bound after that. Worked out from the definition of the section, apart from the kernel, for the example:

| Weight | -1 | 0 | 0.3 | 0.5 | 0.7 | 0.8 | 0.9 | 0.95 | 0.99 | 0.999 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Middle radius (mm) | 37.72 | 22.98 | 18.98 | 16.69 | 15.34 | 15.85 | 20.21 | 31.02 | 122.3 | 1155 |

So the first look at the top always finds a radius that is too large.

## What I would expect

The section on the falling side, so the one with the smaller weight, for every radius above the least one. Below the least one the refusal is right and could name the least radius. Between flat walls nothing changes.

It needs the least radius first. One way is to go up from the bottom as now and stop at the first weight whose radius is below the one asked for, or at the least radius.

Seen on 0.6.0 (`623d5272bd`). The same function serves `blend_between`, where [the other sections](https://github.com/tangency-labs/scx/issues/610) are being added.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

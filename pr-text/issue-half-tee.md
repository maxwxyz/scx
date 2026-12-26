# scx-blend: a round of varying radius on the open edge of two crossing cylinders is refused at its end, where a constant one builds

Tested at ab25196efe (main). First version, the cause is not finished.

## What happens

Take the half of a tee: a large cylinder, a small one out of it at a right angle, both cut by the plane through their axes. Round the edge between the two walls.

With a constant radius of 1 or of 3 it builds. With a radius from 1 to 1.0001 it is refused:

> the rail along the edge passes over its side edge on the end face, an edge of the other convexity, and the round would run on past that face: a radius below 9.9999e-1 mm fits

The refusal is wrong. A constant radius of 3 fits, so 1 at this end fits too. The edge meets the end face at a right angle, and both rails end on that face at any of these radii.

## Measured

Circle section, `LawRound::RollingBall`. Radius of the round 0.5, then 0.5 to 0.55 and 0.55 to 0.5, once linear and once level at both ends. All four varying rounds of a body end the same way.

| Large, small radius | Constant | Half tee, varying | Half bore, varying |
|---|---|---|---|
| 10, 3 | built | `OverflowsSideEdge` | `RunOut` |
| 10, 4 | built | built | built |
| 10, 5 | built | built | built |
| 10, 6 | built | `OverflowsSideEdge` | `RunOut` |
| 10, 8 | built | `OverflowsSideEdge` | `RunOut` |
| 12, 3.6 | built | `FoldUndecided` and `Rail` | not tried |
| 15, 4.5 | built | `OverflowsSideEdge` | not tried |
| 20, 5.9 | built | `OverflowsSideEdge` | not tried |
| 20, 6 | built | `OverflowsSideEdge` | `RunOut` |
| 20, 6.1 | built | `Rail` | not tried |
| 20, 8 | built | built | built |
| 20, 10 | built | `OverflowsSideEdge` | `RunOut` |
| 20, 12 | built | `OverflowsSideEdge` | `RunOut` |
| 20, 16 | built | `OverflowsSideEdge` | `RunOut` |
| 30, 9 | built | `OverflowsSideEdge` | not tried |
| 40, 12 | built | `OverflowsSideEdge` | not tried |

So 3 of 16 half tees and 3 of 10 half bores build. "Built" means that `scx_check::check` with `Scope::Full` is clean.

At 20, 6 I also tried 1 to 1.0001, 1 to 1.1, 1 to 2, 1 to 3 and 3 to 1, and `LawRound::CrossSection`. All are refused in the same way.

## Where, as far as known

With 10, 3 and a radius of 0.5 to 0.55 the end of the edge lies at the parameter 9.4801. The trace of the rails stops at 9.5086, which is 0.033 mm short of the end face, still on the walls (`TraceEnd::RunsOut`).

`search` in `crates/scx-blend/src/runout.rs` takes for granted that a trace that ran out went past the vertex. It then looks for the crossing with the side edge from the other end of the rail up to 9.5086. The crossing is just behind that, so it finds none (`Missed::NoCrossing`). `missed_end` in `crates/scx-blend/src/geom.rs` turns that into the refusal. The radius it names comes from `past_side::overflow`: the round's own radius less the resolution.

Why the trace stops short is not known yet.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

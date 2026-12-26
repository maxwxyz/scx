# scx-blend: a round of varying radius on the open edge of two crossing cylinders is refused at its end, where a constant one builds

Tested at ab25196efe (main).

## What happens

Take the half of a tee: a large cylinder, a small one out of it at a right angle, both cut by the plane through their axes. Round the edge between the two walls.

With a constant radius of 1 or of 3 it builds. With a radius from 1 to 1.0001 it is refused:

> the rail along the edge passes over its side edge on the end face, an edge of the other convexity, and the round would run on past that face: a radius below 9.9999e-1 mm fits

The refusal is wrong. A constant radius of 3 fits, so 1 at this end fits too. With a radius from 3 to 1 the same end is refused with "below 2.99999". The edge meets the end face at a right angle, and both rails end on that face at any of these radii.

## Measured

Circle section, `LawRound::RollingBall`. Radius of the round 0.5, then 0.5 to 0.55 and 0.55 to 0.5, once linear and once level at both ends. All four varying rounds of a body end the same way.

| Large, small radius | Constant | Half tee, varying | Half bore, varying | Knot off the edge's end |
|---|---|---|---|---|
| 10, 3 | built | `OverflowsSideEdge` | `RunOut` | 5.2e-14 |
| 10, 4 | built | built | built | 0 |
| 10, 5 | built | built | built | 0 |
| 10, 6 | built | `OverflowsSideEdge` | `RunOut` | 7.2e-13 |
| 10, 8 | built | `OverflowsSideEdge` | `RunOut` | -7.1e-13 |
| 12, 3.6 | built | `FoldUndecided` | not tried | 1.8e-15 |
| 15, 4.5 | built | `OverflowsSideEdge` | not tried | 3.5e-13 |
| 20, 5.9 | built | `OverflowsSideEdge` | not tried | -7.0e-13 |
| 20, 6 | built | `OverflowsSideEdge` | `RunOut` | -2.1e-14 |
| 20, 6.1 | built | `Rail` | not tried | 6.9e-13 |
| 20, 8 | built | built | built | 0 |
| 20, 10 | built | `OverflowsSideEdge` | `RunOut` | -6.4e-13 |
| 20, 12 | built | `OverflowsSideEdge` | `RunOut` | 5.7e-14 |
| 20, 16 | built | `OverflowsSideEdge` | `RunOut` | -1.6e-12 |
| 30, 9 | built | `OverflowsSideEdge` | not tried | -2.6e-12 |
| 40, 12 | built | `OverflowsSideEdge` | not tried | -2.9e-12 |

So 3 of 16 half tees and 3 of 10 half bores build. "Built" means that `scx_check::check` with `Scope::Full` is clean.

At 20, 6 I also tried 1 to 1.0001, 1 to 1.1, 1 to 2, 1 to 3 and 3 to 1, and `LawRound::CrossSection`. All are refused in the same way.

## Example

A cylinder of radius 10 along z, one of radius 3 out of it along x, joined, and the half at `y > 0` kept. The edge between the walls, with a radius of 0.5 at one end and 0.55 at the other:

```rust
let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
let radii = [0.5, 0.5, 0.55, 0.55].map(Length::from_mm);
let law = EdgeLaw::bspline(Measure::Radius, LawRound::RollingBall, 3, &knots, &radii, from)?;
let ask = BlendAsk { edges: vec![edge], size: Size::Law(Arc::new(law)), section: Section::Circle };
blend(&half, &[ask], &mut cx)?; // OverflowsSideEdge { fits: 0.49999, .. }
```

## Cause

The curve of the edge has a knot at the lower end of the edge, but for a rounding: the last column gives how far off it lies in the parameter of the half tee. The round builds exactly where it lies on the end.

1. A law reads the edge by its length, from a table (`ArcLengthMap` in `crates/scx-surface/src/blend/arc_length.rs`). The table has a node at every knot and at both ends of the edge. So it gets a piece of its own between the knot and the end. The rounding of its lengths is divided by its width once for every derivative, and the derivatives there are past any bound.
2. The last step of the trace takes in that piece. No series of the rails is enclosed over it (`RailError::NoSeries`). A constant radius reads no table, so it builds.
3. With 20, 6.1 this refusal is the answer as it is. In the bodies I traced (10, 3 and 20, 16 and 30, 9 and 40, 12) the step ends a rounding past the end of the edge. There `march_on` in `crates/scx-blend/src/trace.rs` reads any refused step as the rails running out. With 10, 3 they stop 0.033 mm short of the end face.
4. `search` in `crates/scx-blend/src/runout.rs` takes for granted that rails which ran out went past the vertex. It finds no crossing with the side edge (`Missed::NoCrossing`), and `missed_end` in `crates/scx-blend/src/geom.rs` names a radius that has nothing to do with it.

## Correction

A knot whose length to an end of the edge is proved within what the table is held to anyway (`TABLE_FIT` of the length) is that end. Then there is no piece between the two.

With it all 16 half tees and 10 half bores of the table build with every law, and each checks clean. The law from the other end gives the same volume to the six decimals I printed, and the volumes of the bodies that built before are the same. At 20, 6 the radii 1 to 1.0001, 1 to 1.1 and 1 to 2 build too, and 1 to 3 and 3 to 1 where the law is level at its ends. The linear law from 1 to 3 is now refused with `RibNeedsGeneral`, which I have not looked into.

Not touched: the way from a refused last step to a refusal that names a radius (3 and 4). It can still name a wrong radius where a step fails near an end for another reason.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

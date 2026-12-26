The full check calls long, slim ellipses and flat domes faulty, although they are far above the resolution

## What happens

Extrude an ellipse 100 mm long and 0.95 mm wide (semi-axes), or put a flat dome of 0.4 mm on a rod of radius 50. The solid is right, its volume is right to nine digits, the contract is proved and the mesh works. But the full check reports a fault, `CurveShape` with the test `Radius`: the curve is tighter somewhere than the check allows. A slightly fatter ellipse or a slightly higher dome is clean.

The curves are exact ellipses. The tightest place of the example has a radius of 0.009 mm, 900 times the resolution.

## Smallest example (mm)

- Ellipse with the semi-axes 100 and 0.95, drawn as two ellipse arcs, extruded by 5.
- `check` with `Scope::Full`.

## Expected

A clean check. The volume is 5 · π · 100 · 0.95 = 1492.256510 mm³.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

| shape | tightest radius | volume | full check |
|---|---:|---|---|
| ellipse 100 x 1.05, 5 high | 0.01103 | right | clean |
| **ellipse 100 x 0.95** | 0.00903 | right | 4 findings, `CurveShape` `Radius` |
| ellipse 100 x 0.5 | 0.00250 | right | 4 findings |
| ellipse 100 x 0.1 | 0.00010 | right | 4 findings |
| ellipse 10 x 0.11 | 0.00121 | right | clean |
| ellipse 10 x 0.09 | 0.00081 | right | 4 findings |
| ellipse 1000 x 11 | 0.12100 | right | clean |
| **ellipse 1000 x 9** | 0.08100 | right | 4 findings |
| rod R5 with an elliptical dome 0.06 high | 0.00072 | right | clean |
| rod R5, dome 0.04 high | 0.00032 | right | 1 finding |
| rod R50, dome 0.6 high | 0.00720 | right | clean |
| **rod R50, dome 0.4 high** | 0.00320 | right | 1 finding |

A radius of 0.0012 mm is clean on the ellipse of 10 mm and one of 0.081 mm is a fault on the ellipse of 1000 mm.

## Where

[`bounded_radius_tol`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-curve/src/shape_check.rs#L164) asks for a smallest radius of a ten-thousandth of the curve's size. The resolution plays no part in it. An ellipse stays above that while its short axis is at least about a hundredth of the long one, and so does the dome.

This is on purpose: the rule is the one of solidcore's `assert_valid` (row PF4510). It finds kinks and folds in fitted curves, whose control points are all it can go by. An ellipse is no fitted curve. Its tightest radius is known, `b² / a`, and it has no kink however slim it is.

## Suggested steps

1. Decide whether a curve that is tight but regular should be a fault at all. If the rule is to stay as it is for fitted curves, the next steps are enough for the shapes above.
2. For an ellipse, read the smallest radius in closed form and compare it with the resolution, not with the size.
3. The dome's profile is a rational curve of degree 2 with one span. Such a curve is an arc of an ellipse, a parabola or a hyperbola, so the same reading holds.
4. If a mere hint is wanted for tight curves, report it as one, so that `is_clean` stays true for a sound body.
5. Tests: the table above, and an ellipse whose tightest radius is below the resolution, which should still be found.

## Done when

- Every row of the table is clean.
- The fitted curves with a kink in the existing tests are found as before.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- tight-curve
```

## Related

I found no issue about this rule. The outline with a small loop (separate issue) gets the same finding, but for that one a fault is right.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

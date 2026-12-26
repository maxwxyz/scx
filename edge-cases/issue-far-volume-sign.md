Bodies with a tangent contact lose their proof, and sometimes their mesh, when they stand 10 m or more from the origin

## What happens

Take a drum with a cross bore that just touches the drum's wall from inside, or a ball and a cylinder that touch from inside. scx builds both far from the origin with the right volume. But 10 to 100 m away (1e4 to 1e5 mm) what comes after fails: the display mesh of the drum is refused, or the check cannot decide whether the body's volume is positive, although it is 26614 or 1206 mm³. Without a tangent contact, the same operations at the same places pass.

## Smallest example (mm)

- Drum: radius 15, height 40, axis along z, centre at (1e5, −0.7e5, 0.3e5).
- Bar: radius 5, along x, 10 beside the drum's centre line, so that it touches the drum's wall from inside.
- Drum minus bar.

## Expected

9000π less the bar's part inside the drum, ∫ 2√(225 − y²) · 2√(25 − (y − 10)²) dy from 5 to 15: **26613.962239732 mm³**, one closed body, wherever it stands.

At 1e5 mm a double resolves 1.5e-11 mm. The body is about 40 mm across. So a volume off by more than about 1e-6 mm³ is not to be expected if it is computed about a point near the body.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| body | place | volume | what fails |
|---|---|---|---|
| drum less bar | up to 1e3 mm | right | nothing |
| drum less bar | **1e4 mm** | right | mesh: `Defect(Crossing { face: 0 })` |
| drum less bar | **1e5, 1e6 mm** | right | contract: `Mass(Unsupported(SignUndecided))` |
| drum less bar, turned in space | 1e3, 1e4 mm | right | nothing |
| drum less bar, turned in space | **1e5 mm** with seams 0°, 37°, 90°, 180°, **1e6 mm** with seam 0° | right | full check: `FacesCross { why: Ceiling }`, undecided |
| ball R10 and cylinder R5 through its centre line, common part | up to 1e4 mm | right, 1205.506213504 | nothing |
| the same | **1e5, 1e6 mm** | right | contract: `Mass(Unsupported(SignUndecided))` |

"Contract" is `scx_check::contract`, the test every operation's result must pass. It asks [`volume_sign`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-mass/src/enclose.rs#L3587) for the proved sign of each shell's volume.

## Where

[`volume_sign`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-mass/src/enclose.rs#L3498) encloses the volume between two bounds and refuses if zero lies between them. [Its notes](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-mass/src/enclose.rs#L38-L42) name a second reason: "a sign the corners' caps alone leave open is refused as soon as the cells show it". A corner's cap is the uncertainty at a vertex that does not lie exactly on its faces. I did not measure which of the two applies here. Both cases have a vertex at the tangent contact, where two curves cross at a small angle, and both work without it, so the caps are the first suspect.

The mesh and the full check fail at the same contact but in other crates. If their causes prove to be separate, they should get issues of their own.

## Suggested steps

1. Print the caps and the bounds for the drum at 1e3 and at 1e5.
2. If the caps grow with the distance: compute them from differences to a point near the body.
3. Then look at the drum's mesh at 1e4 mm: two chords beside the contact cross each other.

## Done when

- All rows pass at 1e3, 1e4 and 1e5 mm.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a6_across -- --only bar-in-drum
```

```bash
cargo run --release --bin a6_across -- --only viviani-far
```

## Related

#50 asks for the ball and the cylinder 1e5 mm from the origin. With that issue's sizes (R 0.1 and 0.05) the body builds; this issue is about the proof afterwards. The turned ball and cylinder fail earlier (separate issue). Row MA3 (72 §14.18) treats rounding far from the origin for tight accuracies of the volume.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

Ball and cylinder that touch from inside: the common part builds along the axes but is refused once the pair is turned

## What happens

A cylinder of half the ball's radius that passes through the ball's centre touches the ball from inside in one point, where the cut curve crosses itself (Viviani's curve). scx knows a closed form for this pair and builds it, as long as the cylinder stands along a coordinate axis. Turn both bodies together by any angle and the same operation is refused as "not supported". The shape is the same, only its placement changed.

## Smallest example (mm)

- Ball: radius 10, centre (0, 0, 0).
- Cylinder: radius 5, length 30, its axis through (5, 0, 0) along z.
- Turn both by 0.1 rad about the axis (1, 2, 2)/3, then take the common part.

## Expected

(2π/3 − 8/9) · 10³ = **1205.506213504 mm³**, whatever the placement: three faces, closed.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| placement | seams 0°, 37°, 90°, 180° |
|---|---|
| along the axes | right |
| along the axes, moved 1e5 and 1e6 mm away | volume right, but the check of the body cannot decide its sign (separate issue on places far away) |
| turned about (1, 2, 2) by 0.1, 0.2, 0.3, 0.5, 0.7, 1.0, 1.5, 2.0 | refused |
| turned so that x → (0.8, 0.6·12/13, 0.6·5/13) | refused at all four seams |
| the same, moved 1e3, 1e4, 1e5, 1e6 mm | refused |

It makes no difference whether the bodies are built in the turned frame or built straight and turned afterwards. The error is always

```text
Unsupported(SsiPair { kinds: [Sphere, Cylinder], cause: Unresolved { at: ... } })
```

Setting `Proofs::Sample` does not change it.

## Where

[`analytic/nodal.rs`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-ssi/src/analytic/nodal.rs#L56-L63) decides exactly, on the input numbers, whether the pair belongs to the class: the squared distance of the axis from the ball's centre must equal (R − r)² to the last bit. The notes say so: "An input off the class by any rounding falls through to the next closed form or the general path". After a turn the centre and the axis are rounded, so the test fails by about 1e-15, and the general path cannot trace through the point where the curve crosses itself. The decision row CO6b lists this as an accepted limit ("exact classes only (rotated near-class pairs ... still General)") and names "certified near-class test" as open.

For the cylinder pair of the same class there is already such a test: [`near_tee`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-ssi/src/analytic/nodal.rs#L692).

## Suggested steps

1. Add a near test for ball and cylinder like `near_tee`: if the axis is off its exact distance by no more than a small share of the tolerance, take the closed form of the nearest exact pair and record how far off it is.
2. Refuse to snap when the offset is larger than that. Off the exact position the curve really is one loop or two.
3. Add the eight turns of the table and the four seams to the tests.

## Done when

- All placements in the table give 1205.506213504 with three faces and a clean full check.
- Pairs that miss the touch by 2e-5 mm keep their present results (`sc_d8_cases.rs`, `issue_31831_viviani_*`).

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a6_across -- --only viviani-turned
```

## Related

#50 asks for the same pair 1e5 mm from the origin, along the axes; it builds at the tested commit with that issue's own numbers. The turned pair is not covered there. Decision row CO6b in [docs/04](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/docs/04-decisions.md?plain=1#L627).

🤖 Generated with [Claude Code](https://claude.com/claude-code)

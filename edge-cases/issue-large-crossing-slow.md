Intersecting a large ball with a large cylinder that touches it from inside takes 15 s, small ones take a fraction of a second

## What happens

A ball and a cylinder of half its radius that touch from inside have a cut curve in the shape of an eight. For a ball of 10 mm scx needs about 0.2 s, for one of 10 m about 5 s and for one of 100 m about 15 s. The full check of the result takes as long again. The shape is the same each time, only the size differs. In the mode with sampled proofs the largest one is built in 0.2 s.

## Smallest example (mm)

- Ball: radius 100000, centre at the origin.
- Cylinder: radius 50000, length 300000, axis through (50000, 0, 0) along z.
- Common part, with the default resolution of 0.00001 mm.

## Expected

(2π/3 − 8/9) · (10⁵)³ = 1.205506213504e15 mm³ in about the same time as the small one, or an early refusal that says the size and the resolution do not go together.

A size of 1e5 mm and a resolution of 1e-5 mm are ten orders of magnitude apart, while a double carries almost sixteen. So the result can be represented.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| ball radius (mm) | operation, exact proofs | operation, sampled proofs | full check, exact proofs |
|---|---:|---:|---:|
| 0.01 | 0.03 s | 0.01 s | 0.03 s |
| 0.1 | 0.05 s | 0.01 s | 0.05 s |
| 10 | 0.19 s | not measured | 0.17 s |
| 1,000 | 2.0 s | 1.2 s | 1.5 s |
| 10,000 | 4.7 s | 0.5 s | 5.1 s |
| **100,000** | **15.5 s** | 0.2 s | **18.7 s** |

The volume is right in every row. The times are from a cloud machine with 4 cores, one run each.

## Where

I sampled the running program's stack in the large case. The time goes into [`spline_pcurve`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-surface/src/fit_pcurve.rs#L534), called while the cut curve is written onto the two faces (`imprint`). It fits the curve as a spline in the face's coordinates to a fixed distance in millimetres and adds knots until every span is proved within it. With the size, the asked relative accuracy goes from 1e-6 to 1e-10, so the fit needs many more knots, and each round proves all spans again.

## Suggested steps

1. Prove only the spans that changed since the round before.
2. Cut the spans by the known order of the fit instead of one knot a round, so that the number of rounds stays small. (After 64 rounds it already cuts every span that is off.)
3. For curves of closed form, as here, keep the exact pcurve and do not fit.
4. Test: the table above with a time limit.

## Done when

- The largest ball is built and checked within a few seconds, or refused early with a reason.
- Volumes and faces of the smaller ones do not change.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a6_across -- --only viviani-times
```

## Related

#50 has the same pair, very small and far from the origin; it builds at this commit in well under a second. #270 is about the speed of another touching pair.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

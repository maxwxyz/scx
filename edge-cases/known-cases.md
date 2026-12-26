# Known issues run again with their own numbers

These cases come from existing issues in tangency-labs/scx. They were run at `27c3cbc4105f4d35e2866502f93cf80ac48e3be8` with `known.rs` (results in [results/known.tsv](results/known.tsv)). They are not new findings. Most of the issues say "has not been run on scx", so the results may help there.

| Issue | Case | Result | Note |
|---|---|---|---|
| #10 | r 0.01 and r 1 | **builds** | 2718.554488734 and 2735.873025674, the issue's own formula |
| #38 | boss off the disc's centre by 4, 4.9, 4.99, foot round r 1 | **builds** | 3698.414469057, 3697.842453607, 3697.590044540 |
| #38 | the same, off by exactly 5 (touching the rim) | refused: `Unrolled { why: Concave }` | the issue accepts a typed refusal, but asks for the radius that fits; it is not named |
| #41 | two foot rounds that just touch, r 1.5 | **builds** | 5379.224205450. With both seams at the contact it fails, see [issue-touching-foot-rounds.md](issue-touching-foot-rounds.md) |
| #41 | two foot rounds that cross, r 2 | **still fails**: `TooLarge { fits: 1.5 }` | expected 5400.841734 |
| #50 | ball and cylinder, at the origin and 1e5 mm away | **builds** | right volume; the turned pair fails, see [issue-viviani-turned.md](issue-viviani-turned.md) |
| #60 | bent bar whose legs share a wall of no thickness | **fails in scx too** | sweep, cut and common have the right volumes (11426.548245744 and 588573.451754256), but the bodies are broken: the full check finds `VerticesWithinCoincidence` |
| #75 | loft of 500, 5 faces | **builds** | right |
| #100 | cross hole in a pin, r 0.08, 0.1, 0.15, 0.18, 0.2, the pin's seam at 0° and 90° | **builds**, all ten | equal to the volumes in the issue within 1e-4, the same for both seams |
| #309 | first body | builds | 914.469988671 |
| #309 | join and common part | **fails in scx too**: `Defect(Build)` | expected 920.003999950 and 908.935978050 |
| #318 | grown by 1 with R 0.8 and 1.0 | **builds** | 14608 |
| #318 | the same with R 1.2 | **builds** | 14608.188849616 |

So #10, #50, #75, #100 and #318 could be closed or marked as passing once a maintainer confirms the numbers. #60, #309 and the crossing case of #41 are confirmed on scx.

#290 was read but not run.

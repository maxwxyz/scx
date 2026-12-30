A shell of a leaning, rounded and chamfered end is refused where a part of the chamfer has no room inside

A shell is refused when its wall is thick enough to take away a part of the chamfer at a leaning end that is also rounded. The same bar with a square end builds at every one of these walls.

## Shape

- Extrude the outline (0, -12), (39, -12), (41, 12), (0, 12) by 10 in z. The end leans by 2: the bar is 39 long at y = -12 and 41 long at y = 12.
- Round the top edge of the leaning end with radius 3.
- Chamfer the top edge at y = -12 by 0.6, with the edges that go on from it: over the end of the round and down the upright corner of the bar.
- Shell it with the bottom face (z = 0) open.

The other leans use 40 - lean / 2 and 40 + lean / 2 for the two lengths.

## What happens

Measured on `main` at 9d933c0baf:

| Leans | Wall | Result | Expected volume |
|---|---|---|---|
| 0 | 1.03 | builds, 2096.546721 | |
| 0 | 1.5 | builds, 2950.574259 | |
| 0 | 2 | builds, 3789.226359 | |
| 2 | 1 | builds, 2040.618426 | 2040.618427 |
| 2 | 1.03 | `EdgeVanishes` on edge 16, faces 0 and 7 | |
| 2 | 1.5 | `Delete(Surface)` on face 8 | 2951.559860 |
| 2 | 2 | `Delete(Surface)` on face 8 | 3790.372799 |
| 1 | 1.5 | `Delete(Surface)` on face 8 | 2950.865175 |
| 1 | 2 | `Delete(Surface)` on face 8 | 3789.557537 |
| -1 | 1 | `Delete(Surface)` on face 8 | |
| -1 | 1.5 | `Delete(Surface)` on face 10 | 2950.688173 |
| -1 | 2 | `Delete(Surface)` on face 10 | 3789.380536 |
| -2 | 1 | `Delete(Surface)` on face 8 | |
| -2 | 1.5 | `Delete(Surface)` on face 10 | 2951.205850 |
| -2 | 2 | `Delete(Surface)` on face 10 | 3790.018790 |

`Delete(Surface)` stands for `Local(Unsupported(Delete(Surface { face })))`, `EdgeVanishes` for `Unsupported(TopologyChanges { faces, cause: Some(Gap(EdgeVanishes { edge })) })`.

## Where the limits come from

A chamfer with the leg `d` on two planes at the angle `θ` has nothing left inside once the wall reaches

`w = d cos(θ/2) / (1/sin(θ/2) - 1)`

Along the top `θ` is 90°, so the limit is 1.0243. Down the upright corner `θ` depends on the lean:

| Leans | Along the top | Down the upright corner |
|---|---|---|
| 2 | 1.0243 | 1.1319 |
| 1 | 1.0243 | 1.0769 |
| -1 | 1.0243 | 0.9739 |
| -2 | 1.0243 | 0.9259 |

At a square end all parts of the chamfer go at the same wall. At a leaning end one goes before the other, and between the two limits the part over the round ends somewhere along the round. The refusals of the table start where the first part goes. They also stay where all parts are gone, although the cavity is then simply that of the bar without the chamfer.

## Expected volumes

Above both limits the volume is that of the chamfered body less the cavity of the bar without the chamfer:

`cavity = (24 - 2w) (40 - w s - w) (10 - w) - (1 - π/4) (3 - w)² (24 - 2w) s`, with `s = √(1 + (lean / 24)²)`

The chamfered bodies hold 9544.956697 (lean 2), 9544.984118 (1), 9544.807117 (-1) and 9544.602687 (-2). These come from an integral over the sections, worked out outside the kernel, and the kernel's bodies agree within 2e-6.

I have no expected value for the walls between the two limits.

## Done when

- [ ] Walls of 1.5 and 2 build at the leans 2, 1, -1 and -2 with these volumes, and the full check is clean.
- [ ] Walls between the two limits build too, or are refused with a reason that names the chamfer.
- [ ] The square end keeps its bodies.
- [ ] The mirror image and an outline that starts at another corner give the same.

Found while testing #2996, which is about thin walls on the same shape.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

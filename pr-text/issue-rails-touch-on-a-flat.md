scx-blend: A rim's and a boss's blends that touch in one point of the flat between them give a body with a fault, unless a seam lies there

A bar with a boss on its end, off the axis. The bar's rim and the boss's foot are blended in one call, and their contact circles touch
from inside in one point of the end face. The body is given out without a refusal, but the full check finds a fault in it: one loop
of the end face is not nested in the other. Where the bar's seam makes the rim's blend start or end at that very point, the body is clean.

## Shape (mm)

1. Bar: a cylinder of radius 12 and height 24 on the origin, axis +z.
2. Boss: a cylinder of radius 3 from z = 21 to z = 27, its axis at x = -0.5, united with the bar, its seam at +x.
3. Equal chamfer of 8 on the bar's upper rim, and one of 0.5 on the boss's foot at z = 24, each in an ask of its own.

The rim's contact circle has radius 4 about the origin, the foot's has radius 3.5 about x = -0.5. They touch at (-4, 0, 24).

## Result

Release 0.9.0 (6a39924916), `Prove` and `Sample` alike, on planes and on nets. `scx_check::check` with `Scope::Full`:

| Bar's seam | Rim | Foot | Volume | Check |
| --- | --- | --- | --- | --- |
| 0° | 8 | 0.5 | 9068.076295 | clean |
| 90° | 8 | 0.5 | 9068.076295 | `LoopNotNested { face: FaceId(1), inner: 1, within: None }` |
| 180° | 8 | 0.5 | 9068.076295 | `LoopNotNested { face: FaceId(1), inner: 1, within: None }` |
| 0°, 90°, 180° | 7.99 | 0.5 | 9072.096276 | clean |
| 0°, 90°, 180° | 8 | 0.49 | 9067.975292 | clean |

Rounds of the same sizes do the same: 10061.864926, clean at 0° only.

The same on main 40e3be1075 (release 0.10.0) with the change for #3841 merged in.

## Expected

The body of 0° at every seam, or a refusal by name. The volume is right; what is wrong is the end face, whose two loops touch in a
point where neither has a vertex.

It is the case of two rings that touch one edge from its two faces (PF11409, #3605), here on a face: the two blends have to share one
vertex at the touch wherever their seams lie.

Found while working on #3841.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

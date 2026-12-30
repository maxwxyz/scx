Title: scx-blend: Two crossing rim rounds are refused where the bore's seam lies just past their crossing

A disc with a bore off its centre, both upper rims rounded in one call, the two rounds crossing at the thin wall. With the
bore's seam a little to one side of the place where the rounds cross, `scx_blend::blend` refuses 0.5 and names 0.3 as the
size that fits. With the seam anywhere else the same body builds.

## Shape (mm)

1. Cylinder of radius 15 and height 5 on the origin, axis +z, its seam at 180° (from +x toward +y, the x axis of the frame
   handed to `scx_make::cylinder`).
2. Bore of radius 5 through it, its axis at x = 9.4, its seam at the angle below. The wall is 0.6 at its thinnest.
3. Rounds of 0.5 on the two upper rims, both edges in one ask. Their rails cross at 27.592165° about the bore's axis, and at
   -27.592165°.

## Result

Measured under `Prove` and `Sample` alike on `main` at 54e2907924 with
[#3155](https://github.com/tangency-labs/scx/pull/3155) on top, and again on release 0.6.0 (623d5272bd), which holds #3155, with
[#3423](https://github.com/tangency-labs/scx/pull/3423) merged in. Release 0.6.0 alone was not built for this.

| Bore's seam at | Rounds 0.5 | Chamfers 0.5 |
| --- | --- | --- |
| 27° | 3134.863600 | 3125.995101 |
| 27.5° | `TooLarge { fits: 0.3 }` | 3125.995101 |
| 27.55° | `TooLarge { fits: 0.3 }` | |
| 27.59° | `TooLarge { fits: 0.3 }` | |
| 27.7° | 3134.863600 | 3125.995101 |
| 180° | 3134.863600 | |

The seam at -27.55° is refused as 27.55° is. So is the disc's own seam at some places 3e-6 to 5e-4 rad short of the crossing
(10.118640° about the disc's axis), and under `Prove` alone at 1e-7 and 3e-7 rad, seen on the same disc leaning and far from
the origin. At all these places the seam meets the ridge between the two rounds close to its end. On the other side of
the crossing nothing is refused.

The size is not the reason. The crease trim fails inside with
`Boolean(Defect(Loops { cause: "pcurve_loop_winds" }))`, and the refusal then names the size at which the two rounds no
longer cross.

## Expected

3134.863600 mm³ at every seam. The same value comes from an integration without the kernel: at each depth the area inside the
smaller disc and outside the larger bore, over the depth.

Found while working on #649.

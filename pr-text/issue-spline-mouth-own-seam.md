# scx-blend: the round at the mouth of a hole in a closed spline wall is refused for some positions of the hole's own seam

A post has one closed spline as its wall, and a round hole runs into it across the wall's seam. Rounding the hole's mouth
builds or is refused depending on where the hole's own seam lies. It is the same solid in every row.

**Smallest shape that shows it** (mm)

- The outline is the closed spline through 36 points, one every 10 degrees, at the distance 16 + 2 cos(3a) from the axis, its
  start towards +x. It is one wall, z 0 to 36.
- A hole of radius 5 at z 18, from the axis along +x, 32 long. Its cylinder is made with its seam at the angle given below.
- The hole's mouth rounded by 1.7, all its edges in one ask.

**What SCX gives**

| the hole's own seam points to | radius 5, one side | the same, outline a circle of 16 | radius 6, right through, both mouths |
|---|---|---|---|
| +z (it meets the wall's seam) | builds, 27731.569203 | builds, 27675.373030 | builds, 25496.907837 |
| -z (it meets the wall's seam) | builds, 27731.569203 | builds, 27675.373030 | builds, 25496.907837 |
| -y | builds, 27731.569203 | builds, 27675.373030 | builds, 25496.907837 |
| **+y** | **refused**, `SeamUndecided { face: 5, seam: 5, edge: 5 }` | **refused**, the same | **refused**, `Geom { cause: Net { cause: Span { cause: Weight(-2610.3) } } }` |
| **halfway between +y and +z** | **refused**, `Loop { face: 5 }` | **refused**, the same | **refused**, `Geom { cause: Net { cause: Span { cause: Weight(-2884.8) } } }`, after 80 s |

The bodies that build are clean in the full check.

**Expected**

One volume wherever the hole's seam is. By quadrature, without the kernel: 27731.569212, 27675.373032 and 25496.907825.

**Commit**

main at 54e2907924 (0.5.0), unchanged. The same on 4fe251feac (0.3.0) with the changes for #2829 on top.

**Where to begin**

This is from the results alone, I did not look for the cause. The mouth is cut by the wall's seam above and below and by the
hole's own seam. In the rows on +z and -z the two meet at one vertex. In the other rows the hole's seam ends on the mouth away
from the wall's seam. There +y is refused and -y builds, so the direction the mouth's edge runs in may matter.

**Done when**

- Every row builds with the volumes above in both modes, with a clean full check.

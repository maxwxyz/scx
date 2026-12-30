scx-blend: the round at the mouth of a hole beside the crest of a lobed spline wall is refused for some positions of the hole's seam

**What you do** (mm)

You round the mouth of a hole that sits to one side in a wall made of one closed spline.

- The outline is the closed spline through 36 points, one every 10 degrees, at the distance 16 + 2 cos(3a) from the axis. It is one wall, z 0 to 36.
- A hole of radius 5 at y 7, z 18, from x 0 along +x, 32 long.
- The hole's mouth rounded by 1.7. It is one closed edge.

**What comes out**

It depends on where the hole's own seam points, in degrees from +z toward +y. Under `Prove`:

| the hole's own seam | result |
|---|---|
| 0, 90, 180, 210, 270, 330 | builds, 27979.944198 |
| 15, 30, 45, 135, 150, 165 | refused, `Unrolled { overflow: Off, why: RunsOff }` |

Under `Sample` all twelve build, with 27979.944192 to 27979.944195.

**What you expect**

One volume wherever the hole's seam is. It is the same solid in every row.

**What I tried besides**

- With the hole at y 5.5, 6 and 6.5 it is refused at 45 and 135 too. At y 6.5 it is also refused at 210 and 330, there with `Geom { cause: Net { cause: Joint } }`.
- With the hole at y 2 to 5 it builds.
- The wall's own seam plays no part: it is the same with that seam on the far side of the post.
- Rounds of 0.3 and 1 build, 1.4 and 1.7 are refused.
- On a round post, as a cylinder or as a closed spline, it builds.

**Version**

Main at `54e2907924`, release 0.5.0. The fix for #3391 doesn't change it. I did not look for the cause.

**Done when**

- Every row builds in both modes with one volume and no fault in the full check.

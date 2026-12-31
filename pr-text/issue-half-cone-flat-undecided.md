scx-offset: a turned half cone is hollowed or refused depending on where its seam lies

**What you do** (mm)

You cut a cone in half through its axis and hollow the half with the cut open.

- A cone about +X, radius 5 at x 0, tip at x 12. Its seam is 25 degrees from +Y toward +Z.
- A box over everything above z 0.
- Turn both: X goes to (0.8, 0.6 · 12/13, 0.6 · 5/13), Y to (−0.6, 0.8 · 12/13, 0.8 · 5/13), Z to (0, −5/13, 12/13). It is the turn of #3982.
- Cut the box out of the cone, open the flat face and shell inward by 1 with `Join::Extend` and `Proofs::Prove`.

**What comes out**

`FacesUndecided { a: FaceId(11), b: FaceId(12), why: Precision }`

Face 11 is the opened flat, face 12 the wall of the hollow.

I moved the seam in steps of 5 degrees, and tried 37 degrees as well, so 73 positions. This is with the fix for #3982, which takes away another refusal of the same bodies:

| Place | Wall | Refused |
|---|---|---|
| turned, at the origin | 1 | 14 of 73 |
| turned, at the origin | 1.7 | 15 of 73 |
| turned, 1 off it | 1 | 11 of 73 |
| turned, 1 off it | 1.7 | 15 of 73 |
| turned, 10 to 100,000 off it | 1 or 1.7 | none |
| not turned, 0 to 100,000 off it | 1 or 1.7 | none |

With the seam at 0, 90, 180 or 270 degrees it always builds.

"Off it" is d in the move by (d, −0.7 d, 0.3 d).

**What you expect**

One solid of 50 π (1 − 0.7³) = 103.201319 mm³ for the wall of 1, wherever the seam lies.

**Version**

Main at `40e3be1075`, 0.10.0. The seam at 25 degrees above fails there the same way. I did not look for the cause. The full check's search ends with "cannot cut finer in floating point".

**Done when**

- Every row builds in both modes, with the volume of the formula and nothing left open in the full check.

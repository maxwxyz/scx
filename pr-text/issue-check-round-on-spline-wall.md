scx-check: the full check can't decide a round that touches a lobed spline wall

**What you do** (mm)

You round the mouth of a hole in a wall made of one closed spline, and run the full check on the result.

- The outline is the closed spline through 36 points, one every 10 degrees, at the distance 16 + 2 cos(3a) from the axis, the first point at 30 degrees. It is one wall, z 0 to 36.
- A hole of radius 5 at z 18, from the axis along +x, 32 long, its own seam toward +z.
- The hole's mouth rounded by 1.7.

**What comes out**

The body is right: 27731.569203, by a quadrature of my own 27731.569213. The check finds no fault, but it leaves one point open between the wall and the round:

`SsiRefused { cause: Unresolved { at: (18.0, 0.0, 24.69999), size: 9.9e-6 } }`

The point is on the line where the round touches the wall. I turned the hole's seam in steps of 45 degrees: one such point stays open in all 8 positions, under `Prove` and under `Sample`, each time at another place. In most of them the cause is `Untraced`.

With the wall's first point at 0 degrees it is rarer: under `Sample` it is only open with the hole's seam toward +y and -y. On a round post drawn as a closed spline none was left open.

**What you expect**

The check decides that the two faces only touch along their common edge.

**Version**

Main at `54e2907924`, release 0.5.0. I did not look for the cause.

**Done when**

- The full check of this body leaves nothing open, with the hole's seam in several places.

# scx-blend: Two rounds whose rims overlap by one vertex's reach, both seams at the touch, fail without a name

Found while working on #4103. It is not caused by that change: measured on main 40e3be1075 (release 0.10.0).

## Shape (mm)

1. Bar: a cylinder of radius 12 and height 24 on the origin, axis +z, its seam at 180°.
2. Boss: a cylinder of radius 3 from z = 21 to z = 27, its axis at x = -0.5, united with the bar, its seam at 180°.
3. In one call a round of 8.00002 on the bar's upper rim and one of 0.5 on the boss's foot at z = 24, each in an ask of its own.

The two contact circles overlap by 0.00002 near (-4, 0, 24), and both start there.

## Result

`Finish(Geometry(EdgeEndOffVertex { edge: EdgeId(13), vertex: VertexId(6), gap: 2.0000000001019203e-5, allowed: 2e-5 }))`

The gap is over what is allowed by a rounding only.

| Bar's seam | Boss's seam | Rim | Answer |
|---|---|---|---|
| 180° | 180° | 8.00002 | `Finish(EdgeEndOffVertex)` |
| 180° | 180° | 8.00003 | `BandsCross` |
| 0° | 0° | 8.00002 | builds, clean |

## Expected

The body, as with the seams at 0°, or `BandsCross` with the two edges, as for 8.00003. Nothing wrong is built, only the refusal does not say what is in the way.

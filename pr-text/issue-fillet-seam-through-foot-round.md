Title: scx-blend: A pipe's foot round is refused where the seam of the disc runs through it

`scx_blend::blend` refuses the round at the foot of a pipe when the seam of the disc's cylindrical side runs through that
round and the ball reaches the disc's rounded rims. Turned so that the seam lies elsewhere, the same body is built.

## Shape (mm)

1. Cylinder of radius 50 and height 40 on the origin, axis +z, both rims rounded 6. Its seam stands at the angle below,
   from +x toward +y (the x axis of the frame handed to `scx_make::cylinder`).
2. A cylinder of radius 12 and length 90 from (35, 0, 20) along +y, united with it. It meets the disc's side between about
   20° and 63°.
3. Round the edge where pipe and disc meet: pick the edge at (47, 17.0587, 20) and take its tangent chain, which is one
   edge with the seam at 0° and three with the others.

## Result

Measured on `main` at 4fe251feac5fef47ff1fd9ee47add0c77fb3a4c6:

| Seam at | Round 1 | Round 2 | Round 2.1 |
| --- | --- | --- | --- |
| 0° | 334514.0204 | 334580.7068 | 334589.7295 |
| 30° | 334514.0204 | 334580.7068 | `Plan(Trace { cause: NoCrossing })` |
| 45° | 334514.0204 | `Pinched` | `Plan(Trace { cause: NoCrossing })` |
| 60° | 334514.0204 | 334580.7068 | `Plan(Trace { cause: NoCrossing })` |

The volumes are in mm³, and every body that is built is one closed solid and clean in the full check. The 2 mm round at 45°
is refused as `Pinched { face: FaceId(0), at: (33.65387, 36.97861, 6) }`. That is one of the two points where the ball just
touches a rim, at about 47.7° round the disc. Above 2 mm the ball rolls over the rims' rounds too.

## Expected

The seam is no edge of the shape, so every row should give the volumes of the row at 0°: 334514.0204, 334580.7068 and
334589.7295. They agree with an integration that does not use the kernel (disc in closed form, pipe over its section,
round along the path of the ball's centre).

Found while working on #907, where the housing is hollowed afterwards.

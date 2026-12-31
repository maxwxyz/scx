Title: scx-boolean: A rim's ring less the disc it runs out of is refused (`AfterFoot(Seeds)`) at some seams of the ring

The ring a bore's round takes from the top rim, less the disc whose own rim is already rounded: what is left is the sliver of
the ring that runs out through the thin wall. At some places of the ring's seam it builds with the right volume, at others
it is refused as unsupported. The other three operations on the same two bodies build at every one of these seams.

## Shape (mm)

1. Cylinder of radius 15 and height 5 on the origin, axis +z, its seam at 180° (from +x toward +y).
2. Less a bore of radius 5 through it, its axis at x = 9.9. The bore's seam stands at the angle below.
3. Less the ring that a round of 0.8 takes from the disc's upper rim: the region between the corner (15, 5) and the arc of
   radius 0.8 tangent to the top and to the side, revolved a full turn about the disc's axis, its seam at 180°. This is
   the body `A`.
4. `B` is the ring that a round of 0.2 takes from the bore's upper rim, made the same way about the bore's axis, its seam at
   the angle of the bore's.

`B - A` by `boolean(&b, &a, BooleanOp::Subtract, cx)`.

## Result

On release 0.8.0 (812cd4aa24) with the change for #3604 on top. `Prove` and `Sample` agree.

| Bore's and ring's seam at | `B - A` | `A - B`, `A & B`, `A + B` |
| --- | --- | --- |
| 0°, 90°, 180° | 0.047541599 | 3128.812612939, 0.224544507, 3129.084699044 |
| 30°, 60°, 120°, 150° | refused | the same three |

The refusal is

```
Unsupported(Nurbs { operand: Operand(1), at: Edge(EdgeId(18)), site: AfterFoot(Seeds { operand: Operand(1), face: FaceId(0) }) })
```

(`EdgeId(19)` at 30°). The edge is one of `A`, presumably the traced one where the bore runs through the 0.8 round.

Release 0.6.0 without the change refuses it the same way at the seams tried there, beside 41.9°, where the two rails cross.
With both rounds 0.5 it is refused at some seams as well. With the rings the other way round (the bore's ring cut first, then
the disc's ring less that body) it built at every seam tried.

## Expected

0.047541599 at every seam. Worked out apart from the kernel, the ring is `r^2 (1 - pi/4) 2 pi (5 + r (10 - 3 pi) / (3 (4 - pi)))`
= 0.272086106 for r = 0.2, and less the common part 0.224544507 that is 0.047541599.

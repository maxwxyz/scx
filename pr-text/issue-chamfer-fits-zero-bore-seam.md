Title: scx-blend: Chamfers on a bore and a hole beside it are refused with `fits: 0` at one seam of the bore

Chamfers on the upper rims of a bore and of a small hole beside it, the disc's own rim left sharp. The bore stands 0.1 from
the disc's side, so its chamfer runs out over the disc's rim. The two chamfers together are wider than the wall between the
holes, so a refusal with a size is right. With the bore's seam opposite the thin wall, the size named is 0, and a chamfer as
wide as half the wall is refused as well.

## Shape (mm)

1. Cylinder of radius 15 and height 5 on the origin, axis +z.
2. Bore of radius 5 through it, its axis at x = 9.9, and a hole of radius 1, its axis at x = 3.2. The wall between them is
   0.7 at its thinnest.
3. Equal chamfers on the upper rims of the bore and of the hole, both edges in one ask.

The seams of the disc and of the bore are at the angle below, that of the hole at 180° (from +x toward +y, the x axis of the
frame handed to `scx_make::cylinder`).

## Result

"#3155" is `main` at 54e2907924 with [#3155](https://github.com/tangency-labs/scx/pull/3155) on top, "#3423" is release 0.6.0
(623d5272bd), which holds #3155, with [#3423](https://github.com/tangency-labs/scx/pull/3423) merged in. Release 0.6.0 alone was
not built for this. `Prove` and `Sample` agree.

| Seams at | 0.5, both | 0.35, #3423 | 0.3, #3155 | 0.3, #3423 |
| --- | --- | --- | --- | --- |
| 0° | `TooLarge { fits: 0.35 }` | 3123.552319 | 3124.169635 | 3124.169635 |
| 180° | `TooLarge { fits: 0.0 }` | `Unrolled(Interacts)` | `Unrolled(Interacts)` | 3124.169635 |

## Expected

`fits: 0.35` at 180° too, and 0.35 built there: the two chamfers then touch in one point of the wall between the holes, as
they do with the seams at 0°. 3124.169635065 mm³ for 0.3 is also what an integration without the kernel gives.

The trace of the bore's chamfer starts half round from the bore's seam. At 180° that is over the thin wall, where the disc's
sharp rim ends the flat short of the rail.

Found while working on #649.

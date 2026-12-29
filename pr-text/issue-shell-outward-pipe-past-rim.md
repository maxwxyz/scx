Title: scx-offset: An outward shell is built wrong where the pipe's outer wall reaches the disc's rounded rim

`scx_offset::shell` with an outward wall returns a body that crosses itself, with an empty report, as soon as the thicker
pipe no longer fits on the straight part of the disc's side.

## Shape (mm)

1. Cylinder of radius 50 and height 40 on the origin, axis +z, both rims rounded 6.
2. A cylinder of radius 12 and length 90 from (35, 0, 20) along +y, united with it. No round at its foot.
3. `shell` with the far end of the pipe (y = 90) open, `Join::Extend`, wall outward (a positive wall).

## Result

Measured on `main` at 4fe251feac5fef47ff1fd9ee47add0c77fb3a4c6, exact proofs:

| Wall | Volume (mm³) | Expected (mm³) | Full check |
| --- | --- | --- | --- |
| 1 | 30893.2000 | 30893.2000 | clean |
| 2 | 63151.5797 | 63151.5797 | clean |
| 2.1 | 66452.7242 | 66452.7243 | `LoopsCross` |
| 3 | 96780.9565 | 96781.2034 | `LoopsCross` |
| 4 | 131787.4011 | 131789.9668 | `LoopsCross` |

`shell` returns `Ok` in every row, and its report has no warning. The loops cross on one face of the outer wall, at wall 4
for example at (27.2540, 46.6178, 34) and (42.7460, 32.9967, 34), and at the same places at z = 6.

## Why at 2

The straight part of the disc's side runs from z = 6 to z = 34 and keeps that height when the disc and its rims grow by
the wall. The pipe's outer wall has radius 12 + wall about z = 20. At wall 2 it just touches z = 6 and z = 34, and above
that it should run on over the rims' rounds. The crossings lie at exactly these two heights. It looks as if the outer edge
between pipe and disc is still taken on the disc's side alone, but I have not traced that in the code.

## Expected

The outer wall is the same shape grown by the wall *w*: disc radius 50 + *w* from *z* = -*w* to 40 + *w*, rims 6 + *w*,
pipe radius 12 + *w*, ending at y = 90. Built that way by hand, the kernel gives a clean solid at every wall in the table,
and its volume less that of the housing (334491.3878) is the expected value. An integration that does not use the kernel
gives the same numbers.

If the pipe cannot be taken over the rims, a refusal would be right, not a body that crosses itself.

Found while working on #907.

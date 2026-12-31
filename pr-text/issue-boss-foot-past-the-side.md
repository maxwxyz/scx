scx-blend: A boss's foot wider than its plate is refused beside a second blend, but at one seam

A boss on a plate, its foot chamfered or rounded so wide that the ring runs out over the plate's side, and a hole's rim blended in
the same call. It is built with the boss's seam square to that side, and refused at any other seam. Each of the two blends alone
is built at every seam, and so are the two in two calls.

## Shape (mm)

1. Plate: a block of 80 x 24 x 20, from (-30, -12, 0).
2. Boss: a cylinder of radius 10 and height 20 on the plate's top, its axis at (0, 0), united with the plate.
3. Hole: a cylinder of radius 3 through the plate at (30, 0).
4. Boss's foot: equal chamfer 2.01, 0.01 past either side of the plate.
5. Hole's upper rim: equal chamfer 1, in an ask of its own in the same call.

The boss's seam is at the angle below from -y.

## Result

Release 0.8.0 (812cd4aa24), `Prove` and `Sample` alike.

| Boss's seam | Foot alone | Foot and hole |
| --- | --- | --- |
| 0°, 180° | 44253.125936 | 44242.653960 |
| 37°, 45°, 90°, 184°, 200°, 270° | 44253.125936 | `Unrolled { overflow: Leaves { .. } }` |

A round of 2.01 does the same. So does a foot of 2.0001, and a plate that ends beside the boss on one side only; there it is built with
the seam opposite that side alone.

## Expected

44242.653960 at every seam. An integration of the circles' parts on the plate, without the kernel, gives 44242.653960.

The foot is traced from half round its seam. Past the plate's side there, it is told off its face (`Overflow::Off`), and
`overflow_first` blends it before the hole. Started on the top it leaves that over the side (`Overflow::Leaves`), which does not
go first for a concave edge, and the two are refused together. Issue #3605 was the same reading on a bore's rim.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

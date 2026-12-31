# Shell of a loft refused with `ContinuationUndefined` though the wall fits

## What happens

A loft through five circles, open at the top, is shelled inwards. A wall of 1.4 mm builds. A wall of 1.5 mm is refused with `ContinuationUndefined`, and so is every thicker wall that was tried up to the one at which the side folds. No wrong body is built.

## Shape

Circles about the z axis with the radii 10, 20, 10, 20 and 10 at z = -10, 0, 10, 20 and 30 mm, `loft` with its defaults. The side is

r(v) = 10 + 160 v - 640 v² + 640 v³ - 1280 max(v - 1/2, 0)³, z(v) = 40 v - 10, v from 0 to 1.

`shell` with the top face open and the wall inwards, `Join::Extend`.

## Seen on 0.6.0

The same by samples and with proof, where nothing else is said:

| Wall in mm | Answer |
|---|---|
| 0.5 | builds, 3424.329 mm³ |
| 1 | builds, 6720.767 mm³ |
| 1.1, 1.2, 1.24, 1.26, 1.3, 1.4 | builds, by samples, volume not measured |
| 1.5, 2, 2.3, 2.4, 2.44, 2.4464 | `ContinuationUndefined` for the side |
| 2.4465, 2.5, 3 | `WallTooThin`, room 2.4464278, limit `Fold` |

The last line is right: the least radius of curvature of the outline towards the axis is 2.4464278057 mm, at z = -3.6185 mm and at its mirror.

## Why the others should build

The moved side ends below the open top, so it has to be continued up to z = 30. The outline leaves its end straight with dr/dz = -4. With the wall d the inner side

- ends at z = 30 - 0.970143 d with the radius 10 - 0.242536 d,
- and goes on straight to z = 30, where its radius is 10 - 4.123106 d.

This is more than zero up to d = 2.425356. The walls 0.5 and 1 have the volume of this shape to about 1e-3, 3424.3277 and 6720.7661 by an integration of its own, so scx does continue the side straight.

| Wall in mm | Radius of the opening | Volume to expect in mm³ |
|---|---|---|
| 1.5 | 3.815342 | 9878.695 |
| 2 | 1.753789 | 12887.494 |
| 2.4 | 0.104546 | 15180.024 |

Between 2.425356 and 2.446428 the inner side closes below the open top. That is another shape, or a refusal that says so.

## Where it seems to come from

The refusal names the cell v = 1.0625, z = 32.5 of the side. This is where the straight continuation reaches the axis, and it has no normal there. But the wall needs the side only up to z = 30 + 0.970143 d, which is 31.46 for d = 1.5. So the box in which the offset is checked goes further past the end than the wall needs, and takes in the tip.

Found while testing the agreed cases of #704.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

Title: The round of an upright edge is cut under a boss that stands over it

Sizes in mm, volumes in mm³. From `main` 0.10.0 (`40e3be10`), `Sample`.

## What happens

A block 20 x 20 x 20 with a square boss 7 x 7 x 4 on its top, near the corner at the origin. The upright edge at that corner is rounded 5 with the default options.

The round is cut out under the boss too. The boss then hangs over an open gap, and the check is clean.

| Boss from `x = y =` | Built | Kept under the boss | Missing |
|---|---|---|---|
| 0.5 | 8088.699082 | 8130.362954 | 41.663872 |
| 1 | 8088.699082 | 8097.750554 | 9.051473 |
| 2 | 8088.699082 | 8088.699082 | 0 |

With the boss from 2 on, its foot is clear of the round, and the body is right.

What is missing is, by hand, the area between the corner and the arc inside the boss's foot, times the block's 20 of height.

## Expected

The default is `WallFoot::Stop`: the blend stops on the wall carried on down through the face, and "the material under the wall's foot stays". So the boss's walls go on down to the foot of the block, as they go on under a boss beside the round of an edge of the face it stands on. Or the blend is refused by name, as `GapUnder` does for a circular rim.

`WallFoot::CutUnder` would give the bodies built now.

## Cause, as far as read

A boss is kept only where an asked edge lies on the face it stands on (`keep_features.rs`). An upright edge only ends on that face. `gap_under.rs`, which refuses such a gap, reads circular rims only.

Found while working on #4102, whose change does not touch this.

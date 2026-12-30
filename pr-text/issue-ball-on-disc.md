Shelling a ball on a cylinder ends in a defect once the wall takes the ball's pole through the cylinder

`shell` ends in an internal defect, not in a wrong body, when the wall is thick enough for a pole of the ball to pass through the side of the cylinder it sits on. The same solid builds with the ball's axis turned another way, so the result depends on where the pole lies.

**Body**
- A cylinder of ⌀100 x 100 about z, from z = 0. Its rims are sharp.
- A ball of ⌀26 about (0, 52, 50), united with it. Its axis is along z, so its upper pole is at (0, 52, 63), 52 from the cylinder's axis.
- Volume 791260.921044, by hand the same.

**Calls**
1. `scx_make::cylinder(z, 50, 100)` and `scx_make::sphere(frame at (0, 52, 50), 13)`
2. `scx_boolean::boolean(.., Union)`
3. `shell(&body, &[], wall, Join::Extend)` with the wall outwards, nothing open

"By hand" is integrated from the sizes: both parts larger by the wall, less the body. The union of the two larger parts, built directly, has the same volumes.

| Wall | By hand | Ball's axis along z | Ball's axis along x or y |
|---|---|---|---|
| 1 | 48860.616729 | right | right |
| 1.5 | 74014.403384 | right | right |
| 1.99 | 99139.098399 | right | not run |
| 2 | 99656.763982 | `Local(Defect(Pcurves(CrossesPole)))` | right |
| 2.01 | 100174.626870 | `Local(Defect(Finish(Geometry(LoopOrientation))))` | not run |
| 2.5 | 125792.390297 | `LoopOrientation` | right |
| 3 | 152425.974465 | `LoopOrientation` | right |
| 4 | 207205.786637 | `LoopOrientation` | right |

The full check finds nothing in any of the bodies that are built, and leaves nothing undecided. The defects are the same with `Proofs::Prove` and `Proofs::Sample`.

The cylinder's side moves out to 50 + wall, and the pole stays 52 from the axis. At 2 it lies on the side, past 2 it is inside the cylinder and no longer on the body.

**Inwards it is the same.** With the ball about (0, 48, 50) the pole starts inside and comes out:

| Wall inwards | By hand | Axis along z, pole out at 2 | Axis along x, pole out at 0.36 |
|---|---|---|---|
| 1 | 46621.959916 | right | `LoopOrientation` |
| 2 | 91389.266271 | `CrossesPole` | `LoopOrientation` |
| 3 | 134339.513265 | `LoopOrientation` | `LoopOrientation` |
| 4 | 175510.290952 | `LoopOrientation` | `LoopOrientation` |

**Likely cause:** the offset keeps the loops of the ball's face and writes their pcurves again on the larger ball. When the pole joins or leaves the face, the loop goes round it another way and the pole's own edge has to come or go. I have not traced this in the code.

**Not this issue:** on a disc of ⌀100 x 40 with rims rounded by 6 and the same ball at mid height, main returns a wrong body without an error from a wall of 1.5 on. It has 42481.952206 instead of 42481.970243, and the full check finds four `LoopsCross`. That is #2622, and with PR #2628 the wall of 1.5 is right. The defects at 2 and 3 with the axis along z stay with PR #2628.

**Done when**
- Every row above builds with the volume by hand. At 2 too, where the pole lies on the side itself: with another axis that solid builds today.
- A test holds the ball with its axis along x, y, z and at an angle to them, outwards and inwards.

Measured on main at 9d933c0bafad3900f5ea41d9bccdba57b801f849 (0.4.0). Related: #2622.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

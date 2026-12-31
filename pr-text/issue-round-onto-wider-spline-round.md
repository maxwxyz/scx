# A round that rolls onto a neighbouring round is refused when that round is a spline face a little wider than its trim

Tested on `main` at 40e3be1075 (0.10.0), release build, exact proofs. 0.9.0 gives the same answers. Lengths are in millimetres.

**Shape.** The block of #4037: 20 deep, its front at `y = -10` and its top at `z = 0`, from `x = -20` to `x = -0.8`. Its underside slopes up along the front at 30 degrees, and the edge between the front and the underside is rounded 1.5. The top edge of the front is then rounded `r`. From `r` 0.4619 up the ball rolls off the front onto the round along the slope.

The round along the slope is a cylinder. It is replaced by the same surface as a spline (`Surface::to_nurbs`), once over just the face's box and once over a box that is a little larger. The body is the same each time.

| `r` | Cylinder | Spline, face's box | Spline, box 0.001 larger | Spline, box 0.5 larger |
| --- | --- | --- | --- | --- |
| 0.45 | builds, 2959.274176 | builds, 2959.274176 | builds, 2959.274176 | builds, 2959.274176 |
| 0.8 | builds, 2957.463817 | builds, 2957.463817 | **refused** | **refused** |
| 1.0 | builds, 2955.935863 | builds, 2955.935863 | **refused** | **refused** |

The refusal is `Rail { cause: KnotLine { t: [0.9514…, 0.9514…] } }` for 1.0 and the same at 0.9695 for 0.8. Those are the places where the ball leaves the front for the round: `x = -r / tan 30`, so -1.7321 and -1.3856.

With `Sample` proofs 0.8 and 1.0 are refused as too large, and 0.4619 is named, although both build on the cylinder.

**Expected.** The same bodies as on the cylinder. A spline face that reaches past its trim is common in imported parts.

**Neighbour.** #1057 is about rounds on spline walls with a knot line. There the wall itself is asked for the round. Here the round rolls onto the spline face from a plane.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

Part of #705. Builds on #3304.

## Problem

A sweep that is asked for (`WriteOptions::with_sweep`) is written as records, read back, built and compared with the body.
The comparison was to the bit. A profile that lies in a plane turned against the part's axes is written with its points
in space, so they are rounded, and the body built from them differs in its last digits. The body then kept its faces
with `SweepCause::Mismatch`, though nothing was wrong with the sweep.

## Change

The comparison allows for the rounding of the written numbers, on the three conditions given in #705:

1. **The allowance comes from the numbers in the file.** What each number's last place is worth is added up at each point
   and carried through the sweep: the point of the profile that is swept there, the curves that end there, the point and
   directions of the profile's plane, the direction and depth or the axis and angle. It is not a constant.
2. **It is never more than the resolution**, 0.00001 mm by default.
3. **The topology is the same, and the whole surface is compared.** Regions, shells, faces, edges and vertices agree by id
   and order, with the same accuracies. Surfaces and curves are of the same kinds, splines with the same knots and
   weights. Each pair is then the same combination, no part of it negative and one in all, of a few points: the ends of a
   line, the corners of the square about a circle, the poles of a spline. If each of these is within what is allowed at
   it, so is every point between them.

The code is in `crates/scx-step/src/write/sweep/digits.rs`. A body that is the same to the bit is still taken at once.

## Values

A plate of 10 x 20 x 30 mm with a hole of r 3 through it, in a plane whose axes are (2, 1, -2) / 3 and (1, 2, 2) / 3,
written as one `EXTRUDED_FACE_SOLID` and read again. It agrees with these to 1e-10 of their size, in mm and with inches as
the unit of the source, without a note on the read.

| | Expected in mm |
|---|---|
| Volume | 30 (200 - 9 pi) = 5151.769983531 mm3 |
| Area | 2200 + 162 pi = 2708.938009882 mm2 |

In mm, what is allowed is between 7e-15 and 2.5e-14 mm, depending on the point, and no point is off by more than 0.30 of it.
In 480 trials (a plate, a part of a ring and a slot's half, 40 ways round, at 0, 3, 700 and 200000 mm from the origin) the
largest difference was 0.95 of what is allowed at its point.

Of the 232 sweeps that the tests for reading write again, 116 were the same to the bit and went out before. Now 224 do. The
other 8 are all one ellipse, see the limits.

## Decisions

- **What the last digit is worth.** It is the step to the next number a file can give there. `10.` is written without its
  zeros, and is not worth a millimetre for that. This is the stricter reading: by the digits as they stand, most round
  numbers would be allowed the whole resolution. `solids/touch.rs` counts the same way.
- **The curves count where they end.** A corner at the part's origin has no digits to lose. It is still read as the end
  of a line that is written as a point and a direction, so it is worth what these are at the length of the line. Without
  this, a plate with a corner on the origin kept its faces in most turned planes.
- **The image of an edge in a face's parameters** is no number of the file and does not move the body. It only has to be
  within the resolution, so that it is the same edge.
- **The seam.** Where a face starts on the seam of its surface, the rounding decides whether that is at the start of a
  turn or at the end of the one before. Faces are compared up to whole turns, the same number for all edges of a face.

## Limits

- An ellipse keeps its faces with `Mismatch`, in a plane that is not turned as well. Read again its spline has other knots.
- A surface without such points, as the wall of a spline that is turned about an axis, also keeps its faces.
- Trees are compared to the bit as before, so a tree with a sweep in a turned plane keeps its faces. How far a digit moves
  the edges of a Boolean result depends on the angles the faces meet at, which this does not carry.

## Checks

On f0471f41bb:

- `cargo test -p scx-step --test solids`: 264 passed
- `cargo test -p scx-step --lib write::`: 74 passed
- `cargo xtask lint`: clean
- `cargo clippy --workspace --all-targets -- -D warnings`: clean

The rest of the workspace's tests was not run here. The counts and the largest differences above were printed by a
temporary line in the comparison, which is not in the change.

Tests added, all with bodies in turned planes:

- **At the allowance.** A box and a quarter turn are moved by whole steps of 2^-48 mm, along x, y and z. The last step
  within what is allowed at their least corner is the same body, and one step more is not.
- **Beside it.** Moved by 0.001, 0.00001 or 0.0000001 mm, or thicker by as much: `Mismatch`, and the file is the ordinary one
  to the byte.
- **The same corners with another surface.** A spline whose middle pole, and an arc whose centre, is 1e-7 mm away:
  `Mismatch`.
- **The allowance by hand** for a point of an extrusion and of a turn, far from the origin, on either side of the axis, and at
  1e12 mm, where it is the resolution.
- **Any plane**, the 480 trials above.
- **Every sweep the reading tests build** is written again. It has to come back the same but for a few last digits, and
  only the ellipse may keep its faces.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

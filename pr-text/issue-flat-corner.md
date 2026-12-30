A pipe lofted along a rail that goes round it past a small corner comes out up to 30 % too thin or 20 % too thick, with no warning

**What you do**

You loft a pipe between two equal circles along one rail that turns a corner between them. On its way the rail also goes round the pipe, by a quarter turn for example. The pipe should turn the corner with the rail.

To build it (mm, tolerance 0.004, resolution 0.00001), with `loft_rails` and `RailFit::Scale`, for a corner of θ to the left and legs of length L:

- Section 1: the circle of radius 5 about (0, -L, 0), in the plane with the normal (0, 1, 0).
- Section 2: the circle of radius 5 about (-L sin θ, L cos θ, 0), in the plane with the normal (-sin θ, cos θ, 0).
- Rail: a polyline of three points on the pipe. 0 degrees is the outside of the corner, 90 the top, 180 the inside.

| Case | θ | L | Rail on the pipe | First point | At the corner | Last point |
|---|---:|---:|---|---|---|---|
| A | 5° | 30 | 0° to 90° | (5, -30, 0) | (3.535534, 0.154365, 3.535534) | (-2.614672, 29.885841, 5) |
| B | 7° | 30 | 90° to 180° | (0, -30, 5) | (-3.535534, -0.216243, 3.535534) | (-8.618811, 29.167038, 0) |
| C | 10° | 30 | 135° to 225° | (-3.535534, -30, 3.535534) | (-5, -0.437443, 0) | (-8.691267, 28.930294, -3.535534) |
| D | 20° | 30 | 113° to 247° | (-1.953656, -30, 4.602524) | (-5, -0.881635, 0) | (-12.09644, 27.522589, -4.602524) |
| E | 30° | 10 | 135° to 225° | (-3.535534, -10, 3.535534) | (-5, -1.339746, 0) | (-8.061862, 6.892487, -3.535534) |

Centres of section 2: A (-2.614672, 29.885841, 0), B (-3.65608, 29.776385, 0), C (-5.209445, 29.544233, 0), D (-10.260604, 28.190779, 0), E (-5, 8.660254, 0).

**What comes out**

0.6.0 and #2672 make the same body in all five cases. Neither says anything: there is no warning, the list of the loft's remarks is empty and the check of the body calls it a sound solid.

| Case | Expected | 0.6.0 | With #2672 | Off by |
|---|---:|---:|---:|---:|
| A | 4252.313 | 4536.396 | 4536.396 | +6.7 % |
| B | 4252.313 | 3903.888 | 3903.888 | -8.2 % |
| C | 4252.313 | 3554.458 | 3554.458 | -16.4 % |
| D | 3755.352 | 2615.593 | 2615.593 | -30.4 % |
| E | 1417.438 | 1184.328 | 1184.328 | -16.4 % |

On 0.6.0 this is part of a larger fault, #2607: there a corner is rounded off whether the rail goes round the pipe or not. #2672 mends that. What this issue is about is the rest that stays with #2672, where the rail goes round as well.

The expected volume, by hand: the middle of the pipe is L long on both sides of the corner, and what the mitre takes off inside it adds outside. The rail is straight between its points, so between them it is nearer to the middle than 5, and `RailFit::Scale` sizes the pipe by that. With w the angle it goes round on one leg, the square of its distance is 25 (1 - 4 f (1 - f) sin²(w/2)) at the share f of the way. That gives π 25 · 2 L · (1 - (1 - cos w)/3).

**When it happens**

Measured with the rail about eight places round the pipe, 45 degrees apart, and 24 corners from 0.5 to 60 degrees. Wrong is more than 0.5 % off.

With #2672:

| The rail goes round by | L = 30: wrong up to θ = | worst | L = 10: wrong up to θ = | worst |
|---:|---:|---:|---:|---:|
| 10° | right from 0.5° on | | right from 0.5° on | |
| 30° | 1° | 1.8 % | 4° | 3.4 % |
| 60° | 5° | 8.5 % | 16° | 9 % |
| 90° | 10° | 16.4 % | 60° and maybe more | 29.7 % |
| 134° | 20° | 30.4 % | 60° and maybe more | 31 % |

It goes on longest where the rail crosses the inside of the corner. With L = 10 and 90 degrees round, it ends at 12 degrees for a rail about the outside, at 25 for one 45 degrees from the inside, and is still there at 60 for one about the inside.

On 0.6.0, the worst of the eight places at some of the corners:

| The rail goes round by | L | θ = 1° | 5° | 20° | 60° |
|---:|---:|---:|---:|---:|---:|
| 10° | 30 | 1.8 % | 9.1 % | 40.2 % | 144.7 % |
| 90° | 30 | 1.8 % | 9.3 % | 41.6 % | 151.1 % |
| 10° | 10 | 0.6 % | 2.9 % | 12.2 % | 38.5 % |
| 90° | 10 | 0.6 % | 3.0 % | 12.5 % | 39.1 % |

There the angle round makes next to no difference. With L = 30 some place is wrong at every corner from 0.5 degrees on, with L = 10 from 1 degree on. Past that only a rail about the top or the bottom comes out right, up to 5 degrees at least with L = 30 and up to 20 with L = 10. None of the 1920 lofts is further off with #2672 than on 0.6.0. 16 of them, all 134 degrees round at corners from 25 degrees on, are refused by name with #2672 (`loft_turn_undecided`).

**How to notice it**

Nothing is reported. Both end circles are right and the rail lies on the skin. Compare the volume with the area of the section times the length of the middle, or cut the pipe at the corner: its middle passes the corner on the inside or outside.

**Way round**

Put a section in the mitre plane at the corner.

**Where to begin**

`follows` in `crates/scx-make/src/loft/rail_turns.rs`, with #2672. It takes the sections to go round with the rail where the rail turns about the axis of their planes as far as the planes do, but for half of it (`NEAR`).

The rail's turn at the corner is not the pipe's. It also holds the change of the way the rail goes round the pipe. In case A the rail turns by 8.91 degrees at a corner of 5, in case C by 4.33 at a corner of 10. Both are more than half of the corner off, so no corner is seen, no section is laid in there, and the pipe goes evenly from one circle to the other.

It grows with the angle round the pipe and with the radius against the length of the legs, which is what the table shows.

What the rail goes round on each leg is known: `Along::own_ways` already takes it off to lay in the sections. Taken off before the question in `follows` is asked, the turn left is the pipe's own, and `NEAR` would be needed for sections that stand aslant only.

**Done when**

- The five cases and the table's rails give the expected volume within the tolerance, with outlines and with curves, and a test holds them with the circles' seams in several places.
- What can't be told is refused by name, as a rail more than 135 degrees round is now.
- Level sections that a rail only sizes keep the loft they have today.

Seen on 0.6.0 (`623d5272bd`) and with #2672 at `f58d3a8dee`.

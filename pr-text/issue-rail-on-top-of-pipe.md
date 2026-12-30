A pipe lofted round a corner along a rail on its top comes out up to 48 % too large

**What you do**

You loft a pipe between two equal circles along one rail that runs on the pipe and turns a corner between them. The rail runs on top of the pipe and moves a little towards the inside of the corner on its way. The pipe should go along with the rail and keep its radius.

To build it (mm, tolerance 0.004, resolution 0.00001), with `loft_rails` and `RailFit::Scale`, for a corner of θ to the left:

- Section 1: the circle of radius 5 about (0, -30, 0), in the plane with the normal (0, 1, 0).
- Section 2: the circle of radius 5 about (-30 sin θ, 30 cos θ, 0), in the plane with the normal (-sin θ, cos θ, 0).
- Rail: a polyline of three points, on the pipe at 90, 95 and 100 degrees (0 is the outside of the corner, 90 the top):

| θ | First point | At the corner | Last point |
|---:|---|---|---|
| 30° | (0, -30, 5) | (-0.435779, -0.116767, 4.980973) | (-15.751919, 25.546642, 4.924039) |
| 60° | (0, -30, 5) | (-0.435779, -0.251597, 4.980973) | (-26.414883, 14.248081, 4.924039) |
| 90° | (0, -30, 5) | (-0.435779, -0.435779, 4.980973) | (-30, -0.868241, 4.924039) |

`loft_rails_space` with the same circles as curves and `SpaceEnds::Capped` gives the same volumes to 0.04 mm³.

**What comes out**

One solid, no warning, and too large:

| θ | Expected | Measured | Off by |
|---:|---:|---:|---:|
| 30° | 4706.412 | 4951.225 | +5.2 % |
| 60° | 4706.412 | 5917.017 | +25.7 % |
| 90° | 4706.412 | 6962.284 | +47.9 % |

The expected volume, by hand:

- The middle of the pipe is 30 long on either side of the corner, and the mitre plane goes through the corner of the middle. So what the mitre takes off on the inside it adds on the outside, and the volume is π · 5² · 60 = 4712.389 for every θ.
- The rail is straight between points 5 degrees apart on the pipe, so between them it is a little nearer to the middle than 5. The loft is sized by that distance. Its square is 25 · (1 - 4 f (1 - f) sin² 2.5°) at the share f of the way, which is 1 - (2/3) sin² 2.5° of 25 on average. That gives 4706.412.

**What else was tried**

Off by, measured the same way:

| Rail on the pipe | Expected | main, θ = 30° / 60° / 90° | with #2672 |
|---|---:|---:|---:|
| 90° to 100° | 4706.412 | +5.2 / +25.7 / +47.9 % | the same as main |
| 90° to 92° | 4712.150 | +8.8 / +32.6 / +57.6 % | the same as main |
| 95° to 85° | 4706.412 | +9.7 / +34.5 / +60.2 % | the same as main |
| 90° all the way | 4712.389 | +9.7 / +34.4 / +60.1 % | 0.0 % |

So this is what #2672 leaves of #2607. A rail that stays on one line of the pipe is right with it, one that crosses the top or goes on from there to the inside is not.

**How to notice it**

Nothing is reported. Both end circles are right. Compare the volume with the area of the section times the length of the middle, or cut the pipe beside the corner and measure its radius.

**Way round**

Put a section in the mitre plane at the corner, or let the rail stay on one line of the pipe (right with #2672).

**Where to begin**

`follows` in `crates/scx-make/src/loft/rail_turns.rs`, added by #2672. It decides whether the sections go round with the rail. It turns the first section's way from the rail to its middle along with the rail, and asks whether that comes nearer to the second section's, or at least not farther from it. That way points straight down for a rail on top, so turning it about the upright axis changes nothing. If the rail also moves round the pipe, the small slope of the rail or a small step sideways decides, and here it decides that the sections do not turn. For θ = 60 degrees the two ways are 10.08 degrees apart turned and 10.00 unturned with the rail from 90 to 100 degrees, and 10.00 against 8.66 with the one from 95 to 85. No section is laid in, and the loft's middle goes evenly from one circle to the other instead of round the corner. The rail is far from it at the corner, and the pipe is sized by that distance.

The planes of the two sections say clearly enough that they turn with the rail. The way from the rail to the middle can't say anything about it where it is nearly along the axis of the turn.

**Done when**

- The rails in the tables give the expected volume within the tolerance for θ = 30, 60 and 90 degrees, with `loft_rails` and with `loft_rails_space`, and a test holds them.
- The same holds for the rail mirrored to the bottom of the pipe and for a corner to the right.
- Level sections that a rail only sizes keep the loft they have today.
- What can't be built is refused by name.

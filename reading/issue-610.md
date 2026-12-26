# scx issue 610 (open, no comments)

## scx-blend: a round between two faces that share no edge, such as the walls of two bosses

Two faces of one body can be near each other without sharing an edge, for example the walls of two bosses on a plate. People want one round between them that fills the gap. SolidCraft has the request in tangency-labs/solidcraft#36419. This issue is about the kernel part.

![Two tapered bosses on a plate, two straight bosses joined by two 10 mm rounds, two tapered bosses joined by one 14 mm round](https://github.com/user-attachments/assets/5ddf204f-f07b-4019-adc5-4768eec1c823)

### What scx does today

I read `main` at fc6cac73d0. I did not run a case, because there is no input for it: a [`BlendAsk`](https://github.com/tangency-labs/scx/blob/fc6cac73d0e5806e77b6aca38fc2e99d6b397778/crates/scx-blend/src/plan.rs#L85-L92) is a list of edges with a size and a section, and the trace starts at such an edge. SolidCraft 0.73.0 with solidcore refuses the same case with "the two faces must share an edge".

### Proposal

A second kind of ask that names faces:

- **Side A and side B**, each one face or several that run on smoothly.
- **Size and section** as today: ball, chord width, two distances, curvature-continuous, and a size that changes along the round.
- **A point near the wanted round.** Two bosses have a round in front and one behind. Without a point, all rounds that bound the same filled gap are built.
- The result lists the made faces like `blend` does, so names and later rounds keep working.

What is new is the start and the ends. The march along both faces can stay as it is:

1. Find a first ball that touches both sides, instead of starting on an edge.
2. Follow it both ways until it leaves a face, meets another face of the body such as the plate, or comes back on the other side.
3. Fill the space between the rounds and the two faces, trimmed by the plate below and by the lower top face above.

### Cases with known results

Bosses stand on z = 0, their axes are 2c apart, r is the ball's radius.

**Straight bosses, radius R.** Each round is a cylinder. The ball's axis is y₀ = √((R + r)² − c²) away from the line through both axes. With φ = atan2(y₀, c), one half of the filled area is c·y₀ − R²·φ − r²·(π/2 − φ).

| Bosses | Ball | Added volume at height 30 mm |
|---|---|---:|
| R 15 and 15, 40 mm apart | 10 mm on both sides (y₀ = 15 mm) | 3748.963723 mm³ |
| R 15 and 15, 40 mm apart | 10 mm in front, 8 mm behind | 3178.667999 mm³ |
| R 15 and 10, 35 mm apart | 10 mm on both sides | 3043.741623 mm³ |

With equal balls on both sides, material stays between the two rounds only for r > (c² − R²) / (2R), here 5.833 mm. From 5 mm up to that size the ball touches both walls but rolls straight through the gap. The refusal should name the smallest radius that works.

**Tapered bosses.** The wall is R(z) = R₀ − t·z with cos α = 1/√(1 + t²). By symmetry the ball's centre stays in the middle plane on y² = (R₀ − t·z + r/cos α)² − c². This curve goes up in front, over the gap and down behind, so there is **one** round with a saddle.

- R₀ 25, t 0.5, height 30, axes 60 apart, r 14: the lowest point of the saddle is at z = 7.304952 mm. The added volume is 1596.91 mm³ (numerical, about ±0.01).
- At the top the centre's curve has the radius t·c. For r > t·c the front and the back of the round cross and must be trimmed to a ridge. Example: R₀ 16, t 0.2, height 30, axes 40 apart, r 8 gives a ridge whose height in the middle is z = 10.956 mm, not a smooth saddle.

### Suggested steps

1. Straight bosses with equal axes: cylinders only, exact.
2. Tapered bosses and bosses with different radii or tilted axes: traced, including the ridge.
3. Flat walls, spline walls, several faces per side, and a size that changes along the round.

Hold lines (tangency-labs/solidcraft#30367) could later use the same ask with a curve instead of a size.

**Question:** should this go into `scx-blend` directly, or do you want it in solidcore first because SolidCraft still uses that today? I would do it only here.


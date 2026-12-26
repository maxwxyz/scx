Lofting between two circles gives a twisted, too small body when the circles start at different angles

## What happens

A circle in a profile has a start point (its seam). The start point says nothing about the shape: the circle is the same wherever it starts. The loft joins start point to start point, though. If one of two equal circles starts at another angle, the loft is no cylinder but a twisted body with a waist, and there is no error and no warning. The full check finds nothing wrong either, because the body is closed. Only the volume shows it.

![Two circles, joined straight and joined with a quarter turn](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/loft-circle-start.png)

## Smallest example (mm)

- Section 1: circle, radius 5, centre (0, 0), plane z = 0, start at 0° (`Segment::circle`).
- Section 2: the same circle in the plane z = 10, start at 90° (`Segment::Circle` with `seam` = (0, 1)).
- `loft` through both, no connectors, no guides.

## Expected

The cylinder: 250π = **785.398163397 mm³**, whatever the two start angles are.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| start of the turned circle | two circles R5, 10 apart (785.398163397) | R5 to R3, 10 apart (513.126800086) | three circles R5 at 0, 10, 20, the middle one turned (1570.796326795) |
|---|---|---|---|
| 0° | right | right | right |
| 1° | 785.358290083 | 513.102876097 | 1570.732529491 |
| 37° | 732.681063203 | 481.496539970 | 1486.448966484 |
| 90° | **523.598775598** | 356.047167407 | 1151.917306316 |
| 179° | 261.839261114 | 198.991458716 | 733.102083141 |
| 180° | refused, `WallsFold` | refused, `WallsFold` | 733.038285838, with two vertices where the body only touches itself |

The numbers fit the twist: joining two circles of radius R by straight lines with a turn φ gives πR²h(1 − (1 − cos φ)/3), which is 523.598775598 for 90°. So the skin itself is right, only the pairing of the points is not.

## Where

[`split_circles`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/section.rs#L1417) starts each circle of a loft of circles at the carried x axis, as the [module notes](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/section.rs#L37) promise ("A loft of circles only keeps each circle whole, started at the carried x axis"). But it [skips every circle that carries a start of its own](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/section.rs#L1424-L1428). That skip came with the field `seam` of `Segment::Circle` (row PF1043), so that a body's seam lies where the caller's circle starts.

The same mistake was already fixed for holes in `loft_capped` (`loft-circle-seam-twists` in [docs/12](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/docs/12-solidcore-bugs.md?plain=1#L4347), rows PF1705, PF1720, PF7234). That entry states the rule: "a circle's start carries no pairing, and the straight bore is the solid asked for". The plain `loft` of circles was left out.

## Suggested steps

1. In a loft of circles only, let the first circle keep its own start.
2. Start every following circle at the angle of the one before, in the carried frame, as `loft_capped` does since PF7234.
3. Keep the start of a circle only where the caller sets it on purpose, that is, with connectors.
4. Put the table above into the loft tests, for equal and different radii, for two and three sections, and with the sections drawn in the other sense of rotation.

## Done when

- Every cell of the table gives the volume in its column's heading, closed, with three faces for two sections.
- The seam of the body lies where the first circle starts.
- Lofts with connectors or guides keep their present results.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a5_profiles -- --only loft-discs
```

```bash
cargo run --release --bin a5_profiles -- --only loft-frustum
```

```bash
cargo run --release --bin a5_profiles -- --only loft-three-discs
```

## Related

PF1705, PF1720 and PF7234 (holes in `loft_capped`), decision rows 2793 and 3289. I found no open or closed issue about the start angle of a circle in a loft.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

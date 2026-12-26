Rounding the feet of two posts fails when the two rounds just touch and both posts have their seam there

## What happens

Two posts stand side by side on a plate. Round both feet so that the two rounds just meet in one point between the posts. scx allows such a contact in one point, and it builds the body. But if both posts happen to have their seam (the start line of the cylinder) exactly on the line between them, the same rounding is refused, and with radius 2 it even ends in an internal error. Turn one of the two posts by 1° and it works.

![Plate from above: two round outlines that touch in one point, with both seams there](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/touching-foot-rounds.png)

## Smallest example (mm)

- Block: 40 x 20 x 10, x from −20 to 20, y from −10 to 10, top at z = 0.
- Two posts: radius 5, height 8, centres at x = −6 and x = 6, so the walls are 2 apart.
- Left post with its seam towards +x (0°), right post with its seam towards −x (180°).
- Join all, then round both feet with r = 1 in one call.

## Expected

Each foot round adds 2π(5(1 − π/4) + 5/6 − π/4) (Pappus). Block 8000, posts 400π:

- r = 1, walls 2 apart: **9270.723263613 mm³**, one closed body, 12 faces;
- r = 2, walls 4 apart: **9315.391354588 mm³**, 12 faces.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| seams (left / right post) | r 1, walls 2 apart | r 2, walls 4 apart | r 0.9999, walls 2 apart |
|---|---|---|---|
| **0° / 180° (both at the contact)** | refused: `TooLarge { fits: 0.0 }` | `Finish(Structure(VertexOnTwoLoops))` | right |
| 0° / 0° | right | right | right |
| 180° / 180° | right | right | right |
| 1° / 179° | right | right | right |
| 37° / 37° | right | right | right |
| 90° / 90° | right | right | right |

"0.0 fits" is wrong as a statement too, since r = 0.9999 builds and r = 1 does for all other seams.

## Where

A round's outline on the plate starts at the post's seam. With both seams at the contact, the start points of both outlines fall on the same place. The error for r = 2 says what goes wrong: one vertex ends up in two loops of the plate's face, which [the structure check](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-brep/src/check.rs#L513) does not allow. With one seam elsewhere, the contact is an ordinary point of one outline and the vertex of the other, and there the body builds. For r = 1 the refusal comes earlier; I did not trace why the two radii take different ways.

## Suggested steps

1. Keep the two start points apart as two vertices at one place, as scx already does for other contacts in one point.
2. Or choose a start point for a round's outline that is not a contact, since the outline's start is free.
3. Do not answer with `fits: 0.0` when a smaller size builds.

## Done when

- The table is right in every cell, for both radii.
- Rounds that overlap (walls 1.9998 apart, r = 1) keep a refusal that names the size that fits.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only feet-touch
```

## Related

#41 (rounds that cross) still fails at the tested commit; its contact case, r = 1.5, builds. #275, #312, #331 and #408 are other cases in which a seam decides whether a round or a chamfer builds.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

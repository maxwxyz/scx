Rounding a tube's end fully works only if the inner and the outer wall have their seams at the same angle

## What happens

Round both rims of a tube's end with half the wall thickness. The flat end disappears and the two rounds meet in one circle: an ordinary, fully rounded pipe end. scx builds it if the outer and the inner cylinder start at the same angle. If the hole's seam is turned by as little as 1°, the round is refused. The seam is not something a user sees or sets. It depends on how the hole was made.

![Tube end from above: outer and inner seam at the same angle, and turned](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/tube-end-seams.png)

## Smallest example (mm)

- Tube: outer radius 14, inner radius 10, length 10. Outer seam at 0°, inner seam at 1°.
- Round both rims at the top with r = 2 in one call.

## Expected

960π less the two corners, by Pappus: 2π(14·A − M) outside and 2π(10·A + M) inside, with A = (1 − π/4)·4 and M = 8(5/6 − π/4): **2886.484169209 mm³**, 5 faces.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| tube, seams outer / inner | r | result |
|---|---|---|
| 0° / 0°, 37° / 37° | 2 | right |
| **0° / 1°, 0° / 37°, 0° / 90°, 0° / 180°, 90° / 0°** | 2 | refused: `Ring { face }` |
| 0° / 37° | 1.9, 1.999, 1.9999 | right |
| 0° / 0° | 2, outer rim first, then the inner one | right |
| 0° / 0° | 2.0001, 2.5 | refused, rightly: `TooLarge { fits: 2.0 }` |
| 0° / 37° | 2.0001, 2.5 | refused, but as `TooLarge { fits: 0.0 }` |

The wall round a slot shows a refusal of the same operation. Outline 40 x 20 outside and 32 x 12 inside, both with half round ends, 12 high:

| slot wall | r | result |
|---|---|---|
| both outlines in one call | 1.9, 1.9999 | right (4192.883539307, 4177.789547943) |
| **both outlines in one call** | 2 | refused: `TooLarge { fits: 0.0 }`, expected 4177.774051420 |
| outer outline first, then the inner one | 2 | right |

## Where

At exactly half the wall the end face becomes a ring of no width between the two rounds. [`rings`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L34720) removes it and makes one edge of the two. For that it joins the two start points, and it [refuses](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L34750-L34762) if they lie farther apart than its reach. That is always so when the seams are turned. The neighbouring [`arc_ring`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/insert.rs#L34790) already does it right for rings made of several arcs: it cuts each edge at the other's vertices and joins piece by piece.

For the slot wall the refusal comes from another place, which I did not trace. It may need a fix of its own.

## Suggested steps

1. In `rings`, if the two vertices lie apart, cut each circle at the other's vertex and join the two pairs of pieces, as `arc_ring` does.
2. Or turn the start point of one rail to the other's, since both circles are new edges.
3. Add the table as a test, with the slot wall as a separate one.

## Done when

- All seam pairs give 2886.484169209.
- The slot wall gives 4177.774051420 in one call.
- r = 2.0001 names 2.0 as the size that fits, whatever the seams.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only tube-seams
```

```bash
cargo run --release --bin a2_edges -- --only stadium-ring
```

## Related

Row BL57 introduced `rings` for this case, with seams in line. Rows PF4803 and PF7192 cover rings of arcs. #275, #312, #331 and #408 are other cases in which a seam decides whether a round or a chamfer builds.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

Growing a plate until its round hole closes is refused, while the same works for a slot

## What happens

Move all faces of a plate outward by a distance that is at least the radius of a hole in it. The hole closes and a plain, larger block is left. scx does this for a slot, whose two walls meet. For a round hole it refuses with "the face collapses", from exactly the hole's radius upward. The same happens in the other direction with a small round boss whose wall is moved in until nothing is left of it.

## Smallest example (mm)

- Plate: 20 x 20 x 10 with a through hole of radius 2.
- `offset_faces` on every face with +2.

## Expected

The hole's wall ends on its axis, and the block has grown by 2 on every side: 24 · 24 · 14 = **8064 mm³**, 6 faces.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| body | all faces out by | expected (mm³) | result |
|---|---|---|---|
| plate with hole R2 | 1 | 5770.300888157 | right |
| plate with hole R2 | 1.9999 | 8063.750402040 | right |
| **plate with hole R2** | 2 | 8064 | refused: `Collapses { part: Radius, at: -2 }` |
| **plate with hole R2** | 2.0001 | 8064.249602480 | the same |
| **plate with hole R2** | 2.5 | 9375 | the same |
| block with a slot 4 wide, 5 deep | 2, 2.0001, 2.5 | 8064, 8064.249602480, 9375 | right, 6 faces |
| plate with a boss R4 x 2, its top moved down by 2 | | 4000 | right, 6 faces |
| **plate with a boss R2 x 5, its wall moved in by 2** | | 4000 | refused: `NoRoom { wall: 2, needs: 2.00005 }` |

The refusal is typed and names the face, so nothing goes wrong unnoticed. The gap is that it depends on the shape of the hole.

## Where

[`drop.rs`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-offset/src/drop.rs#L9-L25) decides which faces vanish in an offset. It covers inward offsets, and only faces whose edges are tangent, or concave or convex in the way of a round. A hole's wall in an outward offset is not among them: its edges to the two plate faces are convex.

## Suggested steps

1. Add the case "through hole": a cylinder whose radius reaches zero, whose edges are all full circles on faces that keep them as inner loops. Drop the face and these loops.
2. The same for a blind hole: its floor goes with the wall.
3. For the boss: the wall reaches zero and its top goes with it. The foot circle is an inner loop of the plate.
4. Check that no other face reaches into the space that closes (for example a cross hole). If one does, keep the refusal.

## Done when

- All rows give their expected volumes and 6 faces.
- A hole with a cross hole in it keeps a typed refusal or gives the right body.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a4_hollow -- --only hole-closes
```

```bash
cargo run --release --bin a4_hollow -- --only boss-wall-in
```

## Related

#318 is about an inside round that vanishes in an outward offset (R 0.8, offset 1); it builds at this commit with that issue's numbers. #11 is about rounds that must follow an offset.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

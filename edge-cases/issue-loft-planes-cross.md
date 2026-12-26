Lofting between two equal squares whose planes cut through each other gives a solid that runs through itself, without an error

## What happens

Loft from a square to an equal square that is tilted so far that its plane cuts through the first square. No solid has these two faces as its ends. scx normally sees that and refuses. But if the two squares are equally wide, so that the tilted one crosses the other exactly from edge to edge, the test misses it: scx returns a closed solid whose two end faces run through each other, with no error. Make the second section 0.0002 mm wider or narrower, and it is refused as it should be. Two equal sections are the usual case, so the gap is easy to hit.

![Side view of the two squares, crossing at x = 1](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/loft-planes-cross.png)

## Smallest example (mm)

- Section 1: square 10 x 10 in the plane z = 0, centre (0, 0, 0).
- Section 2: square 10 x 10, centre (0, 0, 1), its plane tilted by 45° about the y axis (normal (1, 0, 1)/√2 as given to the frame, sides along y and along the tilted direction).
- `loft` through both.

## Expected

An error. Section 2 meets the plane of section 1 in the line x = 1, which runs from (1, −5, 0) to (1, 5, 0), right through the inside of section 1. `BackOnCap`, the error for the neighbouring cases, says it well.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| second section | height of its centre | result |
|---|---|---|
| 10 x 10 | 0.5, 1, 2, 3, 3.4 | **closed solid, no error** (volume 85.355339059 at height 1); full check: `FacesCross`, `LoopsCross`; mesh: `Defect(Crossing)` |
| 10 x 10 | 3.534534 (0.001 below the limit) | refused, `BackThroughEnd` |
| 10 x 10 | 5/√2 = 3.535534 (touches along an edge) | refused, `BackOnCap` |
| 10 x 10 | 3.536534, 5 | right: 301.862050636, 426.776695297 |
| 10 x 9.9998 (narrower along y) | 1 | refused, `BackOnCap` |
| 10 x 10.0002 | 1 | refused, `BackOnCap` |
| 10 x 8, 10 x 12 | 1 | refused, `BackOnCap` |
| circle R5 to circle R5 | 1 | refused, `BackOnCap` |

## Where

[`lies_back`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/lies_back.rs#L51) looks for points of one section's outline that lie in the other section's plane and [strictly inside the other section](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/lies_back.rs#L119-L127). Here the outline of section 2 passes the plane z = 0 in two points only, (1, ±5, 0), and both lie on the outline of section 1, not inside it. So neither counts. The line between them lies inside both sections, but the outlines alone do not show that. The second test, [`crossing`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/loft/crossing.rs), looks at the walls against the end faces and finds nothing either: here the end faces cross each other, and the side walls lie in the planes y = ±5.

## Suggested steps

1. In `lies_back`, collect for each pair of end sections all points where one outline passes the other's plane, also those on the other outline.
2. Sort them along the line in which the two planes meet. For each stretch between two neighbours, test its middle: inside both sections means that the two end faces cross.
3. Refuse with `BackOnCap`, as for the neighbouring cases.
4. Sections that share a whole edge (a wedge, row PF3059) must still build: their common stretch lies on both outlines, not inside.

## Done when

- The five heights in the first row are refused.
- The right rows of the table and a wedge between two squares that share an edge still build with their volumes.
- Turned by 90° (so that the squares cross along their other direction) the answers are the same.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a5_profiles -- --only loft-crossing
```

```bash
cargo run --release --bin a5_profiles -- --only loft-tilted
```

## Related

#75 (loft between two squares that share an edge; it builds and has to stay so), rows PF3287 and PF6872 (walls that lie back on an end face). Their rules are in place; this is the case in which the crossing runs exactly from edge to edge.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

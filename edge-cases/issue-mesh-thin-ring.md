The display mesh of a thin ring gets a million triangles and takes seconds, while a thin pin gets twelve

## What happens

A ring (torus) with a very thin tube is meshed with triangles as short as the tube is thin, all the way round, whatever chord is asked for. The thinner the ring, the more triangles: 1.5 million for a tube of 0.001 mm on a ring of 10 mm. A straight pin of the same thickness gets 12. Such rings appear by themselves when a hollow ring's wall is almost as thick as the ring.

## Smallest example (mm)

Ring with radius 10 and tube radius 0.001. `tessellate` with chord 0.0057.

## Expected

To keep the chord error below 0.0057, a circle of radius 10 needs steps of at most 2 acos(1 − 0.0057/10) = 0.0675 rad, so 94 steps round. Across the tube, whose whole thickness is less than the chord, three or four points are enough. That is about 94 · 4 · 2 = 750 triangles.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| tube radius | triangles | time for the mesh |
|---|---:|---:|
| 1 | 42,752 | 0.03 s |
| 0.1 | 44,974 | 0.07 s |
| 0.03 | 56,196 | 0.11 s |
| 0.01 | 160,382 | 0.40 s |
| 0.003 | 512,772 | 1.7 s |
| **0.001** | **1,571,070** | **7.8 s** |

A straight pin with radius 0.001 needs 12 triangles at the same chord.

Two of my cases with even thinner rings, at a chord of 0.0002 times the body's diagonal:

- ring R10 with tube 3, hollowed with a wall of 2.9999, which leaves a tube of 0.0001 inside: stopped after 120 s;
- ring R5 with tube 2, all faces moved in by 1.9999: 79 s.

Both bodies are built in milliseconds; the time goes into the mesh.

## Where

The [notes on the grid](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/curved.rs#L20-L26) say that a row's step is at most [`WIDE`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-tess/src/curved.rs#L96) = 1.5 row spacings. The rows lie across the tube, so their spacing is a share of the tube's thickness. That share then limits the step round the ring, where the chord would allow a step ten thousand times as long.

## Suggested steps

1. Take the two directions apart: the step across the tube from the tube's radius, the step round the ring from the ring's radius plus the tube's.
2. Scale the plane in which the triangles are made by these two steps, so that `WIDE` compares like with like. A long, thin triangle is right here: the surface hardly bends along it.
3. As a stopgap, mesh a ring whose tube is thinner than the chord as a band of quads, without the grid.

## Done when

- The number of triangles stays below a few thousand for tube radii from 1 down to 0.001 at the same chord.
- Both cases above are meshed in well under a second.
- The chord error stays within what was asked for, and thick rings keep their meshes.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a4_hollow -- --only ring
```

## Related

I found no issue on the number of triangles of thin rings.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

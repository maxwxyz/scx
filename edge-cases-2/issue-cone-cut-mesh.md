No display mesh for a cone that is cut at a slant, depending on the cone's seam and the chord

## What happens

Cut a cone stump along a slanting plane and keep one of the two parts. The solid is right, and with a coarse chord it can be shown. With a finer chord, from 0.01 mm down, the display mesh is refused for many of these bodies. Which ones depends on the angle of the cone's seam. Cylinders and cones with nearly the same radius at both ends are not affected.

![Cone stump cut along a slanting plane, both parts](https://raw.githubusercontent.com/maxwxyz/scx/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2/images/cone-cut-no-mesh.png)

## Smallest example (mm)

- Cone stump standing at the origin: radius 5 at the foot, 1 at the top, 8 high.
- The plane z = 4 + 0.5 x. Keep the part under it, or the part over it.
- `tessellate` with chord 0.01 or finer.

## Expected

A closed mesh. The bodies are right: 199.502627 mm³ under the plane and 60.202365 mm³ over it, full check clean.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

Number of seam angles without a mesh, out of 24 (every 15°). The error is `Defect(Refinement)` on the cone's face each time.

| stump | part | chord 0.05 | 0.02 | 0.01 | 0.005 | 0.002 | 0.001 |
|---|---|---:|---:|---:|---:|---:|---:|
| R5 to R1, 8 high, z = 4 + 0.5 x | under | 0 | 0 | **14** | **10** | **12** | **14** |
| | over | 0 | 0 | 0 | 0 | **23** | **24** |
| R5 to R2, 8 high, z = 3 + 0.5 x | over | 0 | 0 | **8** | **8** | **10** | **10** |
| R5 to R2, 8 high, z = 4 + 0.5 x | over | 0 | 0 | 0 | **6** | **6** | **8** |
| R10 to R5, 20 high, z = 8 + 0.5 x | under | 0 | 0 | 0 | 0 | **2** | **6** |
| | over | 0 | 0 | 0 | 0 | 0 | **24** |
| R10 to R7, 20 high, z = 8 + 0.5 x | over | 0 | 0 | 0 | 0 | **12** | **4** |
| R5 to R4 and cylinder R5, 8 high, z = 4 + 0.5 x | both | 0 | 0 | 0 | 0 | 0 | 0 |

Over a grid of planes (z = c + k x with c from 2 to 6 and k from 0.1 to 1, twelve seams, both parts, 600 bodies for each stump):

| stump, 8 high | no mesh at chord 0.05 | at 0.01 | at 0.002 |
|---|---:|---:|---:|
| R5 to R0.5 | 0 | 42 | 185 |
| R5 to R1 | 0 | 50 | 169 |
| R5 to R2 | 0 | 6 | 103 |
| R5 to R3 | 0 | 2 | 22 |
| R5 to R4 | 0 | 0 | 0 |
| cylinder R5 | 0 | 0 | 0 |

## Where

For a cone, [`cone_rows`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-tess/src/curved.rs#L5473) lays rows of points far apart, in steps of a radius ratio. That is enough for the chord as long as the rims are level. The rim of a slanting cut runs through the space between two rows, and its points are joined to rows many steps away. The triangles that miss the chord get a new point in their middle, round after round, and this front moves round the face without coming to an end within [32 rounds](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-tess/src/curved.rs#L80).

The same effect is known for meshes shaped to a smallest angle. The code [a few lines further down](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-tess/src/curved.rs#L5474-L5484) describes it and lays closer rows with `cylinder_rows` there, but only there. With a smallest angle of 10° or 25° the cuts at z = 4 + 0.5 x all have a mesh (stumps R5 to R1, R2 and R4 and the cylinder, both parts, twelve seams, chords 0.1 to 0.01).

## Suggested steps

1. Take `cylinder_rows` for every cone that has rows of its own, not only for shaped meshes. I tried this by dropping `s.shape.is_some()` from [that condition](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-tess/src/curved.rs#L5482): both tables above then have no failure at all. On a cone cut like this the mesh gets about 1.5 times as many triangles.
2. To keep level cones as light as they are, do so only where a rim of the face is not level, that is where its height on the cone changes by more than a row.
3. Do not take `cylinder_rows` for cylinders and nearly straight cones too. I tried that as well, and those then fail with `Defect(Duplicate)`.
4. Tests: the first table.

## Done when

- Every cell of both tables is 0.
- A cone stump with level ends keeps its number of triangles.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- cone-cut
```

## Related

#702 is a round on joined cylinders without a mesh, #643 and #644 are bodies with a touching point. None of them has a cone, and here nothing touches.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

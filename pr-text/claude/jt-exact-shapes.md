scx-jt: read exact shapes as a neutral model

Part of #432 (step 4). Stacked on `claude/jt-write-meshes`, which is stacked on `claude/jt-structure`.

**Draft until a maintainer accepts the terms of the JT reference** (#436, decision 6).

## What changes

- `Exact::read` turns a segment of type 17 (XT data) into a `scx_cadir_model::Model`, which `scx-cadir` builds into a body with checks.
- It reads planes, cylinders, cones, balls, rings and B-spline surfaces, with lines, circles, ellipses, B-splines and pieces of them as edges.
- Any other surface or curve (blends, offsets, intersection curves, tolerant edges) stands in the model as `Other` with its name. `scx-cadir` then refuses the faces that need it.
- `Exact::face_groups` gives the faces in the order of the mesh's face groups.
- `Exact::compare` reports a shape whose vertices lie outside the box of the part's mesh by more than the stated tolerance.

Written from the description in Annex F only.

## Decisions to look at

The reference leaves these open or contradicts itself. `docs/research/113-jt.md` has the full list.

- **Unit:** coordinates are taken in the unit the caller gives, which the reference suggests with the part's unit property. Annex F itself names no unit. If files hold another unit, `Exact::compare` reports it.
- **Schemas:** the reference describes the nodes of schema 32101. Other streams are read where their own description adds up to those nodes, and refused otherwise.
- **B-spline surfaces:** the order of the control points is not stated. v is taken to run first.
- **Cones:** the loops of a face decide which side its normal is on, since they have the face on their left.
- Whole balls and rings have no bound in the stream. The model gets a pole or two seam circles.

## Limits

- No XT data from another program was at hand. The tests make their own streams, node by node and apart from the reader's layouts.
- Not read: wire and general bodies, bodies shared between parts (type 30), parts with a scale factor, face colours.
- `Structure::read` still lists type 17 segments as not read. The caller asks for the shape.

## Checks

On 595ffeff, which has the corrected hash of `claude/jt-structure` merged in:

- `cargo xtask lint`: passed.
- `cargo test -p scx-jt`: 36 passed. Bodies are built by `scx-cadir` and measured: a block, a cylinder, a frustum, a ball, a ring, a cylinder cut aslant, a block with a round hole inside, and a block with B-spline edges and a B-spline face. For the cylinder, its 72-sided mesh lies within the stated tolerance of the exact shape. A stream cut off or changed at every byte does not panic.

On 23f84848, before that merge and not run again since:

- `cargo test -p scx-epoch`: 8 passed.
- `cargo check -p scx-jt --target wasm32-unknown-unknown`: passed.

Not run: the tests of the other crates and the differential tests.

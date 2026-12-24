scx-jt: write parts, instances and meshes as JT

Part of #432 (step 3). Stacked on `claude/jt-structure`, which has to land first.

**Draft until a maintainer accepts the terms of the JT reference** (#436, decision 6).

## What changes

`write::write` writes a version 10.5 file: parts, nested assemblies, instances, colours, names, a unit, the stated chord tolerance and one level of detail with normals and face groups. Integers are stored uncoded (codec 0) and no segment is compressed. The same input gives the same bytes, since identifiers are made from the contents.

## Please read: other programs may not accept these meshes

The format stores triangles only through its topology coder. The reference's text does not describe that coder in full: it says the fields work only together with "the exact coder implementation", which is a listing in Annex D that this work may not use. Open are, among others, which of eight arrays a face's degree goes in, how 16-bit values are hashed, and the key under which a node names its shape segment. `docs/research/113-jt.md` lists all of them with the convention chosen for each.

To depend on as few of these as possible, each triangle is written as a closed piece of its own. That avoids the open questions about queue order and split faces. The price is size: three points for each triangle rather than about half a point.

So the round trip shows that the file holds what was written, not that another program reads it. A file from outside would settle the open points. So would a person who may read the listings and writes the missing rules down in words.

Annex D also names US patent 7,098,916 beside the coder. The reference's terms grant no patent rights.

## Limits

- Points go through `f32`, the only number type the format has for them.
- `Structure::read` still lists mesh segments as not read. The tests read the triangles back with a small reader of their own.
- Edges of a mesh are not written.

## Checks

On 6635abaf, which has the corrected hash of `claude/jt-structure` merged in (the files written before carried wrong check sums):

- `cargo xtask lint`: passed.
- `cargo test -p scx-jt`: 24 passed. They include the issue's cases: the 20 × 10 × 5 block in two places (1 part, 2 instances, 12 triangles, 1000 mm³, 700 mm²) in millimetres and inches and in both byte orders, the 72-sided cylinder (284 triangles, 9412.820 mm³, the same points in single precision), colours on instances, and the same bytes when written twice.
- By hand, not committed: a file written by this branch, the block in two places with normals, was read by `claude/jt-meshes` at 316fefe4 without a finding: 12 triangles, 700 mm², 1000 mm³. Both sides use the conventions of `docs/research/113-jt.md`, so this does not show that another program agrees.

Not run: the tests of the other crates and the differential tests.

scx-jt: read triangle meshes at each level of detail

Part of #432 (step 2, second half). Stacked on #440: base `claude/jt-structure` at b67e0195. Contains `claude/jt-decoders` by merge. Head: `claude/jt-meshes` at 316fefe4.

**Draft until a maintainer accepts the terms of the JT reference** (#432, #436 decision 6).

## Read this first: meshes from other programs are expected to be refused

JT stores triangles through a topology coder. The reference describes the idea and the arrays in words and says that they describe a mesh only together with "the exact coder implementation", which is a listing we may not use. The missing rules are filled in here by rules of our own. A file from another program will most likely be refused with `Unsupported::Topology`. That is by design: a mesh is given only when every array is used up, both ways round every point agree, and the hashes and counts the file states fit.

To read files from outside, one of these is needed: a JT file with free terms to test against, or a person who may read the listings and writes the missing rules down in words for somebody else to code. The rules sit in `topology.rs`, each in one place. The full list is in `docs/research/113-jt.md`.

## What changes

- `ShapeMesh::read` and `Component::meshes`: the triangles of a shape segment as `scx_tess_model::Mesh`, in millimetres, with normals, colours, face groups as faces, the level of detail, and how far quantising may have moved a point. Polygons are cut into triangles.
- `topology`: the topology decoder.
- Packed segments are now unpacked, so a packed scene graph reads. The test that expected "not supported yet" is replaced by one that reads it.
- **Fix to #440:** `hash::words` added the number of words where the published function adds the number of bytes. #441 uses that function, so its files carry wrong hashes until this is merged; the reader here refuses them.
- `docs/research/113-jt.md`: the rules chosen, and what each part is tested against.

## Decisions

Ours, because the reference is silent:

- the array a point's degree is in is numbered by how many points were already known at the polygon, at most 7
- points leave the queue in the order they entered it
- a point met again is marked by degree 0, with its number and the place round it in the two split arrays; the text has the position count in the queue instead
- the lowest bit of a mask is the first polygon's
- the flags' 16-bit values may be hashed one or two to a word; either is accepted

Others:

- where the reference contradicts itself on whether unquantised normals and colours are held as steps, the reading whose hash fits is taken
- unquantised colours whose hash does not fit are kept and reported (`Finding::ColourHash`): the printed formula for it reads past its data
- normals that mostly point into the solid are reported (`Finding::NormalsAgainst`)
- a file without normals gets the triangles' own

## Limits

- Texture coordinates, point flags and auxiliary data are not read; a finding says so.
- Lines, points, primitives and empty shapes are named in the error, not read.
- A polygon of more than 4096 corners is refused.
- The values a segment may give are capped by its size, by `Limits::mesh` and by `Limits::unpacked`. Rings longer than Euler's formula allows are refused before memory is taken.

## The issue's checks for meshes

- block 20 × 10 × 5 mm in two places: 1 part, 2 instances, 12 triangles, 1000 mm³, 700 mm², in millimetres and inches and in both byte orders
- cylinder ⌀20 × 30 with 72 sides: 284 triangles, 9412.820 mm³, the same points
- nine packets inside one another: refused
- every cut-off and four changes of every byte: no panic

These files are made by a test encoder that follows the same rules as the decoder. **They show that the two fit together, not that another program's file reads.** Rings with a hole through them, open sheets, several pieces and points on more than 64 triangles are covered in the same way.

## What rests on the JT reference

Siemens' JT File Format Reference 10.6, revision D; terms and method as in the decoders' PR. From it: the layout of shape segments (§6.1, Figures 85 to 94), the bits that say what is at a point (Table 45), the types of a triangle set's and a polygon set's data (Annex A), the order in which arrays are hashed (§6.1.4), the arrays at the points (§10.2.3 to §10.2.6), and the text, without the listings, of Annex D. No text, table or listing of it is in the repository.

## Patents

The terms grant no patent rights. Annex D names **US patent 7,098,916** beside the topology coder, as a similar method from which it says its own differs. The code this touches is `topology.rs` and the test encoder `tests/coder.rs`. Nobody has assessed the patent; that is for a maintainer.

## Checks that ran

On 316fefe4:

- `cargo clippy -p scx-jt --all-targets -- -D warnings`: passed
- `cargo test -p scx-jt`: 51 passed
- `cargo test -p scx-epoch`: 8 passed
- `cargo doc -p scx-jt --no-deps` with warnings denied: passed
- `cargo xtask lint-static`: passed

On b2b82b2d, which differs from it only in docs and doc comments:

- `cargo xtask lint` (Clippy over the workspace's default members and `scx-difftest`): passed
- by hand, not in the repository: merged with #441 at 99322911, the block and the cylinder written by its writer read back in both units and byte orders

The merge with #441 conflicts in `lib.rs` alone; keep both sides.

Not run: `cargo xtask tests` over the whole workspace, and `cargo nextest`, which is not installed here.

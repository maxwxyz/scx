scx-jt: read the structure of JT files

Part of #432 (step 1). Base: `main`.

**Draft until a maintainer accepts the terms of the JT reference** (page ii of the JT File Format Reference 10.6, revision D; #436, decision 6). The terms allow programs that write JT and programs that interpret it, ask for a copyright notice, forbid copying the document and grant no patent rights. The notice is in `NOTICE` and in the crate's documentation.

## What changes

A new crate `scx-jt`, on the standard library and `scx-num`:

- `File::open` reads the header and the contents. Every offset, count and size is checked against the file before memory is taken.
- `Structure::read` gives parts, assemblies and instances with names, placements in millimetres, colours, units and properties. A part placed many times is one component with many occurrences.
- Every segment that is not read is listed by type and size, among them ULP, STT, LWPA and STEP shapes.
- A file that names no unit gives a finding, not a guess.
- `hash` holds Bob Jenkins' published hash, which the two follow-up branches both need. Commit 1596a689 corrects it: it counted words where the published program counts bytes.
- `docs/research/113-jt.md` records what the reference settles, where it contradicts itself and what it leaves open.

The crate is written from the description only. The program listings of Annexes B to D were not read.

## Decisions to look at

- The reference gives two readings of what an element's length counts. The reader takes the first reading by which a segment's elements add up to its size.
- A placement's lengths are in the unit in effect at its node, or else in the unit named first below it.
- A scene graph past the limits on depth or visits is cut there, with a finding.
- The crate stands after `scx-cadir` in `layers.txt`, so that later steps can test exact shapes against it.

## Limits

- No JT file from another program was at hand. All test files are made by the tests.
- Segments packed with LZMA2 are refused as not supported, so most files from other programs will not open yet. Step 2 adds the decoder.
- Meshes, exact shapes and PMI are listed, not read. Textures, lights and other attributes are reported as not read.

## Checks

On 1596a689:

- `cargo xtask lint`: passed (format, Clippy with warnings denied, layers, headers).
- `cargo test -p scx-jt`: 18 passed. They hold the hash to values of the author's public-domain `lookup2.c`, compiled and run, and cover both byte orders, inches in either letter case, a missing unit, one red and one blue instance, contents past the end of the file, unread segments, and a file cut off or changed at every byte.

On b67e0195, before the correction of the hash and not run again since:

- `cargo test -p scx-epoch`: 8 passed.
- `cargo check -p scx-jt --target wasm32-unknown-unknown`: passed.

Not run: the tests of the other crates and the differential tests.

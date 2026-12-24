scx-step: read tessellated faces, shells and solids, and place them beside the bodies

Part of [tangency-labs/scx#419](https://github.com/tangency-labs/scx/issues/419): points 1 to 4. Points 5 and 6 follow in `claude/step-tessellated-items`, writing (point 7) in `claude/step-tessellated-write`, both stacked on this branch.

Branch: `claude/step-tessellated-solids`, based on `main` at 3e3dc893.

## What changes

Until now `scx_step::tessellated` read `TRIANGULATED_SURFACE_SET` only, by a call of its own, and `import` never mentioned meshes. A file that holds its part as a tessellated solid came back as "the file lists no body".

- `TRIANGULATED_FACE`, `COMPLEX_TRIANGULATED_FACE` (strips and fans), `TESSELLATED_SHELL` and `TESSELLATED_SOLID` are read. `pnindex` is resolved, so faces can share one `COORDINATES_LIST`.
- `import` returns them in `Import::meshes`: name, kind, representation, the exact entity the file links them to, colours (the item's, each face's, else those of the linked exact entity), layers, visibility, and the mesh in millimetres with the face of every triangle and the file's normals.
- `TessellatedMesh::closed` says whether the triangles weld into a closed mesh within the document's resolution. Nothing is repaired: a face 1 micrometre off leaves the mesh open.
- `ProductTree::meshes` places them as `ProductTree::placed` places bodies: once for each use of a part, through mapped items, and scaled where a part and its assembly differ in length unit.
- A mesh that does not read keeps its place in the list with its error. The other meshes and all bodies are read as before.
- A file with meshes only gives the warning `OnlyMeshes` in place of `NoBodies`.

New code is in `src/tessellated/{facets,item,placed,soup}.rs`. No new dependency.

## Decisions to check

- **Limits hold for the whole file**, not for each item: 1,000,000 points and 2,000,000 triangles. Faces are first checked and counted, and memory is taken only for a count that fits, because a short file can list one face many times. An item past the budget is `TooMany`.
- **A mesh stays a mesh.** It is its own type, not `scx_tess_model::Mesh`, whose invariants a file does not promise, and it never becomes a body.
- **Triangles with a repeated index are kept** in `TessellatedMesh` (strips are stitched with them, and the recommended practice counts them) and left out when welding. `tessellated()` and `mesh()` refused such a surface set before; they weld it now.
- **One bad face refuses its item**, and the error names the face. A solid with a hole nobody mentions would be worse.
- **The tessellated edges and vertices of a solid or shell are passed over**: they repeat points of its faces.
- **A missing length unit refuses the mesh, not the file**, unless the caller gave units to assume.
- **Meshes have their own limit of 10,000 placements**, so bodies are placed exactly as before.
- Drawn annotations (`TESSELLATED_ANNOTATION_OCCURRENCE`) are not listed as meshes.

## An existing assertion changed

`tests/extras.rs`, `bad_indices_counts_and_kinds_are_refused`, used `TRIANGULATED_FACE` as its example of a kind that is not read. It is read now, as the issue asks, so the example is `CUBIC_BEZIER_TRIANGULATED_FACE`.

## Limits

- Curve and point sets, wires, geometric sets, repositioned items and `COMPLEX_TRIANGULATED_SURFACE_SET` are still `Unsupported` here; the next branch reads them. Cubic Bezier faces are not planned.
- In the NIST file the shell #25216 is read, but no part lists it as its shape, so it has no placement.
- `scx-p21` refuses any file with fewer than 4 bytes for each parameter. A file made up almost only of small meshes with coordinates rounded to 0.1 mm comes to 3.0 to 3.5 (measured on generated grids of 10 x 10 and 30 x 30) and is refused before this code sees it. That limit bounds the parser's memory and is not touched here.

## Checks

NIST `nist_ftc_08_asme1_ap242-e1-tg.stp`, against numbers an independent script read from the file: solid #11436 has 272 faces and 3,388 triangles, is closed, and has a volume of 503,280.820 mm3 and an area of 191,437.912 mm2. The test reads the file only where `SCX_CORPUS_CACHE` is set.

Tests of the issue's other cases: a box in millimetres and in inches, strips over `pnindex`, a strip and a fan of 6 points (4 triangles each, all facing one way), an open box, a part used twice, a part in inches in a millimetre assembly, and 2,000,001 claimed triangles, by one face and by one face listed many times in a file under 100 kB.

| Check | Commit | Result |
|---|---|---|
| `cargo fmt --all --check` | 1c52796a | passed |
| `cargo clippy -p scx-step -p scx-p21 --all-targets -- -D warnings` | f0ceaf51 | passed |
| `cargo test -p scx-step --test tessellated`, with the NIST file | 58568504 | 24 passed |
| `cargo test -p scx-step --test extras --test products --test sc_b19_step --test synthetic` | ef98a31e | 105 passed, 1 ignored (ignored on `main` too) |
| `cargo metadata --locked` (workspace and `crates/scx-lab`), `cargo xtask lint` | 58568504 | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | 58568504 | passed |
| `cargo test -p scx-p21` | 58568504 | 120 passed |
| `cargo test -p scx-step --lib` and every test file but the two `coil_groove_tip` ones, with the NIST files | 58568504 | 856 passed, 7 ignored |
| `cargo test -p scx-step --test coil_groove_tip_chamfer` | 58568504 | 2 passed, 3 ignored |
| `cargo test -p scx-step --test coil_groove_tip_feet` | 58568504 | 2 passed, 1 ignored |

This pull request ignores no test: every ignored one is ignored on `main` too.

In the first run of `--lib` and the test files three tests of `tests/write/pmi.rs` failed, as the corpus folder held one of the 16 NIST files they count. With all files fetched (`cargo xtask corpus fetch nist-pmi`) the same binary of `--test write` passes all 60.

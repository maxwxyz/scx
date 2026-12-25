scx-step: write meshes as tessellated solids and shells

Closes [tangency-labs/scx#419](https://github.com/tangency-labs/scx/issues/419): point 7, the last one. Points 1 to 6 are in the two pull requests below this one.

Branch: `claude/step-tessellated-write`, stacked on `claude/step-tessellated-items`, which is stacked on `claude/step-tessellated-solids`. `claude/step-export-omitted` (tangency-labs/scx#422) at a20d18af, and `claude/step-export-edition` with it, is merged in, as both change `WriteOptions` and `Written`. Meshes ask for no later edition of AP242: edition 1 has the entities they are written with. All four have to land first.

## What changes

- `WriteOptions::meshes` (or `with_meshes`) takes meshes for the parts. It is empty by default, and then the file has no tessellated entity.
- A mesh is one `TESSELLATED_SOLID` where its triangles close, else one `TESSELLATED_SHELL`, with one `TRIANGULATED_FACE` for each face and one `COORDINATES_LIST` for all of them. It is in a `TESSELLATED_SHAPE_REPRESENTATION` related to the part's shape as the exact bodies are.
- Beside an exact body, the mesh names the body's solid or shell, and each face its `ADVANCED_FACE` (CAx-IF Recommended Practices for 3D Tessellated Geometry 1.1, section 5.4.5). A reader finds the exact surfaces and colours there.
- A mesh can stand alone too. A file of meshes only is no longer refused as `WriteError::Nothing`.
- `Mesh::of_body` takes what a tessellation gives (points, triangles, their faces and normals). `Mesh::of_import` takes a mesh a file gave. `Mesh::new` takes faces of triangles.
- A mesh and each of its faces can have a colour, and a mesh can be on a layer. Normals are written as none, one for a face, or one for each point and normal of a face.
- `Written::meshes` gives the entity id of each mesh.

New code is in `src/write/mesh.rs`. No new dependency: `scx-step` does not tessellate, the caller does.

## Decisions to check

- **The mesh is closed or not by the test the reader uses**: points at the same place are joined, no gap is. A box with one face 0.001 mm off is a shell.
- **The mesh of a surface body is a shell even where it closes**, as the body has no material.
- **The item has no link where it is not clear which one is meant**: a body of several solids, or an open mesh of a solid body. The faces keep theirs.
- **A mesh that cannot be written refuses the file** with `WriteError::Mesh`, which has the mesh and the cause: a part, body or face that is not there, no triangles, an index out of range, a coordinate that is not a number or is 1e9 mm or more, or a wrong number of normals.
- **The limits are those of the reader**: 1,000,000 points and 2,000,000 triangles in a file, and 1,000,000 points of a face, where a point counts for each normal the face has there. A face of more, such as one of 333,334 triangles with three normals of their own each, is refused and not split, so that a face of the body stays one face of the mesh.
- **A mesh has its body's colour written on it where its link does not lead to that**: the mesh of a surface body, which is tied to the shell while the colour is on the surface model, and one with no link. A colour of the mesh's own goes before it.
- **A normal of no length is written as the first good one of its face.** A face without any good normal has none in the file.
- **A mesh of a part the root does not reach is left out with the part**, not checked and not counted. One for a part that is not in the list is refused all the same.

Three fixes to reading came out of the review of this pull request. They are in the code of the pull request below, which is reviewed already, so they are here:

- **What a solid or set has is not lost with it.** An item listed beside a solid, shell, wire or set that has it is no mesh of its own. Where that one then does not read, as the meshes before it left too few points or triangles, `import` lists the file once more without it: the items beside it are read, listed and placed. What was read stays as it is, so nothing is there twice.
- **The limit of coordinates (1e9 mm) holds after the placement of a repositioned item too.** Past it the item is refused before anything is counted. Looked at is the box around its coordinates list, not each point.
- **`ImportReport::assumed` is in the order of representation ids** with the meshes in it, and `tessellated::read` gives the layers of a mesh each time it is asked for.

## Limits

- An item that a rotation puts within a factor of 1.7 of the limit of coordinates (577 km to 1,000 km from the origin along an axis) can be refused though all its points are within: a corner of its box is not.
- `scx_step::read` followed by `tessellated::read`, without `import`, reads what `read` lists and does not list again.
- Polylines, points and sets are not written. `Mesh::of_import` takes the first layer of a mesh that is on several.
- The representation holds tessellated items only, as edition 1 of AP242 demands (section 4.1 of the practice). Validation properties for tessellated geometry are not written.
- **`scx-p21` does not read some of these files back.** Its parser refuses a text of fewer than 4 bytes for each parameter, and a mesh of short coordinates is denser. Measured: flat grids of 10 x 10, 30 x 30 and 100 x 100 points with coordinates such as `10.` are refused, one of 300 x 300 points 0.1 mm apart is read. The files are valid; the same limit refuses such files by other programs. A test in `scx-p21` checks the exact number, so this pull request does not change it.

## Review findings

At 267e79bf, all three fixed in 025d9509, each with a test that failed before:

- 5052270574 (a face of many normals is written with more points than the reader takes): refused as `MeshCause::TooMany` now. Test: `a_face_of_more_points_with_a_normal_than_a_file_may_have_refuses_the_file`, at the limit and one triangle past it.
- 5052270577 (meshes of parts that are not exported are checked and counted): they are passed over now. Test: `a_mesh_of_a_part_the_root_does_not_reach_is_left_out_with_it`, with a mesh of no faces and one of 1,000,000 points.
- 5052270579 (the colour of a surface body is lost for its mesh): the mesh is written with it now, also where it has no link. Test: `a_colour_of_the_body_that_the_link_does_not_have_is_the_mesh_s`.

At 025d9509, all fixed in 3aa84a21, each with a test that failed before:

- 5052649038 and 5052696486 (coordinates past the limit after the placement): refused for faces, curves and points, and nothing is counted for them. Test: `a_point_put_too_far_out_is_refused_and_leaves_the_points_to_the_next`.
- 5052649043 and 5052696490 (an item beside a solid or set that does not read after all is in no mesh): read, listed and placed by itself. Tests: `a_face_beside_its_solid_is_placed_with_it_where_the_points_do_not_suffice_for_that`, with a set, the solid in it and faces of that, of which as many read as the points suffice for and none twice; and `an_item_beside_a_set_that_is_not_looked_through_is_not_lost_with_it`.
- 5052649049 (a mesh asked for twice has its layers once): `a_mesh_asked_for_twice_has_its_layers_each_time`.
- 5052696482 (assumed units out of order): `the_lengths_assumed_are_by_representation_whatever_they_are_for`.

At 3aa84a21, fixed in 66e125c8:

- 5052863676 (the mesh of a face that two regions share names the copy without its colour): it names the first `ADVANCED_FACE` written for the face now, the one that has the colour. Test: `a_mesh_of_a_face_of_two_regions_has_the_colour_of_that_face`, with two blocks that share a wall. It failed before.

## Checks

Tests in `tests/write/mesh.rs` write a file and read it back: a cylinder beside its exact body with every link, corner and normal compared, a box alone and used twice in an assembly, open meshes, a sheet, colours and layers written from a mesh that was read, and each refusal. The solid of the NIST file `nist_ftc_08_asme1_ap242-e1-tg.stp` (272 faces, 3,388 triangles), written and read again, has the same corners to the bit, the same normals within 1e-14, and the same names and colours.

Measured once, not kept as a test: a mesh of 1,000,000 points and 1,996,002 triangles with one normal is written in 5.4 s (82 MB) and reads back whole.

| Check | Commit | Result |
|---|---|---|
| `cargo test -p scx-step --lib --test tessellated --test products --test write`, with the NIST files | 66e125c8 | 161 + 100 + 19 + 91 passed |
| `cargo xtask lint` (with the format check), `cargo clippy --workspace --all-targets -- -D warnings` | 66e125c8 | passed |
| `cargo test -p scx-step --lib` and every test file but the two `coil_groove_tip` ones, with the NIST files | 3aa84a21 | 971 passed, 7 ignored |
| `cargo test -p scx-step --test coil_groove_tip_chamfer` | cb1bdb17 | 2 passed, 3 ignored |
| `cargo test -p scx-step --test coil_groove_tip_feet` | cb1bdb17 | 2 passed, 1 ignored |
| `cargo test -p scx-p21` | 3aa84a21 | 120 passed |
| `cargo metadata --locked` (workspace and `crates/scx-lab`) | 3aa84a21 | passed |

After 3aa84a21 came one commit, 66e125c8, which changes the link of a written mesh face alone.

The two `coil_groove_tip` tests take over 15 minutes each and were not run again after cb1bdb17. What came since changes the reading and writing of tessellated items and what the report says of assumed units, not how a body is read or built.

On `main` at f61b022f the branch has two conflicts. One is that of the two pull requests below, in the imports of `crates/scx-step/src/read.rs`. The other is in `crates/scx-step/tests/data/NOTICE`, where both sides add a paragraph at the same place; both stay.

final: 66e125c8

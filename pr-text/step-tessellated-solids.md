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

New code is in `src/tessellated/{facets,held,item,placed,soup}.rs`. No new dependency.

## Decisions to check

- **Limits hold for the whole file**, not for each item: 1,000,000 points and 2,000,000 triangles. Faces are first checked and counted, and memory is taken only for a count that fits, because a short file can list one face many times. An item past the budget is `TooMany`.
- **A mesh stays a mesh.** It is its own type, not `scx_tess_model::Mesh`, whose invariants a file does not promise, and it never becomes a body.
- **Triangles with a repeated index are kept** in `TessellatedMesh` (strips are stitched with them, and the recommended practice counts them) and left out when welding. `tessellated()` and `mesh()` refused such a surface set before; they weld it now.
- **One bad face refuses its item**, and the error names the face. A solid with a hole nobody mentions would be worse.
- **The tessellated edges and vertices of a solid or shell are passed over**: they repeat points of its faces.
- **A missing length unit refuses the mesh, not the file**, unless the caller gave units to assume.
- **Meshes have their own limit of 10,000 placements**, beside the 10,000 of bodies. Reaching one does not end the other, and each has its warning.
- **A face listed beside a solid or shell that has it is not a mesh of its own**, in the list of meshes and where the tree places them. Whether the solid has it is looked up, with a limit of 2,000,000 look-ups in a file. Past that no face is dropped: it stays a mesh, and the warning `FacesNotCompared` says that some may be there twice.
- **A shape that lists a mesh in two length units has it twice**, once in each, as the two have different sizes. The same holds for a `MAPPED_ITEM` listed in two units, whose target is in the unit of each. A face is left out only beside a solid of its own unit. Which of the two the file means is not for the reader to decide. For bodies nothing changes: the first one counts, as on `main`.
- **Two length units are one only where a rounding is between them**: 1 part in 10^12, which moves no point a mesh can have by 0.001 mm. A foot of 304.8 mm and one of 12 inches are one unit then, though an `f64` has them a bit apart.
- **A mesh needs a length unit only**, where it is read and where it is placed. A context without an angle unit still leaves the bodies it lists unplaced, as on `main`, where another one reads them, but not the meshes beside them.
- **`ImportReport::assumed` has every representation that lists a body, a mesh or a mapped item and whose length unit was assumed**, also one that only places what another representation lists first. One that lists only the placements of an assembly's components is not in it, as on `main`. The entry has the angle unit of the file where it names one.
- Drawn annotations (`TESSELLATED_ANNOTATION_OCCURRENCE`) are not listed as meshes.

## An existing assertion changed

`tests/extras.rs`, `bad_indices_counts_and_kinds_are_refused`, used `TRIANGULATED_FACE` as its example of a kind that is not read. It is read now, as the issue asks, so the example is `CUBIC_BEZIER_TRIANGULATED_FACE`.

## Limits

- Curve and point sets, wires, geometric sets, repositioned items and `COMPLEX_TRIANGULATED_SURFACE_SET` are still `Unsupported` here; the next branch reads them. Cubic Bezier faces are not planned.
- In the NIST file the shell #25216 is read, but no part lists it as its shape, so it has no placement.
- A layer or an `INVISIBILITY` that the file gives a single face of a solid is not in the mesh; `presentation()` has it. Exact faces are treated the same.
- A shape written in thousands of representations that are related to one another is slow to read: the related ones are searched for again at each use of the part. 500 of them in a part used 100,000 times (a file of 56 kB) take 6 s. The search is the code of `main` and is not touched here.
- `scx-p21` refuses any file with fewer than 4 bytes for each parameter. A file made up almost only of small meshes with coordinates rounded to 0.1 mm comes to 3.0 to 3.5 (measured on generated grids of 10 x 10 and 30 x 30) and is refused before this code sees it. That limit bounds the parser's memory and is not touched here.

## What changes for bodies

- A length unit assumed to place a body in a second representation, or by a mapped item, is in `ImportReport::assumed`, and an SI prefix STEP does not define is warned of there too. `main` scaled the body and said nothing.
- `presentation()` goes by entity id over all DATA sections, as its documentation says of the layers: of two looks of one item the first by id counts. In a file of one section nothing changes.

Two limits of the product tree changed too, both in files that go past them:

- A body that a shape lists twice (in two related representations) counted twice against the 10,000 placed bodies on `main`, though it was placed once. It counts once now, so such a file can place more bodies than before.
- The walk looks at 10,000,000 bodies, meshes and mapped items at most, over all uses of all parts, and says so as `AssemblyLeftOut`. On `main` the limit of bodies ended the walk. Since the meshes have a limit of their own it does not any more, and without a bound of its own a file of 126 kB took 15 seconds (0.05 now).

## Review findings

Each finding but 5050534694 and 5050639069, which were fixed already, was reproduced with a test that failed before its fix.

First round, at 58568504. fd040a80 has what Clippy asked for after these fixes.

- 5050500050 (duplicate meshes use up the placement limit): fixed in fc106fb6. A mesh an instance has already is passed over before the limit is looked at. The same order for bodies: c91a3112.
- 5050500056 (points counted list by list): fixed in 142e3ea4. All lists of an item that are not read yet are counted together before the first is read, so an item refused for its points uses up none of the limit.
- 5050500063 (first representation in file order, not by id): fixed in bde6e6af, for files with several DATA sections. `ListedMesh::representation` and `tessellated()` both use the id order now.
- 5050500066 (faces come back as meshes when the search budget is spent): fixed in f62ba66a, and its fallback replaced in 00ac4048, see 5050597957.
- 5050500075 (`INVISIBILITY` on the new forms of representation): fixed in efee7a0e. It holds for bodies too: a representation written as a complex instance hides them now, which it did not on `main`. A `DRAUGHTING_MODEL` is treated as before.

Second round, at fd040a80.

- 5050534685 (a face listed alone elsewhere is placed beside its solid too): fixed in 2df2537d. The tree decides for each shape: a face is placed where it is listed alone, and not where a solid or shell of the same shape has it, also when the two are in related representations or are mapped together.
- 5050534694 (`INVISIBILITY` on the new forms of representation): the same as 5050500075 and fixed by efee7a0e already. The test `a_representation_that_is_invisible_hides_its_meshes_however_it_is_written` has the edition 2 subtype and the complex instance.
- 5050597949 (the limit of bodies ends the search for meshes): fixed in e8d36216. 18a72964 bounds the longer walk that follows from it.
- 5050597957 (a face is dropped beside a solid that does not have it once the search budget is spent): fixed in 00ac4048. The look-up is exact and cheaper, and where the limit is met nothing is dropped and `FacesNotCompared` says so.
- 5050639069 (standalone faces are dropped when the budget runs out): the same fault as 5050597957, reported at fd040a80 too, and fixed in 00ac4048. The test `a_face_beside_a_solid_that_does_not_have_it_is_a_mesh_after_many_look_ups` has the case of 1,500 solids and 1,500 representations it describes.

Third round, at b27bc6a4.

- 5051004734 (a coordinates list that does not read is converted again for every scale): fixed in 6a7a4b68 with the first of the two corrections proposed. A list is looked through once for its greatest coordinate, and each scale is then one comparison. A list too large in one unit still reads in a smaller one. 100 scales of a list of 600,000 points took 2.3 s and take 0.02 s.
- 5051004730 (a length unit assumed for a second representation is not reported): fixed in 487823a3, for bodies too.
- 5051148429 (a mesh that a shape lists in two units is placed in one only), reported on the next pull request: the code is from this one, so it is fixed here, in c88f2ef3.
- 5051148433 (layers in the order of the sections, not of their ids), reported on the next pull request: fixed here in 0cafe291, in `presentation()` itself.

Fourth round, at c88f2ef3. Each test below failed before its fix.

- 5051398678 and 5051406016 (units far from a millimetre fall together in single precision): fixed in 3e79e4af. The factors are sorted and compared in double precision, so nothing is rounded. With rounded bits as the key there are always two neighbours that round apart. Tests: `units_far_from_a_millimetre_are_told_apart`, `units_a_last_bit_apart_are_one_wherever_they_are`.
- 5051398680 (the bound on coordinates passes at a negative scale): fixed in ddcac51f, by the size of the scale. Only a direct call of `mesh()` can have such a scale; a file cannot. Test: `a_point_too_far_out_is_refused_whatever_the_sign_of_the_scale`, with an infinite scale and one that is not a number too.
- 5051406010 (a mesh in inches is placed 25.4 times too large where a body beside it has no angle unit): fixed in 3e79e4af. Bodies and meshes have length factors of their own. Test: `a_mesh_is_placed_by_its_length_unit_whatever_is_wrong_with_the_angles_of_a_body`, with the context without an angle unit as the first and as the second one.

Fifth round, at 6e793c66 and 63c16bff. Each test failed before its fix.

- 5051494375, reported on the next pull request (factors of 1 and 1.00000005 are one unit): right, 1 part in 10 million was too coarse. Fixed here in 63c16bff with 1 part in 10^12. Test: `units_far_from_a_millimetre_are_told_apart`.
- 5051567441 (two factors a last bit apart at the edge of a unit are two units): fixed in f250f867, and its way changed in 302c6d49, see 5051723647. Test: `units_a_last_bit_apart_are_one_wherever_they_are`.
- 5051564676 (a mapped item listed in two units is placed by one of them): fixed in f250f867. The key has the unit of the representation at every step of the chain. A placement is made of the instance, the mapped items, the origins of their maps, the targets, and the scale of the mesh. The item determines its map and with it the origin; the target and the scale depend on the unit of the listing representation. All of that is in the key now. Test: `a_mapped_item_two_units_list_is_placed_by_each`, with two steps in two units each. Bodies are placed once by an item, as on `main`.
- 5051567444 (`0.0 / 0.0` in a test fails Clippy): fixed in 63c16bff.

Sixth round, at f250f867. Each test failed before its fix.

- 5051723647 and 5051765750 (neighbours chain a unit past its bound): fixed in 302c6d49. This and 5051567441 ask for opposite things, so the comparison has both: a factor belongs to a unit within 1 part in 10^12 of the unit's least factor, and past that only within 4 roundings (9 parts in 10^16) of the one before it. So a factor in between does not join two that are too far apart, and two a last bit apart are never two units. To make a unit twice as wide as the bound takes more than 1,100 representations, each a few last bits from the next. Test: `units_a_last_bit_apart_are_one_wherever_they_are`, with both cases.
- 5051723655 and 5051765758 (a representation that lists mapped items only is not reported): fixed in 302c6d49, for the assumed length unit and the unknown prefix. Tests: `a_length_assumed_for_a_mapped_item_alone_is_said`, `a_prefix_that_is_not_known_is_said_of_a_second_representation_too`.

Reported on tangency-labs/scx#468, about code of this pull request:

- 5051729775 (the NIST test passes when its file cannot be read): fixed in 76d6671b. Only a missing file is passed over; any other error fails the test with the path and the error.
- 5051729757 (`MeshKind` has `COMPLEX_TRIANGULATED_SURFACE_SET` as `Other`): right here, as `Other` is for what is not read, and this pull request refuses that type as `Unsupported`. The next one reads it, and there it is a `SurfaceSet`.

Found by going through the key of the fifth round: since a761ce2d a mapped item that two representations cannot read for two reasons had only the first one said, where `main` says both. Fixed in f250f867. Test: `each_fault_of_a_mapped_item_is_said_once`.

Found by reading the whole change again after the third round for work that is repeated and assumptions that are not said:

- 487823a3: the context of a mesh was read again for each mesh in it. 10,000 meshes in a context of 10,000 units took 16 s, and take 0.04 s; `main` took 0.03 s without reading the meshes.
- a761ce2d: a mapped item that does not read was compared with all warnings each time it was met. 2,000 of them in a part used 100,000 times took 17 s, and take 0.5 s; `main` was stopped after 30 s. No test can fail for this one, as only the time changes.

Found in the second round in the same way: c91a3112 and 18a72964, as above, and b27bc6a4: a coordinates list with a bad point used up the limit of points for the meshes after it.

## Checks

NIST `nist_ftc_08_asme1_ap242-e1-tg.stp`, against numbers an independent script read from the file: solid #11436 has 272 faces and 3,388 triangles, is closed, and has a volume of 503,280.820 mm3 and an area of 191,437.912 mm2. The test reads the file only where `SCX_CORPUS_CACHE` is set.

Tests of the issue's other cases: a box in millimetres and in inches, strips over `pnindex`, a strip and a fan of 6 points (4 triangles each, all facing one way), an open box, a part used twice, a part in inches in a millimetre assembly, and 2,000,001 claimed triangles, by one face and by one face listed many times in a file under 100 kB.

| Check | Commit | Result |
|---|---|---|
| `cargo test -p scx-step --lib` and every test file but the two `coil_groove_tip` ones, with the NIST files | 302c6d49 | 890 passed, 7 ignored |
| `cargo test -p scx-step --test coil_groove_tip_chamfer` | f250f867 | 2 passed, 3 ignored |
| `cargo test -p scx-step --test coil_groove_tip_feet` | f250f867 | 2 passed, 1 ignored |
| `cargo test -p scx-p21` | 302c6d49 | 120 passed |
| `cargo test -p scx-iges`, which reads its files through `scx_step::import` | 302c6d49 | 41 passed |
| `cargo metadata --locked` (workspace and `crates/scx-lab`), `cargo xtask lint` (with the format check) | 302c6d49 | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | 302c6d49 | passed |

The two `coil_groove_tip` tests take over 15 minutes each and ran on f250f867, the last commit but two. After it came 76d6671b, which changes a test only, and 302c6d49, which changes which length units count as one and which units the report names. Neither touches how a body is read.

This pull request ignores no test: every ignored one is ignored on `main` too. On `main` at f61b022f it has one conflict, in the imports of `crates/scx-step/src/read.rs`: the line has to name both `MissingUnits` and `UnitKind`, `use scx_p21::units::{MissingUnits, UnitKind, Units};`. With that line, a merge of 302c6d49 with f61b022f passes `cargo test -p scx-step --lib --test tessellated --test products --test unreadable_units --test sc_b18_step --test sc_b20_step` (388 passed, 1 ignored); that merge is not pushed, and no other test ran on it. The warnings `UnreadableUnit` and `IgnoredUnit` that #437 brought are said there for representations read for a body, not for one that only lists or places a mesh; its assumed unit is in `ImportReport::assumed`.

final: 302c6d49

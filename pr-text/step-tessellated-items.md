scx-step: read tessellated curves, points, wires, sets and repositioned items, and a part's alternative shapes

Part of [tangency-labs/scx#419](https://github.com/tangency-labs/scx/issues/419): points 5 and 6.

Branch: `claude/step-tessellated-items`, stacked on `claude/step-tessellated-solids` (points 1 to 4), which has to land first. `claude/step-tessellated-write` (point 7) and `claude/step-drawn-pmi` (tangency-labs/scx#426) build on this one.

## What changes

**The other tessellated items (point 5)**

- `TESSELLATED_CURVE_SET`, `TESSELLATED_POINT_SET`, `TESSELLATED_WIRE` with its edges and vertices, and `COMPLEX_TRIANGULATED_SURFACE_SET` are read.
- `TESSELLATED_GEOMETRIC_SET` is read with everything in it, sets in sets too. A `REPOSITIONED_TESSELLATED_ITEM` puts its item where it says, and nested ones are composed. Points and normals come out placed.
- `TessellatedMesh` gains `curves` and `points`. Each polyline and point set names its entity, the item that holds it and the exact edge or vertex it stands for.
- A face without a look of its own or of its exact face takes that of the nearest solid, shell or set around it.
- `tessellated::Reader` is public. It reads one item by its entity id, which the drawn PMI needs, as no shape's representation lists those items.

**Alternative shapes (point 6)**, after the CAx-IF Recommended Practices for Alternative Shapes 1.0, section 5

- `ProductTree::shapes` lists each part's shapes with representation, name (such as `LOD_1`) and `alternative`, which says that a `NAME_ATTRIBUTE('alternative shape representation', ...)` marks it. Each `PlacedBody` and `PlacedMesh` says which shape it is from.
- `ProductTree::placed` has the bodies of the main shapes only, so nothing is counted twice. Exact bodies of alternatives are in the new `ProductTree::alternatives`. `ProductTree::meshes` has the meshes of both.
- An alternative has all that the file lists in it. A body or mesh that the main shape lists too is in both, as a part is one shape or the other.

New code is in `src/tessellated/{pieces,lines}.rs` and `src/shapes.rs`. No new dependency.

## Behaviour that changes

A file with exact alternatives used to place them all in `ProductTree::placed`, one on top of the other. They are in `alternatives` now. Files without the mark give the same bodies as before.

## Decisions to check

- **One limit for the whole file here too**: 1,000,000 items of solids, shells, wires and sets, and 1,000,000 corners of polylines and points. Sets can hold each other, so a file of a few kB can describe a billion items. Each item is charged when it is reached, and memory for geometry is taken only after all counts are known.
- **Sets nest 32 deep at most**, as assemblies do (`MAX_ASSEMBLY_DEPTH`). A solid, shell or wire in the deepest one reads. A set that holds itself is refused by the same limit, as `Malformed::Nesting`.
- **An item listed beside the set that has it is not a mesh of its own**, as for the faces of a solid, also where the set has it in further sets. Where a `REPOSITIONED_TESSELLATED_ITEM` puts it at another place in the set, the file shows it twice, so both are read.
- **An edge or vertex is read in a wire or set only**; alone in a representation it is `Unsupported`.
- **`tessellated()` and `mesh()` still answer `Unsupported` for curves and points**: they promise a welded mesh. Of a set that has faces too they read the faces only; `import` and `Reader` give the curves.
- **A `MAPPED_ITEM` copies one shape**, the main one or an alternative, by the rule the part itself is placed by, whether or not the file relates the two. A product is the template of such copies, and not a part of its own beside them, where its main shape is copied. Its alternatives have no placement then. Where only an alternative is copied the product stays a part, so that its main shape is not lost.
- **Where every shape of a part is marked an alternative, the first counts as the main one**, so that the part has a shape.
- **A second shape without the mark is not an alternative.** It belongs to the main shape, as before.

## Limits

- Cubic Bezier faces and edges stay `Unsupported`, and one in a set refuses the set by name.
- Alternative part shapes with a `PRODUCT_DEFINITION` of their own (section 6 of the practice) are not told apart from other parts.
- A layer or an `INVISIBILITY` that the file gives a single item inside a set is not in the mesh; `presentation()` has it.
- Colours of curves are not read. The crate's `Presentation` has surface colours only.

## Review findings

8fefcfc2, abf954cc, fb20e5b5, 69e59304, c3f68af4 and 1bddf8cf merge the review rounds of `claude/step-tessellated-solids` (their findings are listed there). The fixes hold for wires, sets and alternatives here too: main shapes, alternatives and meshes have a limit of 10,000 placements each, and none ends the others (test in 3e2cc192).

At 3e2cc192. Each was checked in the code, and all but the last were reproduced before the fix:

- 5051148429 (a mesh that a shape lists in two units is placed in one only): right, and the code is from the pull request below, so it is fixed there in c88f2ef3 and merged here. A solid or set takes away only what is listed in its own unit, and a mesh listed in two units is placed in each. Tests: `a_face_beside_its_solid_in_another_unit_is_placed_in_that_unit`, `a_mesh_a_shape_lists_in_two_units_is_placed_in_each`, `a_unit_written_in_two_ways_is_one`.
- 5051148439 (every attribute is copied, those too many as well): fixed in 8f38af15. The attributes are looked at in place, for simple and complex instances. An item with 100,000 attributes too many, used 100,000 times by a set that repeats it and by as many solids, took 11.5 s and takes 0.6 s. The test has that file; it cannot fail by its result, only by its time.
- 5051148433 (layers in the order of the sections): fixed below in 0cafe291, in `presentation()`, and merged here. Test: `the_layers_and_the_look_are_by_id_whatever_section_they_are_in`.
- 5051148445 (the limit of nesting refuses a solid in the deepest set): fixed in 1b3f110c. Only sets count. Test: `a_solid_reads_in_the_deepest_set_there_can_be`, with a solid and a wire.
- 5051148452 (the inventory says nothing of a lone edge or vertex): fixed in 96101f8f, there and in the documentation of the module.

At 96101f8f, both in code of the pull request below and fixed there:

- 5051494369 (a mesh is not placed where a body beside it has no angle unit): the same fault as 5051406010, fixed in 3e79e4af. Bodies and meshes have length factors of their own. Test: `a_mesh_is_placed_by_its_length_unit_whatever_is_wrong_with_the_angles_of_a_body`, which has this case as its second one.
- 5051494375 (factors of 1 and 1.00000005 are one unit): fixed in 63c16bff. Only factors a rounding apart are one unit. Test: `units_far_from_a_millimetre_are_told_apart`.

At c3f68af4, each with a test that failed before its fix:

- 5051627963 (a mapped copy of the main shape has the alternative with it): fixed in 499aa52d. What a mapped item takes with it is what `shapes::given()`, the function the direct way uses, puts in the same shape as the representation it maps. The search for template products uses it too: before, a product whose shapes are related was a template, and one whose shapes are not was placed at the origin beside its copy. Tests: `a_mapped_copy_of_a_shape_has_no_alternative_with_it`, `a_mapped_copy_of_an_alternative_has_that_shape_alone`, each with and without the relation.
- 5051627968 (`tessellated()` charges curves and points before it refuses them): fixed in 7da2ffe8. An item without triangles is refused before its points are read or counted, and the curves of a set with faces are not read either. Going through the items of a set still counts against the limit of items, as that is the work it bounds. Test: `what_has_no_triangles_leaves_the_points_to_the_next`, with a curve set, a point set, a wire and two sets on a list of 1,000,000 points.

At 499aa52d, each with a test that failed before its fix:

- 5051846359 (an item beside a set that does not read is lost with it): fixed in 33c94d1a. A solid, shell, wire or set takes the place of the items listed beside it only where it reads: its items, lists, indices and coordinates are checked first, without reading a point. Where it does not, it says why and the items beside it are meshes of their own, in the product tree too. The next set that has them and reads still takes their place. Where a representation's length unit does not read, nothing in it does, so the set alone says so there. Its units are those of the representation it is read in (6dbb74ad, see below). Two limits: all sets together are looked through for 2,000,000 items, and any after that is taken to read; and a set is checked against the limits of a whole read, so one that is refused only because the meshes before it used them up still takes its items with it. Tests: `an_item_beside_a_set_that_does_not_read_is_a_mesh_of_its_own`, `an_item_beside_a_set_in_units_that_do_not_read_is_a_mesh_where_they_do`, `a_face_beside_its_solid_is_placed_with_it_where_that_does_not_read`, and more in `a_short_file_cannot_ask_for_items_without_end`.
- 5051846364 (a list that reads is charged though a later one of the item is wrong): fixed in 87765f13. All lists of an item are checked before the first is read and charged. Test: `what_does_not_read_leaves_the_points_to_the_next`, with 999,997 points before a wrong list and 4 after it.

At 33c94d1a:

- 5052017718 (whether a set reads is asked in the first representation that lists it, not where it is read): fixed in 6dbb74ad. Beside another set that has it, a set is no mesh there and is read in a later representation. Where it reads only in the units of that one, the items beside it there were meshes too, so they came twice. The sets are gone through from the outside in now, as what an outer one does decides where the inner one is read. Test: `a_set_that_reads_only_where_it_is_a_mesh_has_the_items_beside_it`, where the first representation has no length unit, or one in which every coordinate is past the range. It failed before the fix.

At 6dbb74ad, each with a test that failed before its fix:

- 5052122281 (a set that is a drawn annotation takes the place of the items beside it, and is left out itself): fixed in d274676e. A drawn annotation is no holder now, also where a set of another part has it. Test: `a_face_beside_a_drawn_set_that_has_it_is_a_mesh`.
- 5052060255, reported on the pull request below (the length assumed for the origin of a `REPRESENTATION_MAP` is not reported): fixed here in f543d422. A representation that a map has its origin in is in `ImportReport::assumed` too where its length unit was assumed, for bodies as for meshes, and an unknown prefix of it is said. `main` does not say it for bodies either. Test: `a_length_assumed_for_the_origin_of_a_map_is_said`.

The faults 5051846359 and 5051846364 are in the pull request below too, for solids and shells and their faces, and are fixed here only.

Found by reading the whole change again for the same kinds of fault, each with a test that failed before:

- a9dfe08f: an item in a set in a set beside it was a second mesh; an item that a set beside it puts elsewhere was dropped; two sets that have each other were both dropped with no word. The last two are read or refused by name now.
- 7c96eefe: a body or mesh that the main shape and an alternative both list was missing from the alternative. This changes what the test `an_exact_alternative_is_kept_apart_from_the_placed_bodies` expects: the alternative has its copy and the shared body, not the copy alone.

## Checks

The issue's case for point 6: a cylinder of diameter 20 and height 30, used twice, exact and as the mesh `LOD_1`. It gives 2 placed bodies of 3000 pi = 9424.778 mm3 each, 2 placed meshes, the name `LOD_1` and no body in `alternatives`.

Further tests cover each item kind, nested placements in millimetres and inches, one item placed twice by two sets, exact alternatives, marks that point at the wrong thing, sets that hold themselves, 33 nested sets, 1,001,000 items out of a file under 200 kB, and the corner limit.

| Check | Commit | Result |
|---|---|---|
| `cargo test -p scx-step --lib --test tessellated --test products`, with the NIST files | f543d422 | 154 + 94 + 19 passed |
| `cargo test -p scx-step` with the test files `analytic`, `extras`, `sc_b18_step`, `sc_b20_step`, `synthetic`, `tiny_rounds` and `tp_kernel` | f543d422 | 286 passed, 2 ignored |
| `cargo xtask lint` (with the format check), `cargo clippy --workspace --all-targets -- -D warnings` | f543d422 | passed |
| `cargo test -p scx-step --lib` and every test file but the two `coil_groove_tip` ones, with the NIST files | 33c94d1a | 925 passed, 7 ignored |
| `cargo test -p scx-p21` | 33c94d1a | 120 passed |
| `cargo metadata --locked` (workspace and `crates/scx-lab`) | 33c94d1a | passed |
| `cargo test -p scx-step --test coil_groove_tip_chamfer` | 1bddf8cf | 2 passed, 3 ignored |
| `cargo test -p scx-step --test coil_groove_tip_feet` | 1bddf8cf | 2 passed, 1 ignored |

After 33c94d1a, where the last whole run was, came 6dbb74ad and d274676e, which change which listed tessellated items are meshes of their own, and f543d422, which changes what the report says of assumed units and unknown prefixes. The two `coil_groove_tip` tests take over 15 minutes each and ran on 1bddf8cf, before these and the two fixes of 5051846359 and 5051846364.

This pull request ignores no test: every ignored one is ignored on `main` too.

On `main` at f61b022f it has one conflict, in the imports of `crates/scx-step/src/read.rs`: the line has to name both `MissingUnits` and `UnitKind`, `use scx_p21::units::{MissingUnits, UnitKind, Units};`. The same resolution was tested for the pull request below, not for this one.

final: f543d422

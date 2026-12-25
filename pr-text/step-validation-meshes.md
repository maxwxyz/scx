scx-step: the number of triangles, area, centre and box of a part's meshes are compared and written as validation properties

Part of #428 (point 6).

Base: `claude/step-validation-items` (`e721af63`, merged in, with `main` (`f61b022f`)), the third of the stack. It also needs the meshes of #419: `claude/step-tessellated-write` (`66e125c8`, merged in; it has #422's `claude/step-export-omitted` in it). Head: `claude/step-validation-meshes`.

final: `b761c2d6b8b1da57ed9610326eafb0e36e5bd813`

## What changes and why

scx reads and writes tessellated shapes since #419. A file can state how many triangles they have, their area, its centre and their box, so that a reader sees a triangle that got lost or a mesh in the wrong place. The CAx-IF practice for 3D tessellated geometry 1.1 (section 8) has a `tessellated validation property` for that. It is now read, compared and written.

**Reading.** `compare` answers for these values when the caller gives the meshes (`Found::meshes`): number of facets, area and centre; number of segments, length and centre of tessellated curves; centre of point sets; box. They are values of a part (`On::Part`) or of single items that a `SHAPE_ASPECT` names (`On::Aspect`). A part with triangles for which the file does not state number, area and centre gets `NotStated` for each: section 8.4 asks every file for them.

**Writing.** With `WriteOptions::validation` set (the default), the file states number, area, centre and box for each part that has meshes, and `Written::mesh_validation` gives them. `ItemValidation::meshes` asks for the values of each single mesh too. It is off by default.

The new code is in two modules of its own, `src/validation/meshes.rs` and `src/write/validation/meshes.rs`. `write.rs` calls the second in one place.

**Centroids of assemblies, far from the origin.** This takes back a limit that the pull requests before it name (findings 5052445408 and 5052445417 on the assembly's, 5052495730 on the items'). The notional solids centroid and the centroid of a placed part were made with plain sums that did not say how far they may be off.

- Writing: each has a bound now, from the errors of the parts' own values, the rounding of the placements and that of the sum. The centroid of a placed part is written only where its bound is within the accuracy asked, of how far what is placed reaches from it. The notional centroid is written only where its bound is within what a reader allows (`Limits::notional`). Otherwise it is left out and is in `Written::omitted`, as `Omitted::Instance` or `Omitted::Notional` with the bound.
- Comparing: a placement is taken about the origin of its assembly before the assembly's turn is undone. What the numbers in the world lost, and what the sum loses, is allowed beside the limit of the notional centroid.

The sums are in a small module that both sides use, `src/validation/sums.rs`; they were in `src/write/validation.rs`.

**Totals only of what is complete.** A mesh can be missing from the tree: a mapped item with a transformation that does not read, a copy nested too deep, a part or a file with more meshes than are placed. The tree says so now. `ProductTree::lacking` lists the shapes a mapped item was left out of, `ProductTree::meshes_cut` the first instance at which a limit ended the list of meshes, and `PartShape::root` the shape a representation was reached from. The mesh values of such a shape are `NotChecked`; those of complete shapes are still compared.

**The box of a part by itself.** A part's box was tried only where its volume, areas and centroids were exact enough. It rests on none of them. Now it is written beside totals that are left out, and is in `Written::omitted` (`Omitted::Box`) where it is not found.

## Decisions

- Limits: 0.1 % for area and length and, of the size, for a centre and a box corner. That is the practice's outer bound (section 8.6). A point may be 0.0001 mm off besides, for the digits a file writes. Numbers must be the same. The caller can set tighter ones (`Limits::mesh`, `Limits::mesh_point`), 0.01 % for example.
- A triangle without area and a segment without length count. They are in the file, so a reader that drops them has lost something.
- A part's values are taken from its main shape. If only one alternative shape has meshes, from that. If several have some and the main shape none, the values are `NotChecked` (`Why::Alternatives`), since the file does not say which it means.
- A mesh used by a mapped item is measured where the part has it.
- Values of meshes on an occurrence are `NotChecked`: the practice has them for parts and items.
- A shape that lacks a mapped item has no mesh total, also where the item may only have had exact bodies: the item was not read, so nobody knows. And where the look-ups for the faces a holder lists ran out, no mesh total of the file is compared.
- These values ask for no edition of their own. Every entity and type the writer of this stack uses for validation properties is in the long forms of all four editions of AP242 with the same attributes, and so are the selects that let them stand where they do. The schemas' rules were not evaluated.
- `plan` lists the values that cannot be measured as the write does, since both go through the same code.
- A placed part's bound is held against how far what it places reaches from the centroid. That is the same in every frame, and an assembly of parts that are known well enough is known well enough too, but for rounding. The moments are taken about the common centroid: about the origin, the error of a weight would count times the distance.
- The bound counts, not the unknown true error. So a value that happens to be right can be left out.
- The review findings on the first pull requests of the stack are fixed there and merged in. For the values here that means: a count in a complex instance is read, a limit below 0 matches nothing, and a mesh that did not come in keeps the total of an aspect or a part from being checked.

## Limits

- The same completeness is not asked for exact bodies. `compare` takes them from the caller, so a solid that a mapped item was to bring in and did not is missing from the part's volume without a word. A trial that was not kept as a test, a part whose shape lists a mapped item that does not read, had its volume compared as if the shape were complete. `main` takes the bodies the same way.
- An assembly the walk ends in (`MAX_VISITS`) or whose use is cyclic or too deep has fewer children in the tree than in the file. Its number of children is then `Differs` and not `NotChecked`. This is from the assembly's pull request; read from the code, not tested.
- The centroid of a placed part is compared to the practice's 0.02 mm and 0.1 % of the size, without the rounding beside it. The numbers in the world are that coarse from about 1e14 mm on.
- Whether the meshes agree with the exact bodies beside them is not checked, only whether they agree with the numbers.
- One of the NIST files has such values (FTC 08 in its tessellated edition). All others are files the tests write.

## Review findings

- **5052445408, the notional centroid under a turned assembly far out.** Fixed. Test: `a_turned_assembly_far_out_has_its_notional_centroid`, at 1e12 and 4e12 mm. A part that stands wrong there still differs.
- **5052445417, the centroid of a placed part written without its accuracy checked again.** Fixed. Test: `a_placed_parts_centroid_is_left_out_where_it_is_not_known`, a sheet and a solid at 1e12 mm. It holds too where an assembly above brings the part back to the origin, as the digits are lost by then.
- **5052495730, the sum over many placements to either side of the origin.** Fixed. Test: `many_places_far_to_either_side_have_a_notional_centroid_or_none`, 400 placements at 1e11 mm, where the plain sum is wrong by 0.0004 mm; at 1e6 mm the centroid is written and right.

From the review of this pull request at `ab7efa8a`:

- **5052696478, totals of placed meshes that lack one.** Fixed, see "Totals only of what is complete". Tests: `a_mapped_item_left_out_leaves_the_values_of_its_shape_unchecked`, `a_copy_too_deep_leaves_the_values_of_its_shape_unchecked`, `a_part_the_walk_ends_in_has_its_values_unchecked`, `a_part_with_more_meshes_than_are_placed_has_its_values_unchecked`.
- **5052696500, two meshes without a place taken as at the same one.** Fixed: a mesh is measured as it was read only where no mapped item brought it in, or where both places are known and equal. Otherwise its own mapping is used, or the value is `NotChecked` (`Why::Mesh`). Test: `a_mesh_mapped_into_a_part_with_no_place_is_not_compared`.
- **5052696495, missing values not said beside a mesh that failed.** Fixed: `NotStated` goes by the triangles that were read, whatever became of another mesh. Test: `what_a_file_does_not_state_of_its_meshes_is_said`.
- **5052696508, one alternative of several representations.** Fixed: alternatives are summed by the shape they start from. Test: `an_alternative_of_two_representations_is_one_shape`.
- **5052696514, the edition's exception.** Right, and only the text changes: the documentation of the edition, of `plan` and of `Written::needing`, and `docs/research/100-step-pmi.md`, now name the exception.
- **5052696482, 5052696486, 5052696490** are in the code of #419. They are fixed in its branch (`3aa84a21`) and merged in.

From the review of `claude/step-validation-items` at `e721af63`:

- **5052924839, the box that went by the totals.** Fixed. Test: `a_parts_box_does_not_go_by_its_totals`.
- **5052924841, a stop while the signs of a body's shells are asked.** Fixed: it is `WriteError::Cancelled` and no longer `WriteError::Body`. Test: `a_stopped_write_gives_no_file`, which now writes a body with a void too.

For the four of `ab7efa8a` that changed code here and for the last two, parts of the change were taken back or spoilt one at a time (16 on `6cccfbee`, 3 before `b761c2d6` was committed), and a test failed every time.

Two more tests hold that nothing is left out for no reason: `a_far_assemblys_centroid_is_known_as_well_as_its_parts` and, for the sum by itself, `what_is_known_well_enough_is_so_together`. Eleven parts of that change were taken back or spoilt one at a time, and at least one of these tests failed every time.

## Checks

On `b761c2d6`:

- `cargo xtask lint` and `cargo metadata --locked`: passed. Clippy of `scx-step` as CI has it: clean.
- Tests of `scx-step` with the 33 NIST PMI files: 1138 passed, 0 failed, 7 ignored (those the crate marks so), in 50 test programs. Not among them are `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, which passed on `4a6e6dd2`. The one doc test of the crate passed.
- Whole tests of `scx-p21`: 134 passed, 0 failed. `scx-mass` is the same as on `06b164c6`; its whole tests passed on `4a6e6dd2` (242), and the one test file changed since on `06b164c6`.
- The ten values the NIST file FTC 08 states of its meshes match: 3388 facets and 191437.91216 mm² of the solid, 2 facets and 3406.445 mm² of the shell, the centres, and the part's box.

The branch of #419 and `main` both change one import line of `src/read.rs` and append to `tests/data/NOTICE`. Both sides are kept here; #419 has the same two conflicts when it takes over `main`.

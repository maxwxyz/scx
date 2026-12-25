scx-step: the number of triangles, area, centre and box of a part's meshes are compared and written as validation properties

Part of #428 (point 6).

Base: `claude/step-validation-items` (`e495ed23`, merged in, with `main` (`f61b022f`)), the third of the stack. It also needs the meshes of #419: `claude/step-tessellated-write` (`025d9509`, merged in; it has #422's `claude/step-export-omitted` in it). Head: `claude/step-validation-meshes`.

final: `ab7efa8a6737d97169300689d49d188bc9ad3235`

## What changes and why

scx reads and writes tessellated shapes since #419. A file can state how many triangles they have, their area, its centre and their box, so that a reader sees a triangle that got lost or a mesh in the wrong place. The CAx-IF practice for 3D tessellated geometry 1.1 (section 8) has a `tessellated validation property` for that. It is now read, compared and written.

**Reading.** `compare` answers for these values when the caller gives the meshes (`Found::meshes`): number of facets, area and centre; number of segments, length and centre of tessellated curves; centre of point sets; box. They are values of a part (`On::Part`) or of single items that a `SHAPE_ASPECT` names (`On::Aspect`). A part with triangles for which the file does not state number, area and centre gets `NotStated` for each: section 8.4 asks every file for them.

**Writing.** With `WriteOptions::validation` set (the default), the file states number, area, centre and box for each part that has meshes, and `Written::mesh_validation` gives them. `ItemValidation::meshes` asks for the values of each single mesh too. It is off by default.

The new code is in two modules of its own, `src/validation/meshes.rs` and `src/write/validation/meshes.rs`. `write.rs` calls the second in one place.

**Centroids of assemblies, far from the origin.** This takes back a limit that the pull requests before it name (findings 5052445408 and 5052445417 on the assembly's, 5052495730 on the items'). The notional solids centroid and the centroid of a placed part were made with plain sums that did not say how far they may be off.

- Writing: each has a bound now, from the errors of the parts' own values, the rounding of the placements and that of the sum. The centroid of a placed part is written only where its bound is within the accuracy asked, of how far what is placed reaches from it. The notional centroid is written only where its bound is within what a reader allows (`Limits::notional`). Otherwise it is left out and is in `Written::omitted`, as `Omitted::Instance` or `Omitted::Notional` with the bound.
- Comparing: a placement is taken about the origin of its assembly before the assembly's turn is undone. What the numbers in the world lost, and what the sum loses, is allowed beside the limit of the notional centroid.

The sums are in a small module that both sides use, `src/validation/sums.rs`; they were in `src/write/validation.rs`.

## Decisions

- Limits: 0.1 % for area and length and, of the size, for a centre and a box corner. That is the practice's outer bound (section 8.6). A point may be 0.0001 mm off besides, for the digits a file writes. Numbers must be the same. The caller can set tighter ones (`Limits::mesh`, `Limits::mesh_point`), 0.01 % for example.
- A triangle without area and a segment without length count. They are in the file, so a reader that drops them has lost something.
- A part's values are taken from its main shape. If only one alternative shape has meshes, from that. If several have some and the main shape none, the values are `NotChecked` (`Why::Alternatives`), since the file does not say which it means.
- A mesh used by a mapped item is measured where the part has it.
- Values of meshes on an occurrence are `NotChecked`: the practice has them for parts and items.
- These values ask for no edition of their own. Every entity and type the writer of this stack uses for validation properties is in the long forms of all four editions of AP242 with the same attributes, and so are the selects that let them stand where they do. The schemas' rules were not evaluated.
- `plan` lists the values that cannot be measured as the write does, since both go through the same code.
- A placed part's bound is held against how far what it places reaches from the centroid. That is the same in every frame, and an assembly of parts that are known well enough is known well enough too, but for rounding. The moments are taken about the common centroid: about the origin, the error of a weight would count times the distance.
- The bound counts, not the unknown true error. So a value that happens to be right can be left out.
- The review findings on the first pull requests of the stack are fixed there and merged in. For the values here that means: a count in a complex instance is read, a limit below 0 matches nothing, and a mesh that did not come in keeps the total of an aspect or a part from being checked.

## Limits

- The centroid of a placed part is compared to the practice's 0.02 mm and 0.1 % of the size, without the rounding beside it. The numbers in the world are that coarse from about 1e14 mm on.
- Whether the meshes agree with the exact bodies beside them is not checked, only whether they agree with the numbers.
- One of the NIST files has such values (FTC 08 in its tessellated edition). All others are files the tests write.

## Review findings

- **5052445408, the notional centroid under a turned assembly far out.** Fixed. Test: `a_turned_assembly_far_out_has_its_notional_centroid`, at 1e12 and 4e12 mm. A part that stands wrong there still differs.
- **5052445417, the centroid of a placed part written without its accuracy checked again.** Fixed. Test: `a_placed_parts_centroid_is_left_out_where_it_is_not_known`, a sheet and a solid at 1e12 mm. It holds too where an assembly above brings the part back to the origin, as the digits are lost by then.
- **5052495730, the sum over many placements to either side of the origin.** Fixed. Test: `many_places_far_to_either_side_have_a_notional_centroid_or_none`, 400 placements at 1e11 mm, where the plain sum is wrong by 0.0004 mm; at 1e6 mm the centroid is written and right.

Two more tests hold that nothing is left out for no reason: `a_far_assemblys_centroid_is_known_as_well_as_its_parts` and, for the sum by itself, `what_is_known_well_enough_is_so_together`. Eleven parts of the change were taken back or spoilt one at a time, and at least one of these tests failed every time.

## Checks

On `ab7efa8a`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Tests of `scx-step` with the 33 NIST PMI files: 1123 passed, 0 failed, 7 ignored (those the crate marks so), in 50 test programs. Not among them are `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, which passed on `4a6e6dd2`. The crate has no doc tests.
- Whole tests of `scx-p21`: 134 passed, 0 failed. `scx-mass` is the same as on `06b164c6`; its whole tests passed on `4a6e6dd2` (242), and the one test file changed since on `06b164c6`.
- The ten values the NIST file FTC 08 states of its meshes match: 3388 facets and 191437.91216 mm² of the solid, 2 facets and 3406.445 mm² of the shell, the centres, and the part's box.

The branch of #419 and `main` both change one import line of `src/read.rs` and append to `tests/data/NOTICE`. Both sides are kept here; #419 has the same two conflicts when it takes over `main`.

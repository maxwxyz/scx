scx-step: validation values of single bodies, faces and edges, a part's bounding box, and a limit for each kind of value

Part of #428 (points 4, 7 and 8).

Base: `claude/step-validation-assembly` (`06b164c6`, merged in, with `main` (`f61b022f`)). Head: `claude/step-validation-items`. Third of the stack.

final: `e721af6307103715d28e141909742adaa843e904`

## What changes and why

**Values of a part's items (point 4).** A file can state the volume of one body, the area of some faces or the length of an edge. It does so on a `SHAPE_ASPECT` that names the items. `compare` now reads both ways of naming them (section 4.5 of the CAx-IF practice): `GEOMETRIC_ITEM_SPECIFIC_USAGE` or `ITEM_IDENTIFIED_REPRESENTATION_USAGE`, and the older `SHAPE_DEFINITION_REPRESENTATION`. The answer is on `On::Aspect`. `measure_items` measures the faces and edges the file states a value of and no others.

When writing, `WriteOptions::item_validation` asks for bodies, faces or edges. It is off by default, because each item costs about ten entities.

**Bounding box of a part (point 7).** The writer states the tight box of each part by two `bounding box corner point`s. `compare` judges the two corners together, in either order, when the caller gives the boxes (`Found::boxed`).

**Limits by kind of value (point 8).** `Limits` has one for volume, area, length, centre, box corner and notional centroid. The defaults are the practice's examples (section 4.13.3): 0.5 % for volume, area and length, 0.02 mm + 0.1 % of the size for a centre, 0.0001 mm + 0.5 % of the diagonal for a box corner. The caller changes them with `Found::within`; a limit below 0 matches nothing.

## Decisions

- The size a centre's limit goes by is the diagonal of the part's box. Without boxes it is the least diagonal the volume allows, which is stricter.
- `check` keeps its one limit of 0.1 %. `compare` can therefore say `Matches` where `check` reports a mismatch.
- Bodies the file hides (`INVISIBILITY`) are left out of a part's box: section 4.11 asks for visible elements only. The NIST file FTC 07 needs this, it differed by 35 mm otherwise.
- The box is written by default, since it is two points for each part. A box that cannot be found, and an item that cannot be measured, are listed in `Written::omitted`; the other values are written.
- The box is written by the points the bodies reach (`tight_body_boxes`), not by the certified box. That one is grown by the body's zone, 0.00001 mm on every side, and would put points outside the part into the file. Where the two are more than 0.001 mm apart, the certified side is written: the search may not have proved a bulge there.
- An edge's length is stated on its `EDGE_CURVE`. A body written as several solids is named in one `ITEM_IDENTIFIED_REPRESENTATION_USAGE`.
- A corner of a box may be 0.0001 mm off besides the practice's 0.5 %. The box a caller has of a body is the certified one, 0.00001 mm wider on every side than what the writer states. For a part of a few thousandths of a millimetre that alone is more than 0.5 %.
- Once the caller's stop is set, `write` ends with the new `WriteError::Cancelled` and gives no file. That holds without validation properties too. Before, the values that were not measured any more were listed in `Written::omitted`, as if they could not be measured, and the file was written.
- Nothing is totalled from a part of what an aspect names. A list that does not read, an item that is no reference and a shell the caller has nothing of keep the value from being checked.
- The rules that a figure is written only where its error is a bound (PF7143), and a centroid only where its own error is small enough, hold for single bodies and faces too. One without a bound is not written and is in `Written::omitted` as `Omitted::Item` with no error. Test: `an_items_area_that_no_bound_stands_behind_is_left_out`. Reading keeps to the accuracy alone, as `check` on `main` does: an imported file's gaps are often not proved, and nothing is stated there.
- The values of a body by itself are those of its faces as they are written, like the part's: a face it has twice in the file counts twice.

## Limits

- `main` now leaves a slit out of a face on reading (`Note::SlitDropped`). Where the file states the length of such an edge, it is `NotChecked` (`Why::ItemUnmeasured`), because the body read has no such edge. The writer makes one where a sheet inside a solid starts at its wall.
- Centres of faces and of edges are `NotChecked`: `scx-mass` has no centre of a face or an edge.
- An edge that several edges of the built body stand for is not measured, and its length is `NotChecked`.
- The box of an assembly or an occurrence is not compared; the practice has boxes for parts only.
- The box of a part whose diagonal is below about 0.2 mm and whose edges or faces record a coarse accuracy can differ from the one this writer stated for it. The writer states the points the body reaches where the certified box is up to 0.001 mm away. `compare` is given the certified box, and allows a corner 0.0001 mm + 0.5 % of the diagonal. By calculation, a cube of 0.1 mm with an accuracy of 0.0006 mm is such a part. The answer there is a difference where there is none. The caller can widen `Limits::corner`.
- Subtypes of `SHAPE_ASPECT` written as a simple instance are `NotChecked` (`NotOfAPart`).
- `scx-bodyq` moves from a dev-dependency to a dependency of `scx-step`. It was already below it through `scx-check`. The lock files of `scx-bench` and `scx-pin-record` were changed by hand, because they need the pin's checkout to be resolved.

## Review findings

The first seven were right on `11314ada`, the eighth on `7e16c175`, the four after it on `e495ed23`. All but one are fixed by further commits; that one is named as a limit. The tests are in `tests/validation_items.rs` where no other file is named; each fails when its fix alone is taken back.

- **5051148103, a shell's list that does not read.** Fixed: `Why::Unreadable` with the shell. The same was wrong in two more places. A usage or a representation of the aspect without its items was passed over, and so was a surface model's shell the caller has nothing of. Tests: `a_list_that_does_not_read_gives_no_total_of_the_rest`, `a_surface_model_of_several_shells_is_all_of_them`.
- **5051148107, limits below 0.** Fixed in `Near::holds` and for the plain fractions. A limit of 0 stays valid for equal values. Test: `the_caller_changes_the_limits`.
- **5051148109, the box of a very small part.** Fixed by the first of the two corrections named, the absolute 0.0001 mm. Test: `a_very_small_parts_box_matches`, a cube of 0.001 mm; a corner 0.001 mm off still differs.
- **5051148115, the solids' area as a difference.** Fixed in `claude/step-validation-assembly` and merged; the values of single bodies use the same sum. Test: `a_small_solids_area_is_not_lost_in_a_sheets` in `tests/validation_assembly.rs`.
- **5051148118, recursion over shared assemblies.** Fixed there too, without recursion. Test: `a_deep_chain_of_shared_assemblies_is_summed` in `tests/validation_assembly.rs`.
- **5051148123, a face in two shells.** Fixed for the part there and for the single body here. Test: `a_bodys_own_values_have_a_face_written_twice_twice`, for closed surfaces and for solids.
- **5051148125, the test helper.** Fixed: it takes every body an entity became. `totals`, `boxed` and `covered` take an item that is there several times. Test: `a_surface_model_of_several_shells_is_all_of_them`.

- **5051697549, a volume's centre accepted as a surface's.** Fixed in `claude/step-validation-assembly`, where the code is from, and merged: where a closed surface was read as a solid, the centre is `NotChecked` before anything is compared. Test: `a_face_written_twice_counts_twice` in `tests/validation_assembly.rs`.
- **5052725198, a stopped write.** Fixed: once each part and its values are done, the writer looks at the caller's stop, which stays set, and ends with `WriteError::Cancelled`. That covers the totals, the box, the faces, the edges, the bodies by themselves and the affected areas of PMI records alike. Test: `a_stopped_write_gives_no_file`.
- **5052725193, a shell's member that is no face.** Fixed: a member, or what an oriented face turns, that is neither an `ADVANCED_FACE` nor a `FACE_SURFACE` keeps the value from being checked (`Why::Item`). Test: `a_shells_member_that_is_no_face_has_no_area`.
- **5052725212, the box of a small part with a coarse accuracy.** Right, and named under Limits. Writing the certified corners would put points outside the part into the file, and a wider default would leave the practice's 0.5 %.
- **5052725205, the centre of a placed part.** Fixed in `claude/step-validation-meshes` (`ab7efa8a`), where the sums know their error: a centre that is not known well enough is not written and is in `Written::omitted`.

The same merge brings the fix of 5051624604 (a sheet inside a solid). Here the values of the body by itself and of the sheet's face ask the same function as the export. Test: `a_sheet_inside_a_solid_has_a_sheets_values`.

Reading the change again for complex instances: a complex `OPEN_SHELL` or `CLOSED_SHELL` has its faces in the `CONNECTED_FACE_SET`, a complex `ORIENTED_FACE` has its face first, and a complex usage or `SHAPE_DEFINITION_REPRESENTATION` has its attributes in the record of its supertype. All of them are read now. A complex `DRAUGHTING_MODEL_ITEM_ASSOCIATION` has the record of a usage too, but links a drawing and no geometry, so it is passed over like the simple one. All this is tested in `a_list_that_does_not_read_gives_no_total_of_the_rest`.

One expected value in a test of this pull request changed: `a_body_of_several_solids_and_a_sheet_has_an_aspect_for_each_kind` has the sheet's centre as a further value, which the writer now states.

## Checks

On `e721af63`, which adds the fixes of 5052725198 and 5052725193:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Of `scx-step` the unit tests (168), `validation` (9), `validation_outcomes` (22), `validation_assembly` (28), `validation_items` (24) and `write` (62): all passed.
- Each of the two fixes taken back alone makes its test fail.

On `f398e997`. What came after it and before `e721af63` is one changed test of `scx-mass` from the base (`tests/faces.rs`), whose four tests passed on `e495ed23`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Tests of `scx-step` with the 33 NIST PMI files: 969 passed, 0 failed, 7 ignored (those the crate marks so), in 48 test programs. Not among them are `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, which passed on `4a6e6dd2`; what is new here does not touch what they test. The crate has no doc tests.
- Whole tests of `scx-p21`: 134 passed, 0 failed. `scx-mass` is the same as on `4a6e6dd2`, where its whole tests passed (242).
- In the NIST files no value differs. The 37 values `main` finds right match, and so do 41 values of single items and 4 bounding boxes, which were not compared before.

Before `main` was merged in, the whole tests of `scx-step` passed on `8b6a564e`: 901 passed, 0 failed, 11 ignored, the two coil tests among them.

`cargo metadata --locked` for `prototypes/motor-demo` passed on `95985d2a`; it passed again on `f398e997`, after `main` had changed that lock file.

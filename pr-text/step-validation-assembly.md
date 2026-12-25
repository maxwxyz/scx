scx-step: an assembly's children and notional centroid, and a placed part's centre, are compared and written as validation properties

Part of #428 (points 2 and 3).

Base: `claude/step-validation-outcomes` (`d9ad128d`, merged in), whose pull request comes first. `main` (`f61b022f`) is merged in too. Head: `claude/step-validation-assembly`.

final: `06b164c6957191947416990682b2e30c6c42398d`

## What changes and why

scx checked the volume, area and centre of single parts. An assembly that lost a child, or placed one wrong, passed. The CAx-IF practice for geometric and assembly validation properties 4.6 has values for this, which are now read, compared and written:

- **Number of children** (section 7.1): the `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s that place something in the assembly. Read from an `INTEGER_REPRESENTATION_ITEM` (a real number or an integer) and from the older `VALUE_REPRESENTATION_ITEM` of a `COUNT_MEASURE`; written as `4.`.
- **Notional solids centroid** (section 7.2): the mean of the points (10, 10, 10) of what each child places. It needs no geometry.
- **Centroid of an instance** (section 5): the solids' centre and the sheets' centre of all an occurrence places, in the frame of the assembly, sub-assemblies included.

New API: `Found::placed_by(&ProductTree)`, `needed` with the product tree (the bodies that have to be measured, those of placed parts too), `On::Occurrence`, `Kind::Children`, `Kind::NotionalCentre`, `Value::Count` and the causes `Why::Unplaced`, `Why::Stretched`, `Why::NoChildren`. Without the product tree these values are `NotChecked`, as before.

The writer states them with the parts' own values, wherever `WriteOptions::validation` is set (the default). The new code of `scx-step` is in two modules of its own; `write.rs` only collects the occurrences and calls it.

## A fault of the writer, fixed here

The writer gave the area of a part's sheets as `surface area measure`, which is the solids' in the practice. Its own reader then compared the sum with the solids alone. Sheets now have `independent surface area measure` and `surface centre point`. `Validation::area` is still the whole boundary; `solid_area`, `sheet_area`, `sheet_centroid` and the error estimates of the two areas are new fields.

The solids and the sheets are now summed, and held to the accuracy asked for, each by themselves. For that `scx-mass` has one new public function, `face_area_moment`: the area of a face and its first moment, each with its error.

The rule of `main` that a figure is written only where its error is a bound (PF7143) holds for both sums. `Validation::area_owed` and `gaps_proved` cover the bodies and also the faces that are measured by themselves, such as one between two solids, which the body's own area leaves out. Otherwise nothing is written for the part, and `Written::omitted` has `Omitted::Inexact` with the figures and these two fields as the reason.

A centroid is written only where its own error is within the accuracy too, for the solids as for the sheets; before, nothing looked at it. `centroid_error` and `sheet_centroid_error` have the integrals' estimates and the rounding of the sums. They are held against the diagonal of the bodies' box (`Validation::size`), as the practice's own limit for a centroid goes by the size (section 4.13.3). The moments are taken about the middle of that box: about the origin, the error of the area would count times the distance, and a part far out would be left out for nothing.

## Decisions

- The practice gives the point (10, 10, 10) no unit, the issue says millimetres. The writer writes millimetres. On reading a file in another unit, ten of that unit is accepted too.
- Limit of the notional centroid: 0.0001 mm (section 4.13.3) plus one part in a million of its distance from the origin, for the digits a file writes.
- A placed part's centre has a part's limit.
- The number of children is accepted on the `PRODUCT_DEFINITION` (as the practice has it) and on its `PRODUCT_DEFINITION_SHAPE`.
- Volume, area and centre stated of an assembly itself stay `NotChecked`: whether the file means all it places or its own bodies alone is not said.
- A placement that does not scale every direction alike gives no area, so its values are `NotChecked` (`Why::Stretched`).

- The areas and the sheets' centre are those of the faces as they are written. A face between two solids, or between two closed surfaces, is in the file once for each, so it counts twice. A sheet inside a solid is in a surface model, so it counts with the sheets.
- A model of closed shells that is read as a solid (`ClosedModels::Solids`, the default) comes with the centre of its volume. The file states the centre of its area. The value is `NotChecked` (`Why::CentreOfVolume`) then, also where the two agree: the file may state the wrong one.
- There is one rule for units, the one of `d9ad128d`: the area and the curve length a PMI element states are sized by `length_mm` alone. `pmi/elements.rs` is the same file as in the first pull request, and nothing here sizes them another way.

## Limits

- A file with assemblies grows by eight entities for each assembly and four for each occurrence.
- The NIST files have no assemblies, so the assembly cases are files the tests write.

- Very far from the origin, the rounding of a placement is not in any error: at 1e12 mm neighbouring numbers are 0.00012 mm apart, so a right notional centroid under a turned assembly there can be called a difference, and the centroid of an instance is written without its accuracy being checked again (5052445408, 5052445417). For a part of 1 mm that rounding passes the default accuracy of a millionth from about 1e10 mm on.
- A sheet inside a solid that touches none of its walls is not written at all: the export refuses the body (`BodyCause::NoOuterShell`), as on `main`. This is left as it is.
- The guard in `write.rs` against deep nesting (`reached`, not part of this change) measures the depth at which it first comes to a part, so whether it stops at a deep file depends on the order of the children. It is left as it is; the code added here does not rely on it any more.

## Review findings

The first five were right on `18d82809`, 5051624604 on `cbf086bc`, 5051697549 (made on the next pull request, on code of this one) on `37a287c8`, 5052096765 on `f87848f4`, and the last three on `4a6e6dd2`. All but two of those three are fixed by further commits. Each fix of the code has a test in `tests/validation_assembly.rs` that fails when its fix alone is taken back.

- **5051088234 and 5051096547, the number of children in a complex instance.** Fixed. A complex item has its name in the `REPRESENTATION_ITEM`, so its own value is the first of its record. A complex `INTEGER_REPRESENTATION_ITEM` has the number in its `LITERAL_NUMBER`, as the schema has it; a number in the integer record itself is read too. Test: `a_complex_items_number_of_children_is_read`.
- **5051088239, the solids' area as a difference.** Fixed. It is summed and checked by itself, and nothing is subtracted. Test: `a_small_solids_area_is_not_lost_in_a_sheets`.
- **5051088248, recursion over shared assemblies.** Fixed. The sum goes through the assemblies with a stack of its own, each part once. A deep file is written and not refused. Test: `a_deep_chain_of_shared_assemblies_is_summed`, 10 000 levels, children given from the deepest up; with the recursion it overflows the stack.
- **5051096540, a face written twice.** Fixed for sheets as reported, and for solids that share a face, where the same was wrong. Areas and centres go by the list of the faces written. Test: `a_face_written_twice_counts_twice`.

- **5051624604, a sheet inside a solid.** Fixed. `topology::in_surface_model` now says which faces the file has in surface models. The export (`layout`) and the validation properties both ask it, so they cannot differ. Test: `a_sheet_inside_a_solid_is_no_face_of_the_solid`, a cube with a sheet of 4 x 4 mm inside that starts at its wall: 600 and 16 mm², the sheet's centre, and the round trip matches. Before, it stated 616 mm² and no sheet.
- **5051697549, a volume's centre accepted as a surface's.** Fixed. Where a closed surface was read as a solid, the centre is not compared at all. Test: `a_face_written_twice_counts_twice`, with a file that states the volume's centre: `NotChecked`, and `Differs` where the surfaces are read as surfaces.
- **5052096765, a sheet's centroid written without a look at its error.** Fixed, and the same for the solids, where `main` has it too. `face_area_moment` returns the moment's error, the sums keep it with their rounding, and `within` checks it. The example named, three sheets at x = 1e16, 1 and -1e16, does lose the middle one: the centroid comes out at x = 0, not 1/3. The error now says so (37 mm), and as that is far below a millionth of the size, 2e16 mm, it is written all the same. Tests: `a_centroid_that_is_not_known_well_enough_is_left_out`, `what_a_sum_loses_is_in_the_centroids_error`, `a_far_parts_centroid_is_known_as_well_as_a_near_ones`, and one of `scx-mass`.
- **5052385983, the moment's error compared by its length.** Fixed in the test `a_faces_moment_is_its_area_at_its_centre` of `scx-mass`: each axis by itself, for the face and for the body. No bound was too small. The allowance for rounding is gone too, as it was larger than what is off and would have hidden a bound of zero.
- **5052445408 and 5052445417, placements at 1e12 mm.** Right, and left as a limit (see above): the numbers themselves are 0.00012 mm apart there.

Reading the whole change again for the same three patterns gave three more, fixed with it:

- A `PRODUCT_DEFINITION_SHAPE` in a complex instance and a `GLOBAL_UNIT_ASSIGNED_CONTEXT` in a simple one were not read, so their values were `NotChecked`. Test: `a_complex_shape_and_a_plain_context_are_read`.
- `unit_name` did not find the name of a simple `CONTEXT_DEPENDENT_UNIT`.
- The centre of a closed surface that is read as a solid was called a difference (see the decisions).

One expected value in a test of this pull request changed: `a_body_of_solids_and_a_sheet_states_both_areas` had the sheet's centre as not stated, which was a limit named here. It is stated now, and matches.

## Checks

On `4a6e6dd2`; the head after it changes one test of `scx-mass` alone (`tests/faces.rs`), whose four tests passed on `06b164c6`, and Clippy of `scx-mass`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 953 passed, 0 failed, 9 ignored (those the crate marks so), in 49 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 134 passed, 0 failed. Whole tests of `scx-mass`: 242 passed, 0 failed.
- Three tests in `validation_assembly` and one in `scx-mass` (`a_faces_moment_says_what_its_area_rests_on`) hold the rule on bounds: `a_gap_nobody_proved_leaves_the_areas_out`, `an_area_no_bound_stands_behind_is_left_out_with_the_sheets`, `what_an_inner_faces_area_rests_on_counts`. Each place that applies the rule was taken back alone, and one of them failed every time.
- `validation_assembly`, 28 of these, has the issue's cases: four blocks give 4 children and (160, 10, 10); with the fourth turned (155, 10, 10); a count of 5 differs, stated 5 and found 4; a placement moved by 1 mm shows as 0.25 mm and 1 mm.
- No value of the NIST files that matches on `main` differs.

Before `main` was merged in, the whole tests of `scx-step` passed on `a8593916` (880 passed, 0 failed, 11 ignored), and after it, before the last finding, on `f87848f4` (949 passed, 0 failed, 9 ignored).

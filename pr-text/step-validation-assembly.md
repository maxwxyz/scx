scx-step: an assembly's children and notional centroid, and a placed part's centre, are compared and written as validation properties

Part of #428 (points 2 and 3).

Base: `claude/step-validation-outcomes` (`d9ad128d`, merged in), whose pull request comes first. Head: `claude/step-validation-assembly`.

final: `cbf086bc3981e294e5d0f0009425ea5ab5a89903`

## What changes and why

scx checked the volume, area and centre of single parts. An assembly that lost a child, or placed one wrong, passed. The CAx-IF practice for geometric and assembly validation properties 4.6 has values for this, which are now read, compared and written:

- **Number of children** (section 7.1): the `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s that place something in the assembly. Read from an `INTEGER_REPRESENTATION_ITEM` (a real number or an integer) and from the older `VALUE_REPRESENTATION_ITEM` of a `COUNT_MEASURE`; written as `4.`.
- **Notional solids centroid** (section 7.2): the mean of the points (10, 10, 10) of what each child places. It needs no geometry.
- **Centroid of an instance** (section 5): the solids' centre and the sheets' centre of all an occurrence places, in the frame of the assembly, sub-assemblies included.

New API: `Found::placed_by(&ProductTree)`, `needed` with the product tree (the bodies that have to be measured, those of placed parts too), `On::Occurrence`, `Kind::Children`, `Kind::NotionalCentre`, `Value::Count` and the causes `Why::Unplaced`, `Why::Stretched`, `Why::NoChildren`. Without the product tree these values are `NotChecked`, as before.

The writer states them with the parts' own values, wherever `WriteOptions::validation` is set (the default). The new code of `scx-step` is in two modules of its own; `write.rs` only collects the occurrences and calls it.

## A fault of the writer, fixed here

The writer gave the area of a part's sheets as `surface area measure`, which is the solids' in the practice. Its own reader then compared the sum with the solids alone. Sheets now have `independent surface area measure` and `surface centre point`. `Validation::area` is still the whole boundary; `solid_area`, `sheet_area`, `sheet_centroid` and the error estimates of the two areas are new fields.

The solids and the sheets are now summed, and held to the accuracy asked for, each by themselves. For that `scx-mass` has one new public function, `face_area_moment`: the area of a face and its first moment.

## Decisions

- The practice gives the point (10, 10, 10) no unit, the issue says millimetres. The writer writes millimetres. On reading a file in another unit, ten of that unit is accepted too.
- Limit of the notional centroid: 0.0001 mm (section 4.13.3) plus one part in a million of its distance from the origin, for the digits a file writes.
- A placed part's centre has a part's limit.
- The number of children is accepted on the `PRODUCT_DEFINITION` (as the practice has it) and on its `PRODUCT_DEFINITION_SHAPE`.
- Volume, area and centre stated of an assembly itself stay `NotChecked`: whether the file means all it places or its own bodies alone is not said.
- A placement that does not scale every direction alike gives no area, so its values are `NotChecked` (`Why::Stretched`).

- The areas and the sheets' centre are those of the faces as they are written. A face between two solids, or between two closed surfaces, is in the file once for each, so it counts twice.
- A model of closed shells that is read as a solid (`ClosedModels::Solids`, the default) comes with the centre of its volume. The file states the centre of its area. If the two are not within the limit of each other, the value is `NotChecked` (`Why::CentreOfVolume`) and no difference.
- There is one rule for units, the one of `d9ad128d`: the area and the curve length a PMI element states are sized by `length_mm` alone. `pmi/elements.rs` is the same file as in the first pull request, and nothing here sizes them another way.

## Limits

- A file with assemblies grows by eight entities for each assembly and four for each occurrence.
- The NIST files have no assemblies, so the assembly cases are files the tests write.

- The guard in `write.rs` against deep nesting (`reached`, not part of this change) measures the depth at which it first comes to a part, so whether it stops at a deep file depends on the order of the children. It is left as it is; the code added here does not rely on it any more.

## Review findings

All five were right on `18d82809` and are fixed by further commits. Each has a test in `tests/validation_assembly.rs` that fails when its fix alone is taken back.

- **5051088234 and 5051096547, the number of children in a complex instance.** Fixed. A complex item has its name in the `REPRESENTATION_ITEM`, so its own value is the first of its record. A complex `INTEGER_REPRESENTATION_ITEM` has the number in its `LITERAL_NUMBER`, as the schema has it; a number in the integer record itself is read too. Test: `a_complex_items_number_of_children_is_read`.
- **5051088239, the solids' area as a difference.** Fixed. It is summed and checked by itself, and nothing is subtracted. Test: `a_small_solids_area_is_not_lost_in_a_sheets`.
- **5051088248, recursion over shared assemblies.** Fixed. The sum goes through the assemblies with a stack of its own, each part once. A deep file is written and not refused. Test: `a_deep_chain_of_shared_assemblies_is_summed`, 10 000 levels, children given from the deepest up; with the recursion it overflows the stack.
- **5051096540, a face written twice.** Fixed for sheets as reported, and for solids that share a face, where the same was wrong. Areas and centres go by the list of the faces written. Test: `a_face_written_twice_counts_twice`.

Reading the whole change again for the same three patterns gave three more, fixed with it:

- A `PRODUCT_DEFINITION_SHAPE` in a complex instance and a `GLOBAL_UNIT_ASSIGNED_CONTEXT` in a simple one were not read, so their values were `NotChecked`. Test: `a_complex_shape_and_a_plain_context_are_read`.
- `unit_name` did not find the name of a simple `CONTEXT_DEPENDENT_UNIT`.
- The centre of a closed surface that is read as a solid was called a difference (see the decisions).

One expected value in a test of this pull request changed: `a_body_of_solids_and_a_sheet_states_both_areas` had the sheet's centre as not stated, which was a limit named here. It is stated now, and matches.

## Checks

On `cbf086bc`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 879 passed, 0 failed, 11 ignored (those the crate marks so), in 44 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 121 passed, 0 failed. Whole tests of `scx-mass`: 214 passed, 0 failed.
- `validation_assembly`, 21 of these, has the issue's cases: four blocks give 4 children and (160, 10, 10); with the fourth turned (155, 10, 10); a count of 5 differs, stated 5 and found 4; a placement moved by 1 mm shows as 0.25 mm and 1 mm.
- No value of the NIST files that matches on `main` differs.

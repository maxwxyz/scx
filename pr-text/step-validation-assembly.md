scx-step: an assembly's children and notional centroid, and a placed part's centre, are compared and written as validation properties

Part of #428 (points 2 and 3).

Base: `claude/step-validation-outcomes` (`554e5e8b`, merged in), whose pull request comes first. Head: `claude/step-validation-assembly`, `fb502feb`.

## What changes and why

scx checked the volume, area and centre of single parts. An assembly that lost a child, or placed one wrong, passed. The CAx-IF practice for geometric and assembly validation properties 4.6 has values for this, which are now read, compared and written:

- **Number of children** (section 7.1): the `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s that place something in the assembly. Read from an `INTEGER_REPRESENTATION_ITEM` (a real number or an integer) and from the older `VALUE_REPRESENTATION_ITEM` of a `COUNT_MEASURE`; written as `4.`.
- **Notional solids centroid** (section 7.2): the mean of the points (10, 10, 10) of what each child places. It needs no geometry.
- **Centroid of an instance** (section 5): the solids' centre and the sheets' centre of all an occurrence places, in the frame of the assembly, sub-assemblies included.

New API: `Found::placed_by(&ProductTree)`, `needed` with the product tree (the bodies that have to be measured, those of placed parts too), `On::Occurrence`, `Kind::Children`, `Kind::NotionalCentre`, `Value::Count` and the causes `Why::Unplaced`, `Why::Stretched`, `Why::NoChildren`. Without the product tree these values are `NotChecked`, as before.

The writer states them with the parts' own values, wherever `WriteOptions::validation` is set (the default). The new code is in two modules of its own; `write.rs` only collects the occurrences and calls it.

## A fault of the writer, fixed here

The writer gave the area of a part's sheets as `surface area measure`, which is the solids' in the practice. Its own reader then compared the sum with the solids alone. Sheets now have `independent surface area measure` and `surface centre point`. `Validation::area` is still the whole boundary; `sheet_area` and `sheet_centroid` are new fields.

## Decisions

- The practice gives the point (10, 10, 10) no unit, the issue says millimetres. The writer writes millimetres. On reading a file in another unit, ten of that unit is accepted too.
- Limit of the notional centroid: 0.0001 mm (section 4.13.3) plus one part in a million of its distance from the origin, for the digits a file writes.
- A placed part's centre has a part's limit.
- The number of children is accepted on the `PRODUCT_DEFINITION` (as the practice has it) and on its `PRODUCT_DEFINITION_SHAPE`.
- Volume, area and centre stated of an assembly itself stay `NotChecked`: whether the file means all it places or its own bodies alone is not said.
- A placement that does not scale every direction alike gives no area, so its values are `NotChecked` (`Why::Stretched`).

## Limits

- A file with assemblies grows by eight entities for each assembly and four for each occurrence.
- A body that holds solids and a sheet in one has no sheet centre: the two are not integrated apart.
- The NIST files have no assemblies, so the assembly cases are files the tests write.

## Checks

On `5aa963e1` (`fb502feb` after it changes one link in a doc comment):

- `cargo clippy -p scx-step --all-targets -- -D warnings`: clean before the last test case was added; not run since.
- `validation_assembly`: 16 passed, 0 failed. Among them the issue's cases: four blocks give 4 children and (160, 10, 10); with the fourth turned (155, 10, 10); a count of 5 differs, stated 5 and found 4; a placement moved by 1 mm shows as 0.25 mm and 1 mm.
- `validation` 9 and `validation_outcomes` 17 passed, 0 failed (without the NIST files).
- `cargo xtask lint` and the whole tests of `scx-step`: still to run on this commit. `cargo xtask lint` passed on `82c7249f`, before the first branch's corrections were merged in.

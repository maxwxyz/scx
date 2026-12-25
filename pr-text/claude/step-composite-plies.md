scx-step: read laminate tables, plies and fibre directions of composite parts

Part of #435 (first of two; the second, `claude/step-composite-write`, is stacked on this one). Base: `main`. No prerequisite.

## What changes

A part made of fibre layers is described in AP242 by laminate tables whose layers hang on `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s, the records an assembly is built of. Until now scx did not read the layers, and took plies and stock materials for parts.

- **`scx_step::composite::read`** (new module) follows the CAx-IF recommended practice "Composite Materials" 4.4. It gives the ply, composite assembly, thickness and percentage tables with their sequences in order; plies, processed cores, filament and nested laminates with material, thickness, angle, pieces and shapes; the base surface with the material side; and the four basis directions (placement, curve with offset and sense, cylinder, radial).
- **The import** no longer has the layers in the product tree or their sheets among the bodies. `ImportWarning::PliesNotParts` names the tables and definitions. A file with no laminate table reads as before, at the cost of one walk of its instances.
- **A chain that leads back, forks, skips its sequence or ends nowhere** is a typed fault of its table alone. The other tables and the shape are still read.
- **Listed, not read** (`Composites::unread`): the table names before AP209 edition 2, a smeared material, a basis from a point array or a user's own rule, and any shape item of a kind that is not read.

Nothing is draped or calculated. The data types name no choice of any application.

## Decisions

- The kernel side stands on its own. Whether and how SolidCraft shows the data is decided later (tangency-labs/solidcraft#36640).
- Plies, rosettes and materials are lists that tables point into, because zones share plies. The issue sketches them nested in the table.
- A sequence is as thick as its thickest entry, since plies in one sequence lie side by side. Four plies in three sequences are 0.375 mm, not 0.5 mm.
- A ply that is also a component of an assembly stays a part.
- Stock materials used only by layers are left out of the parts too, also ones no ply uses, by the practice's categories.
- Nothing is guessed: two different thicknesses for one ply, a missing unit, or a unit with an SI prefix STEP does not define give no value and an `unread` entry. This is stricter than the geometry of a part, which reads such a prefix as none and warns.
- `Composites::fibre` gives a direction only for a basis by placement; for the others it depends on the point.
- Limits: 1,000,000 links through the tables' chains, as many steps to what plies share, and as many shape items, each counted apart. A table past the first is a fault; what the other two leave out is `UnreadKind::TooMany`. A zone is charged for its own occurrences alone.
- Subtypes are read as what they are: `LAID_` and `DRAPED_ORIENTATION_ANGLE`, the subtypes of `SHAPE_ASPECT`, and complex instances.

- A shape or basis whose representation is placed in another by a transformation is given in its own coordinates and said (`UnreadKind::Transformed`); the transformation is not applied.

## Limits

- The test files are written by the tests from the practice's figures. No file of another program was at hand, so this shows that the reader follows the text, not that it reads what others write.
- The practice names no property for a ply's thickness. The reader takes the length whose item, representation or property is named `thickness`, else the only one.
- Limited length or area indicators, courses, sectors and tessellated ply shapes are not read.
- `docs/api` is not regenerated: it is already behind on `main`, and doing so rewrites 47 files.
- A stock material's density comes from the existing `material::read`, which still reads an unknown SI prefix as none.

## Checks

Run at dcdd75e244347a19dcf17bdb526ff5cca455455d:

- `cargo test -p scx-step`, all 43 test programs, the two `coil_groove` ones included: 884 passed, 0 failed, 11 ignored. The crate has no doctests.
- `cargo test -p scx-p21`: 120 passed, 0 failed.
- `cargo xtask lint`: passed.

The issue's reading checks are tests in `crates/scx-step/tests/composite/read.rs`: the four-ply plate (1 table, 4 sequences, 0.5 mm, 80,000 mm² of built ply sheets), its import with 1 part, two plies in one sequence, the basis turned by 30°, the 10 mm core (10.25 mm), 0.005 in (0.127 mm) and the chain that leads back. One more test drops or bends each record of a file in turn.

`tests/composite/review.rs` holds what a review of the whole diff found: units of no size, subtypes, shared records that cost a square of the file, and limits that left something out unsaid. Of its 14 tests, 11 failed before the fixes; the other three guard two DATA sections in either order, deeply nested laminates, and a table past its limit.

## Review findings

All eight are right and fixed. Each has a test in `tests/composite/findings.rs` that failed at e55f7624.

- **5051071121** (shape.rs, complex inch with assumed millimetres): fixed. Reader and body context use the sizes the file's units state; the caller's units fill only what the file leaves out. `a_complex_inch_is_no_missing_unit`
- **5051071134** (read.rs, scale of the hidden representation): fixed. A layer's representation lists nothing for the import any more, so a shared body is read and placed in the part's own. `a_body_a_layer_lists_in_another_unit_keeps_the_parts_scale`
- **5051071094** (orientation.rs, N curves in one representation): fixed. The visits have a limit of their own and end as `TooMany`. `many_curves_in_one_representation_are_bounded`
- **5051071098** (orientation.rs, own and listed offset): fixed. They have to agree, else `CurveOffset`. `a_curves_own_offset_and_a_listed_one_have_to_agree`
- **5051071105** (parts.rs, mapped items of a layer): fixed. What a part maps too stays the part's. `a_layers_mapped_body_is_no_body_of_the_import`
- **5051071110** (read.rs, height over two thicknesses): fixed. The height counts only where no thickness is stated. `a_height_does_not_settle_two_thicknesses`
- **5051071115** (read.rs, thickness of a nested laminate): fixed. The layer has its table's thickness unless it states its own; one stated twice differently stays unknown. `a_laminate_as_a_layer_has_its_tables_thickness`
- **5051071126** (shape.rs and orientation.rs, limit reported as malformed): fixed in both. `a_curve_past_the_copying_limit_is_too_many`

Found beside them, on reading the diff for units, placements and nested tables, with a test each:

- The shape of a whole ply, with no `SHAPE_ASPECT`, was neither read nor taken out of the import. `a_whole_shape_of_a_ply_is_read_and_is_no_parts`
- Geometry placed by a transformation was given without a word. `a_transformed_representation_is_said`
- The table of a percentage ply's makeup was dropped. `a_percentage_ply_has_its_makeup`

final: dcdd75e244347a19dcf17bdb526ff5cca455455d

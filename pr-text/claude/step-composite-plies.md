scx-step: read laminate tables, plies and fibre directions of composite parts

Part of #435 (first of two; the second, `claude/step-composite-write`, is stacked on this one). Base: `main`. No prerequisite.

## What changes

A part made of fibre layers is described in AP242 by laminate tables whose layers hang on `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s, the records an assembly is built of. Until now scx did not read the layers, and took plies and stock materials for parts.

- **`scx_step::composite::read`** (new module) follows the CAx-IF recommended practice "Composite Materials" 4.4. It gives the ply, composite assembly, thickness and percentage tables with their sequences in order; plies, processed cores, filament and nested laminates with material, thickness, angle, pieces and shapes; the base surface with the material side; and the four basis directions (placement, curve with offset and sense, cylinder, radial).
- **The import** no longer has the layers in the product tree or their sheets among the bodies. `ImportWarning::PliesNotParts` names the tables, definitions and bodies. The sheets are a list of their own (`Imported::layers`, `Import::layers`), and every body keeps the number it had: `ImportedBody::number`, `Imported::numbered(n)`, `PlacedBody::number` and `Import::all_built()`, with the names and meaning of #494. A file with no laminate table reads as before, at the cost of one walk of its instances.
- **A chain that leads back, forks, skips its sequence or ends nowhere** is a typed fault of its table alone. The other tables and the shape are still read.
- **Listed, not read** (`Composites::unread`): the table names before AP209 edition 2, a smeared material, a basis from a point array or a user's own rule, and any shape item of a kind that is not read. The layers of the first two stay in the import as parts, as today.

Nothing is draped or calculated. The data types name no choice of any application.

## Decisions

- The kernel side stands on its own. Whether and how SolidCraft shows the data is decided later (tangency-labs/solidcraft#36640).
- Plies, rosettes and materials are lists that tables point into, because zones share plies. The issue sketches them nested in the table.
- A sequence is as thick as its thickest entry, since plies in one sequence lie side by side. Four plies in three sequences are 0.375 mm, not 0.5 mm.
- A ply that is also a component of an assembly stays a part.
- Stock materials used only by layers are left out of the parts too, also ones no ply uses, by the practice's categories.
- Nothing is guessed: two different statements where one is meant (thickness, angle, length, share, side, base surface, item of a basis, part or table), a missing unit, or a unit with an SI prefix STEP does not define give no value and an `unread` entry. This is stricter than the geometry of a part, which reads such a prefix as none and warns.
- `Composites::fibre` gives a direction only for a basis by placement that stands in the part's coordinates; for the others it depends on the point.
- A ply made from several materials still has the one first in rank, since the file ranks them; the others are listed.
- The import builds the layers' bodies too, as today, so old places in `Import::built` can be found through `all_built()`.
- Limits: 1,000,000 links through the tables' chains, as many steps to what plies share, as many shape items, and as many values of geometry read again in a further context, each counted apart. A table past the first is a fault; what the others leave out is `UnreadKind::TooMany`. A zone is charged for its own occurrences alone.
- Subtypes are read as what they are: `LAID_` and `DRAPED_ORIENTATION_ANGLE`, the subtypes of `SHAPE_ASPECT`, and complex instances.

- A shape or basis whose representation is placed in another by a transformation is given in its own coordinates and said (`UnreadKind::Transformed`); the transformation is not applied.

## Limits

- The test files are written by the tests from the practice's figures. No file of another program was at hand, so this shows that the reader follows the text, not that it reads what others write.
- The practice names no property for a ply's thickness. The reader takes the length whose item, representation or property is named exactly `thickness`, or `ply`, `core` or `total thickness`, else one with no name at all. One under any other name, such as a thickness named in another language, is not taken but listed (`UnreadKind::OtherMeasure`). A percentage ply's share goes the same way, by `percentage` or `percent`.
- Limited length or area indicators, courses, sectors and tessellated ply shapes are not read.
- The import's own plan of a body (`skeleton::body`, on `main` already) has every face of a shell for each body that shares it, with no limit. This PR limits it in the composite reader alone.
- `docs/api` is not regenerated: it is already behind on `main`, and doing so rewrites 47 files.
- A stock material's density comes from the existing `material::read`, which still reads an unknown SI prefix as none.

## Checks

Run at 6a08f8b68df10063c9465036ef824826b58772ba, which has `main` at f61b022f merged in:

- `cargo test -p scx-step --test composite`: 102 passed, 0 failed.
- `cargo clippy -p scx-step --all-targets -- -D warnings`: no findings.

Run with this commit merged into #463 (cfa35590f044a945ff1dce9cce4a3e086a7c0231): all 48 test programs of `scx-step`, the two `coil_groove` ones included: 1062 passed, 0 failed, 9 ignored; `cargo test -p scx-p21`: 133 passed, 0 failed; `cargo xtask lint`: passed. Nothing outside `scx-step` differs from `main`; `scx-difftest` compares the debug output of `scx-p21`'s types, which are unchanged.

The issue's reading checks are tests in `crates/scx-step/tests/composite/read.rs`: the four-ply plate (1 table, 4 sequences, 0.5 mm, 80,000 mm² of built ply sheets), its import with 1 part, two plies in one sequence, the basis turned by 30°, the 10 mm core (10.25 mm), 0.005 in (0.127 mm) and the chain that leads back. One more test drops or bends each record of a file in turn.

One expectation of `what_is_not_read_is_listed` is the other way round since the maintainer's first point: the ply of an old table is a part again.

`tests/composite/review.rs` holds what a review of the whole diff found: units of no size, subtypes, shared records that cost a square of the file, and limits that left something out unsaid. Of its 14 tests, 11 failed before the fixes; the other three guard two DATA sections in either order, deeply nested laminates, and a table past its limit.

## Review findings

### Maintainer's reading of dcdd75e2

All seven points are taken as suggested. Each has a test in `tests/composite/findings.rs` that fails when its fix is taken out.

1. **Layers of a table that is only listed**: they stay in the import as on `main`, bodies and faults included, also where a table that is read leads to such a table. `PliesNotParts` names only tables whose layers are left out. `the_layers_of_a_table_only_listed_stay_in_the_import`
2. **`PliesNotParts` names the bodies** that only layers list, in the order of the file. `the_bodies_left_out_are_named`
3. **An occurrence below a table that leads to no entity** is reported by the import again, also one that leads to something other than a product definition. `an_occurrence_of_a_layer_to_nothing_is_said_by_the_import`
4. **Two different statements**: none is taken, and each is listed by a kind of its own: `Angle`, `Length`, `Side`, `SeveralBases`, `Part` and `Percentage`. Two that are the same are one. The same holds for two base surfaces (`BaseSurface`), a laminate made from two tables (`Table`) and two bevelled heights of a core (`Thickness`). `of_two_different_statements_none_is_taken`, `shares_that_differ_are_said`
5. **A curve or body in many contexts**: the first reading of an entity is free, reading it again in a further context counts what it stands on against a limit of 1,000,000 values, past which it is `TooMany`. It counts by entity, so different curves over the same points are bounded too. `what_many_contexts_list_is_bounded`
6. **A `Transformed` basis** gives no direction, from `Composites::fibre` and `Rosette::fibre` alike; `Rosette::transformed` says why. `a_transformed_basis_gives_no_direction`
7. **Old places** stay readable, designed as in #494 (which is not merged here): a body keeps its number, `Imported::numbered(n)` finds it in either list, and a test compares every number with the same file read without the tables. `an_old_place_still_finds_its_body`

With the bodies back in a list, a layer's context without units skips that body with its cause and does not refuse the part. `a_layers_context_without_units_does_not_refuse_the_part`

### Automatic reviews

All of these findings are right and fixed, each with a test in `tests/composite/findings.rs`.

On e429122a (each test failed before its fix):

- **5054305670** (graph.rs, an occurrence with no child): fixed. Its table is `Fault::Missing`; below a ply it is listed as `Malformed`. `an_occurrence_with_no_child_is_a_fault_of_its_table`
- **5054305667** (shape.rs, bodies that share a shell): fixed. A shell planned before is charged with all its faces before the next plan is made. `the_faces_of_a_shared_shell_are_counted`

On b64127f9 (each test failed before its fix):

- **5054122223** (graph.rs, a representation given to a `SHAPE_ASPECT` itself): fixed. The schema allows it for `PROPERTY_DEFINITION_REPRESENTATION`, not for `SHAPE_DEFINITION_REPRESENTATION`; what it means is clear in both, so both are read. `a_representation_given_to_an_aspect_is_its_shape`
- **5054122226** (shape.rs, a related representation that is missing or none): fixed. It is `UnreadKind::Malformed`, and the shape is not `whole`. `a_related_representation_that_is_none_is_said`

On 0fde76ae:

- **5053223661** (shape.rs, a shape whose representation is not there or is none): fixed. The entity it names is listed as `UnreadKind::Malformed`. `a_shape_without_its_representation_is_said`, both cases, which failed before

On 55b6d507, from the review of #463:

- **5052974972** (read.rs, thicknesses that add up to no finite number): fixed. The table has none. `a_sum_that_is_not_finite_is_no_thickness`, which failed before
- **5052974978** (a test that hangs on a second of the clock): fixed. It asks for one reading of the surface in all its contexts instead, `a_deep_base_surface_is_told_at_once`.

On 5736217c:

- **5052798193** (read.rs, surfaces compared by their shape) and **5052798196** (a plane through the origin in two units): fixed together. Geometry is not compared any more. One entity read in units of one size, of length and of angle, is one surface, whatever contexts list it; in units of another size it is another. `a_surface_is_told_by_its_units_and_not_by_its_shape`, which failed before, and `a_deep_base_surface_is_told_at_once`: 0.02 s where it was 1.5 s here
- **5052793034** (read.rs, sides of different lengths): fixed. Two directions of one sense are one side, given as the first is written. `a_side_is_a_direction_of_any_length`, which failed before
- Found on going through the module's loops for the same kind of fault: a long name that many entries share. One measure with a name of 400,000 characters, listed 60,000 times in a file of about 1.5 MB, made the reader run out of memory. A list looks at each item once now, a name over 256 bytes is compared with none of the practice's, and such names are copied up to 100 MB in all, past which the entity has none and is `UnreadKind::TooMany`. `a_long_shared_name_costs_no_square`

On b9916aea (each test failed before its fix):

- **5052636799** (orientation.rs, another angle taken for a curve's offset): fixed. The offset and the sense are those of their own names, else one of no name. One of another name in the basis itself leaves the basis unread (`CurveOffset`). `another_angle_beside_a_curve_is_no_offset`
- **5052636806** (read.rs, a base surface in two units): fixed. There is none then, and `UnreadKind::BaseSurface`; how the two are told apart has changed since, see 5052798193. `a_base_surface_in_two_units_is_said`
- **5052636811** (graph.rs, an occurrence's placement without a transformation): fixed. It no longer joins two shapes, by the rule of 5052447702. `an_occurrences_placement_joins_no_shapes`

On 20dd8605 (each test failed before its fix):

- **5052447702** (graph.rs, a placement of no occurrence): fixed. A `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` counts as the assembly's only where it is of an occurrence, as in `scx_p21::product`; else the transformation is said. `a_placement_of_no_occurrence_is_said`
- **5052447706** (shape.rs, bodies of many pieces): fixed. A shape is charged for every body a surface model is, before they are copied. `the_pieces_of_a_shared_body_are_counted`

On #463 at 211f4e68:

- **5052376614** (read.rs, a thickness tolerance taken for the thickness): fixed. The names of item, representation and property are compared each for itself and whole, for a share too. Failed before: `a_tolerance_is_no_thickness`

On 1acaf108, by Codex (each test failed before its fix):

- **5052297536** (read.rs, a `width` taken for a core's thickness): fixed. A length under another name is no thickness, so the height counts. The share of a percentage ply had the same fault and is fixed too. `a_measure_of_another_name_is_not_the_value`
- **5052297541** (orientation.rs, simple `CARTESIAN_11` and `POLAR_11`): fixed. With a placement's attributes they read as the complex ones. The edition 4 schema allows the complex form alone, and one with a name alone is still listed. `a_simple_placement_basis_is_read`
- **5052297549**: the same as 5052243033 below.

On 1acaf108, by CodeRabbit (each test failed before its fix):

- **5052243033**, and **5052233687** on #463 (read.rs, a bevelled height below 0): fixed. It is rejected as a stated thickness below 0 is: no height, `UnreadKind::Thickness`, and no other sheet settles it. `a_height_below_zero_is_rejected`
- **5052243037** (shape.rs, the list of a nested curve): fixed. It is walked where it is, not copied, and each entry is taken from the limit before it is looked at. `a_nested_list_is_charged_entry_by_entry`

On 3d57a28c, by Codex:

- **5052136308** (read.rs, a piece used twice): fixed. A piece is listed for each occurrence that uses it, also one that two branches share; a loop is only one that leads back to itself. The limit of steps stays. Failed before: `a_piece_used_twice_is_no_loop`
- **5052136309**: fixed in 95f5cc25 already.

On 3d57a28c, by CodeRabbit (six; 5051826078 and 5051826088 were fixed in that commit already, the other four each have a test that failed before):

- **5051826069** (parts.rs, a ply that a table read and one only listed share): fixed. What a table only listed uses stays a part, stock materials too. The composite data has such a ply as well, with its whole shape. `what_a_listed_table_shares_stays_in_the_import`
- **5051826072** (read.rs, makeups by both ways): fixed. Two different tables give none and `UnreadKind::Table`. `makeups_by_both_ways_have_to_agree`
- **5051826083** (shape.rs, limit before the parameters): fixed. A context without units is refused before any geometry is looked at, and what an entity refers to is taken from the file once, so a refused reading costs one step. The test covers the context; the cost past the limit is not measured. `a_context_without_units_costs_no_geometry`
- **5051826092** (products.rs, scale in `placed_layers`): fixed. A placement has the scale of the unit the body is read in. `a_placed_layer_has_the_scale_of_the_unit_it_is_read_in`

Found on #463, in the reader (each test failed before its fix):

- **5051817312** (read.rs, what stands beside a base surface): fixed. The shape is dropped only where nothing but the surface and its side was in it. `what_stands_beside_a_base_surface_stays`
- **5051817317** (read.rs, a rejected bevelled height): fixed. A sheet that states several heights, or one that is none, is a conflict: no height, and `UnreadKind::Thickness`. One that states none leaves the others. `a_rejected_height_is_not_settled_by_another`
- **5051817324** (shape.rs, limit of nested curves): fixed. The limit is asked before the list is copied. `a_nested_curve_past_the_limit_is_not_copied`
- For **5051817331** on #463: `Shape::whole` says whether every body a shape lists was read. `a_shape_says_whether_it_is_whole`

On 7e5bac51 (four; each test failed before its fix):

- **5051779721** (shape.rs, one body from two related representations): fixed. An item listed again in units of the same size is one item, for bodies, surfaces, curves, points, placements, directions and measures. `what_related_representations_share_is_one`. Two older tests listed one placement or point in three representations to count the representations; they now list one of its own in each, with the expected counts unchanged.
- **5051779729** (shape.rs, a curve that carries a measure): fixed. It is a curve, and its offset no angle of the shape. `a_curve_that_carries_a_measure_is_a_curve`
- **5051779741** (read.rs, height in a related bevelled sheet): fixed. `Shape::representations` names every representation the items are from, and the height counts if one of them is a bevelled sheet. `a_related_bevelled_sheet_gives_a_cores_height`
- **5051779745** (shape.rs, surfaces made from a surface): fixed. `a_complex_surface_of_a_surface_is_read`

So that no further spelling has to be found one by one, `src/composite/shape/tests.rs` writes every entity the geometry reader takes, and those this module reads itself, as a simple and as a complex instance; what is read has to be equal (`each_carrier_reads_alike_as_a_complex_instance`). `the_rows_are_what_the_code_and_the_reader_take` holds that table against the lists in the code, and asks the geometry reader about 69 entity names, the curves and surfaces of the schema among them: one it takes and the table lacks fails the test. This found six more: `DEGENERATE_TOROIDAL_SURFACE`, `SURFACE_REPLICA`, both transformation operators and `DEFINITIONAL_REPRESENTATION` as complex instances, and a simple `COMPOSITE_CURVE_ON_SURFACE`, which was taken for a surface. A body as a complex instance is not read, as in the import, and is listed.

On cdb62259 (twelve; seven were already covered by the maintainer's points above):

- **5051386841** (parts.rs, a representation a part uses through a `SHAPE_ASPECT`): fixed. What an aspect or a property of a part shows is the part's, also through mapped items. Found beside it: a sheet a layer's aspect only maps stayed a body of the import; it goes to the layers now. `what_an_aspect_of_a_part_shows_stays_in_the_import`
- **5051386847** (read.rs, occurrences of a faulty zone): fixed. A zone's occurrences count as its chain only once the whole chain is followed. `a_faulty_zone_leaves_the_pieces_of_a_ply`
- **5051386835** (orientation.rs, offsets of other curves): fixed. The measure of another basis item is its own and no listed offset. `another_curves_own_offset_is_not_a_listed_one`
- **5051386853** (read.rs, surface found by name): fixed. The surface named so is taken, and what else the shape has stays among the table's shapes. `the_base_surface_is_the_one_named_so`
- **5051386879** (shape.rs, body plan copied per context): bounded since 0b2265f5 by the second way suggested. A body read again in a further context counts all it stands on, its faces among it, against 1,000,000 values. This test passed already. `a_body_in_many_contexts_is_bounded`
- **5051386812** (fibre of a transformed basis): fixed, point 6. `a_transformed_basis_gives_no_direction`
- **5051386857** (sides of a base surface): fixed, point 4. `of_two_different_statements_none_is_taken`
- **5051386861** (transformations of the further representations): fixed in cdb62259. `a_transformed_related_representation_is_said`
- **5051386865** (several makeups of a percentage ply): fixed, point 4: `UnreadKind::Table`. `two_makeups_of_a_percentage_ply_are_none`
- **5051386869** (shares that differ): fixed, point 4. `shares_that_differ_are_said`
- **5051386874** (several angles): fixed, point 4. `of_two_different_statements_none_is_taken`
- **5051386882** (several measures of a shape): fixed, point 4. `of_two_different_statements_none_is_taken`

On dcdd75e2:

- **5051271227** (read.rs, chain of related representations): fixed. A shape is followed through every relation, each representation once, within the limit of shape items. It ends where a part's shape begins; reader and import now take that border from one place. `a_shape_is_followed_through_every_relation`
- **5051271233** (shape.rs, complex curves in segments): fixed for any depth, not only segments: the geometry the file's representations list is brought to simple instances once, points, placements, curves and surfaces alike. `complex_instances_are_read_at_any_depth`
- **5051271238** (read.rs, transformations of the related representations): fixed. Every representation a shape takes geometry from is checked. `a_transformed_related_representation_is_said`

Found in the same places while looking for the same kind of fault, each with a test:

- An aspect's shape was not followed to related representations at all, though the import left their bodies out. `a_shape_is_followed_through_every_relation`
- A ply's shape related to a part's body took that body too. `a_plys_shape_ends_where_the_parts_begins`
- A body left out of the import with no table that has it (the shape of a sequence, the plies of a table that is a fault, what a layer's shape maps) is now said as `UnreadKind::Shape`. `a_body_left_out_of_the_import_is_read_or_said`
- A composite curve joined from composite curves was refused; it is read, within limits. `a_composite_curve_of_composite_curves_is_one_outline`, `empty_nested_curves_are_bounded`
- A thickness stated of a ply's shape was not found. `a_thickness_of_the_shape_is_the_plys`

On e55f7624:

- **5051071121** (shape.rs, complex inch with assumed millimetres): fixed. Reader and body context use the sizes the file's units state; the caller's units fill only what the file leaves out. `a_complex_inch_is_no_missing_unit`
- **5051071134** (read.rs, scale of the hidden representation): fixed. A layer's representation lists nothing for the import any more, so a shared body is read and placed in the part's own. `a_body_a_layer_lists_in_another_unit_keeps_the_parts_scale`
- **5051071094** (orientation.rs, N curves in one representation): fixed. The visits have a limit of their own and end as `TooMany`. `many_curves_in_one_representation_are_bounded`
- **5051071098** (orientation.rs, own and listed offset): fixed. They have to agree, else `CurveOffset`. `a_curves_own_offset_and_a_listed_one_have_to_agree`
- **5051071105** (parts.rs, mapped items of a layer): fixed. What a part maps too stays the part's. `a_layers_mapped_body_is_no_body_of_the_import`
- **5051071110** (read.rs, height over two thicknesses): fixed. The height counts only where no thickness is stated. `a_height_does_not_settle_two_thicknesses`
- **5051071115** (read.rs, thickness of a nested laminate): fixed. The layer has its table's thickness unless it states its own; one stated twice differently stays unknown. `a_laminate_as_a_layer_has_its_tables_thickness`
- **5051071126** (shape.rs and orientation.rs, limit reported as malformed): fixed in both. `a_curve_too_deep_is_too_many`. The copying limit itself is gone: the copy is made once for the file, so `complex_curves_over_shared_points_are_all_read` replaces the test that ran into it

Found beside those eight, on reading the diff for units, placements and nested tables, with a test each:

- The shape of a whole ply, with no `SHAPE_ASPECT`, was neither read nor taken out of the import. `a_whole_shape_of_a_ply_is_read_and_is_no_parts`
- Geometry placed by a transformation was given without a word. `a_transformed_representation_is_said`
- The table of a percentage ply's makeup was dropped. `a_percentage_ply_has_its_makeup`

final: 6a08f8b68df10063c9465036ef824826b58772ba

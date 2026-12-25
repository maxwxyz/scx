scx-step: construction geometry is a list of its own for each part

Part of #427 (step 2) and #436 (decision 5).

**Stacked** on #489 (`claude/step-unused-content-findings`, 7fa395b3), which lands first.

A surface in a `CONSTRUCTIVE_GEOMETRY_REPRESENTATION` came in as a body of the part, and everything else in one was only reported as not used. Now all of it is a list of its own for each part, and none of it is a body.

## What a caller gets

- **`ProductTree::construction`**: one `ConstructionItem` for each item and part, with the entity id, the name, a kind (body, surface, curve, set, point, placement, tessellated), the representation that lists it, the one whose units it is read in, and its placement in the part. `construction_of(instance)` gives the items of one use of the part, placed in the world.
- **`Imported::construction` and `Import::construction`**: the solids and surface models among them, read and built as before.

## Body numbers

Saved designs refer to bodies by number, so every way of counting still resolves:

| What was counted | Now |
|---|---|
| place in `Imported::bodies` | `ImportedBody::number` on every body, `Imported::numbered(n)`, `ConstructionItem::numbers` |
| place in `Import::built` | `Import::all_built()`, in the old order |
| place in `ProductTree::placed` | `PlacedBody::number`, with `ProductTree::placed_construction`; the bodies of a part that only a sketch copies had no place, and are numbered last |

A product body after a construction surface keeps its number; the gap belongs to the surface.

## Decisions

- **What is construction geometry**: a representation of that kind (simple, complex or tessellated), what a relationship of construction geometry names second (also along a chain, and of any representation kind), what their mapped items place, and what a plain relationship says is the same as one of these. That holds where a placement among them cannot be read, too. A representation that is the part's own shape is never one, whatever its kind.
- **An item the part's own representation lists too** stays a body, with its old number, and is now read in the units of the part's own representation. It is in the list as well.
- **PMI** keeps pointing at entity ids. `FileItem::Geometry` finds the item in the list. For PMI on the face of a construction surface, `on_bodies` takes `Import::all_built()`.
- **Units** are those of the representation. An item the part's own representation lists as well is read in that one's units, and the sketch places it by the ratio. If a sketch's context names no units, only its surfaces are skipped, with that cause. Before, the whole file was refused.
- **Shared lists**: at most 100,000 items for a file and a bounded walk. What is left out is said.
- **`unused.rs`** no longer reports what is in the list, what it is made of, or what a bound left out of it, as that has a warning of its own. Tessellated items are listed and still reported, as nothing reads their triangles.

## API changes

`Representation::units` is an `Arc<Context>`. New: `ProductStructure::unlocated` (what names two representations but gives no placement that can be read), `Unplaced::Unread` and `Context::length_factor`. New fields on `ProductStructure`, `Link`, `ImportedBody`, `Imported`, `Built`, `Import`, `PlacedBody` and `ProductTree`. `on_bodies` takes any iterator of `&Built`; existing calls compile unchanged. #444 changes the same function, so whichever lands second has a small conflict there.

## NIST files

All 33 files have the same bodies in the same order as before, counted with the construction surfaces. The one difference is `nist_ctc_04_asme1_rd.stp`: 2 bodies (a solid of 517 faces and a sheet, numbers 0 and 1) and 2 construction surfaces (`#14574` and `#14624`, which were 2 and 3).

## Limits

- An item gives its id, kind, units and placement, not its shape: a caller reads a plane or a curve by its id. Solids and surface models are built.
- The writer writes no construction geometry beyond what PMI needs, as before.
- A representation that a plain relationship joins to a sketch is construction geometry only where records lead from a part's shape to that sketch. In a file that gives no part a shape it stays a body, as it may be the shape itself.
- A sketch tied to no part that maps another one: what the other lists may be listed twice, once by itself and once where it is mapped.
- In a flat file near the bound of 10,000 placed bodies, those of a part that only a sketch copies count before the parts after it, so some of the latter may be left out. That is said (`BodiesLeftOut`).
- `docs/api` is not regenerated.

## Review findings at 5056eb3a

All eight apply; they have seven causes. Each has a test in `tests/construction.rs` that fails on 5056eb3a.

- **5051404937, 5051417477** (a chain through a plain representation came in as a body, and its missing units refused the file): fixed. What a relationship of construction geometry names second is construction geometry unless it is a product's own shape. Test `a_chain_of_construction_geometry_goes_through_any_kind`.
- **5051404946** (a point read in inches and mapped from a millimetre representation was placed without the ratio): fixed. The length units of all representations are known when the file has construction geometry. Test `free_geometry_of_a_part_is_read_in_the_parts_units`, second half.
- **5051417482** (ways that are too deep did not count against the bound): fixed. Every way counts before its depth is checked, and too deep is said once for each representation. Test `ways_that_are_too_deep_are_bounded`.
- **5051417485** (free geometry both the part and a sketch list was read in the sketch's units): fixed. The part's own representation comes first, whatever their order, unless its units cannot be read. Same test as 5051404946, first half.
- **5051417488** (unit warnings in the order of reading): fixed. They stand in the order of the representations. Test `unit_warnings_stand_in_the_order_of_the_representations`.
- **5051417492** (a context that does not read was read again for each item): fixed. The result is kept for each context, failures too, and skips stand in file order. The test file of 20,000 surfaces and 20,000 uncertainties ran out of an 8 GB limit before and is read in about 2 s now. Test `a_context_that_does_not_read_is_read_once`.
- **5051417495** (a skipped construction surface hid that the part has no body): fixed. Only a skipped body of a part does that. Test `a_skipped_construction_surface_is_no_body_of_the_part`.

## Review findings at bfd985f6

All six apply. Each has a test in `tests/construction.rs` that fails without its fix (run on 0c3c259c).

- **5052130927** (a sketch's mapped item or relationship whose placement cannot be read made its target a body of the part, and `NoUnits` refused the file): fixed. What is construction geometry is told from the records, whether or not their placements read. Test `construction_geometry_whose_placement_does_not_read_is_no_body`.
- **5052130915** (the copy a sketch maps of another part's own shape stood in `ProductTree::placed`): fixed. The walk keeps whether construction geometry led to a body, and such a copy is in `placed_construction`. It does not make the other part a template either, so that part stays an instance. Test `a_part_that_a_sketch_maps_is_no_body_of_the_sketchs_part`.
- **5052130921** (what a plain relationship ties to the target of a sketch's map came in as a body): fixed. Such relationships are followed; a product's own shape stays out. Test `construction_geometry_goes_through_plain_relationships`.
- **5052093771** (a surface model two sketches list was skipped where the first has no units, while its item named the second): fixed. The representation is chosen once, one whose units read first, and the body and its item use that one. Test `a_surface_two_sketches_list_is_read_by_the_one_with_units`.
- **5052093768** (a context without an angle unit counted as one without a length unit): fixed. The length factor is read by itself (`Context::length_factor`, new). A body still needs both units. Test `a_length_unit_counts_without_an_angle_unit`.
- **5052093761** (a second relationship that puts a sketch at another place was dropped): fixed. Both placements are kept, also of what is tied to the sketch in turn. The same place is given once, a way back along the relationships gives nothing more, and every way counts against the bound of the walk. Test `a_sketch_tied_at_two_places_is_at_both`.

## Review findings at 04627bc9

All eight apply; they have six causes. Each has a test in `tests/construction.rs`; those of the first five fail on 04627bc9.

- **5052347909, 5052368535** (a representation joined to a sketch by a plain relationship came in as a body, or refused the file): fixed. Construction geometry follows these relationships in a graph of its own; the limit of a product's own shape stays as it was. Test `what_is_plainly_the_same_as_a_sketch_is_construction_geometry`.
- **5052347917, 5052368530** (an item two sketches list in different units was given once): fixed. Copies are compared after the unit ratio. Test `an_item_in_two_units_is_listed_in_both`.
- **5052368524** (a part that is no longer taken for a template shifted `PlacedBody::number` of the others): fixed. Its bodies are numbered after the old sequence. Test `the_bodies_of_a_part_only_a_sketch_copies_are_numbered_last`.
- **5052347907** (a sketch whose placement cannot be read lost its part): fixed, for relationships and mapped items. The item names its part, and its placement is `Unplaced::Unread` with the entity at fault. Test `a_sketch_whose_placement_does_not_read_is_still_the_parts`.
- **5052347914** (the bound of the walk was said again and again): fixed. The walk ends there and says it once; the test's file gave 29,999 warnings before. Test `the_bound_of_the_walk_is_said_once`.
- **5052347924** (`closure` looked through a list for each representation): fixed with a set, in the same order. This changes time and no result, so its test, `a_long_chain_of_the_same_shape_is_followed`, checks the order over 30,000 representations and passes on 04627bc9 too.

## Review finding at d0d4dbdc

- **5052562907** (an ordinary relationship whose transformation cannot be read did not count as a way from a part's shape to a sketch, so what is joined to the sketch came in as a body or refused the file): applies, fixed. Every relationship that places no component counts, whether or not its transformation reads. Test `a_relationship_that_does_not_read_leads_to_a_sketch`, which fails without the fix.

## Review findings at a96503a7

Both apply and are fixed. The test of the second fails without its fix; that of the first uses the shared type, so it does not compile without it.

- **5052865652** (each representation kept its own copy of its context's uncertainties): the representations of one context now share it (`Representation::units` is an `Arc<Context>`), so the list is in memory once. Test `representations_of_one_context_share_it`. Representations that list a body grow the same way on main (3e3dc893); sharing the context ends it for them too.
- **5052865662** (a mapped item that leads to construction geometry hid all else it maps from the report): what is read is passed to the report item by item, and a mapped item counts as used without what it maps. Test `a_mesh_a_sketch_maps_beside_a_point_is_reported`. It uses a `COMPLEX_TRIANGULATED_SURFACE_SET`: the report never names a plain `TRIANGULATED_SURFACE_SET`, as `tessellated` reads that kind.

## Review findings at eb72f435

All five apply and are fixed. The tests of the first, second, fourth and fifth fail on eb72f435.

- **5053297456** (two parts that share a sketch over complex relationships each got the other's body): the walk that joins representations to a part's shape marks what only construction geometry joins to it. Such a body is in `placed_construction`, with its old number. An occurrence of one of the parts in the other is placed again too. Test `parts_that_share_a_sketch_keep_their_own_shapes`.
- **5053297461** (a sketch past `MAX_ASSEMBLY_DEPTH` was listed with no part, at a place of its own): it is left out with what hangs on it, and the warning says where the depth was met. Test `a_sketch_past_the_depth_is_left_out`.
- **5053297465** (after `MAX_VISITS` the shapes of all other parts were still gathered and sorted): the walk ends there, for bodies and for construction geometry. The test's file of 3,000 parts that share 3,000 representations was read in 1.7 s before and in 0.06 s now. Test `the_bound_of_the_walk_ends_it_for_every_part`, which checks the result, not the time.
- **5053259131** (what `MAX_CONSTRUCTION` left out was called unused too): it is no longer. Test `what_parts_share_is_listed_up_to_a_bound`: it expected that second message, and now expects only `ConstructionLeftOut`.
- **5053259125** (one `MAPPED_ITEM` in two representations, readable in one, was marked as unreadable in both): kept by representation and item. Test `a_mapped_item_is_unlocated_where_it_does_not_read` in `scx-p21`.

## Review findings at 7f8abed4

Both apply and are fixed in a02465ad. No result changes.

- **5053429969** (marking what stands past the depth gathered the whole group of like representations again for each of them): Fixed in a02465ad: the marking goes on by each representation's direct neighbours and visits each representation once. Test `what_is_cut_is_marked_once`, which counts the representations looked at: fewer than 10,000 for 1,000 like ones, and 2,002,000 without the fix.
- **5053429965** (the numbers of a split surface model were copied into each use): Fixed in a02465ad: all uses of an entity share one list, and `ConstructionItem::numbers` is an `Arc<[usize]>`. Test `the_uses_of_a_surface_share_its_numbers`.

## Checks

At a02465ad, the last commit, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 1018 passed, 0 failed, 11 ignored.
- The tests of `scx-iges`, which imports through `scx-step`: 41 passed, 0 failed.
- Bodies, placements and warnings of the 33 NIST files: the same as at bfd985f6.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At 7f8abed4, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 1016 passed, 0 failed, 11 ignored.
- The tests of `scx-iges`, which imports through `scx-step`: 41 passed, 0 failed.
- Bodies, placements and warnings of the 33 NIST files: the same as at bfd985f6.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At eb72f435, with the NIST files present:

- The unit tests of `scx-p21` and `scx-step` and the test programs `product`, `construction`, `products` and `unused`: 269 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At a96503a7, with the NIST files present:

- The unit tests of `scx-p21` and `scx-step` and the test programs `product`, `construction`, `products` and `unused`: 267 passed, 0 failed.
- Bodies, placements and warnings of the 33 NIST files: the same as at bfd985f6.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At d0d4dbdc, with the NIST files present:

- The whole tests of `scx-p21`, and those of `scx-step` (library, every test program, documentation) without `coil_groove_tip_chamfer` and `coil_groove_tip_feet`: 1005 passed, 0 failed, 7 ignored.
- The tests of `scx-iges`, which imports through `scx-step`: 41 passed, 0 failed.
- Bodies, placements and warnings of the 33 NIST files: the same as at bfd985f6.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

Before that, at bfd985f6, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 997 passed, 0 failed, 11 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.
- Bodies, placements and warnings of the 33 NIST files compared line by line with a9980f3d44: the two construction surfaces of `nist_ctc_04_asme1_rd.stp` are no longer bodies, the "construction geometry" warnings are gone, and four files have the "documents" warning that comes from #489. Nothing else differs.

The tests of `scx-iges`, which imports through `scx-step`, at the same commit: 41 passed, 0 failed, 0 ignored.

## Tests of #489 that changed

`what_a_mapped_item_places_counts_with_it` came from #489 and stays, beside the test this branch adds at the same place. It expected a mapped item in a construction sketch to be reported. This branch reads the sketch and what it places, so nothing is reported there, and the test now says so. To keep testing the rule itself, the other cases hold the mapped item with a drawn callout, which nothing reads. The case the part itself places is unchanged.

`a_listed_item_holds_all_it_is_made_of`, `a_view_and_a_symbol_hold_their_frames` and `a_tessellated_item_does_not_hide_the_exact_one` came with bcec701d. They list geometry in a construction sketch and look at what is reported of it, and this branch reads that sketch. All their cases and expected values stay. Only the sketch changed: the part maps it through more representations than the reader follows, so it is still left out and reported. The first of them also checks now that a sketch that is read takes what it is made of with it; its mapped item is not in that check, as a bare `PLACEMENT` cannot be read as a place.

Other cases in `tests/unused.rs` that expected a "construction geometry" warning now expect none.

final: a02465ad085beabc212d7a64e81a65c59f94de02

scx-step: a value of a part or an assembly that is not all there is not checked

Part of #428.

Builds on #492, which stands on #447, #482 and #488 and on the meshes of #419. Order: #447, #482, #488, #492, then this one.

## Problem

`compare` holds the values a STEP file states against what was read. Two kinds of values were compared although something was missing:

- **A part.** A mapped item that does not read, or that copies too deep, brings none of its solids. The volume, areas, centres and box of what was left were compared as if they were those of the whole part.
- **An assembly.** Where a use of a part is cyclic, is too deep or comes after the limit of 100,000 instances, the product tree has fewer children than the file. The number of children was said to differ, though the file is right.

#492 already keeps this apart for meshes and names both as its limits. Both are reproduced by tests that failed on its code (b761c2d6).

## Change

**The product tree says what it lacks.**

- `ProductTree::lacking`, from #492, has the shapes a mapped item was left out of. Each entry now also says which of the items left out is the first that may copy a solid (`solid`), and the first that may copy a surface model (`sheet`).
- `ProductTree::lacking_uses` (new) has the assemblies that lack a use of a part, with the first such occurrence and why: `UseFault::Cyclic`, `TooDeep` or `TooMany`.
- `ProductTree::bodies_cut` (new) has the instances a limit left bodies out of, and `ProductTree::dangling` (new) those whose shape lists an item that is not in the file.
- What a left out item would have brought is worked out once per file, in `src/complete.rs` (new): which representations have a solid or a surface model, themselves or by what they copy.

**What counts is the main shape.** A part's alternatives are in no total, so a use left out of a part that has a solid in an alternative alone is no loss of a solid.

**`compare` goes by it**, where it is given the product tree (`Found::placed_by`). The value is `NotChecked`, with one of these reasons:

- `Why::LeftOut { item }`: a mapped item of the part's shape was left out that may copy a body.
- `Why::UseLeftOut { occurrence, why }`: the assembly lacks a use. This goes for the number of children, the notional centroid and the centre of what is placed.
- `Why::TooMany`: a limit ended the list of bodies in the part, or before it.
- `Why::Dangling { item }`: the value is not that of the bodies read, and the shape lists an item that is not in the file.

## Before and after

| File | Value | Before | After |
|---|---|---|---|
| block of 6,000 mm³ with a mapped item that would copy it once more and does not read, file states 6,000 | volume | matches | not checked: the item was left out |
| the same, file states 12,000 | volume | differs, 50 % off | not checked: the item was left out |
| the mapped item copies only a placement or a mesh | volume | matches | matches |
| the mapped item copies only a surface model | volume | matches | matches |
| assembly with 2 uses, one of itself | number of children | 2 stated, 1 found | not checked: the use is cyclic |
| assemblies in one another, the 33rd with 1 use | its number of children | 1 stated, 0 found | not checked: the use is too deep |
| assembly with 2 uses, the first of which takes up the 100,000 instances | number of children | 2 stated, 1 found | not checked: too many before it |
| one body of a part is not in the file | centre where it is placed | differs, 3.5 mm off | not checked: the item is not in the file |
| a placement of a part is not in the file | volume | matches | matches |

## Decisions

- **Only what can make the value wrong counts.** A left out copy of a placement, a point or a mesh changes no volume. Totals of solids and of surface models stand apart: a missing surface model leaves the volume checked. The number of children goes by the uses the practice counts (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`), a centre by the uses that bring a body.
- **What is not known is not taken as complete.** A mapped item whose map the file does not have may copy anything, so it counts as one with both kinds of bodies.
- **An item that is not in the file is another matter.** Nobody knows what it was, and it can be a placement. A value that is that of the bodies read says that none of them is gone, so it still matches. Only one that does not match is left unchecked.
- **An assembly is judged where it is whole.** One used in several places can be past a limit in one and have all its children in another. The number of children is taken from the latter.
- A part whose uses are all left out is still an assembly. The totals of its own shape are `NotChecked` with `Why::Assembly`, as for any other.

## Five faults beside it, found in review

- **Triangles back to back alone** (`src/tessellated/soup.rs`, from #466). The weld takes both out. What was left passed as a closed mesh without a triangle, and such a mesh was written as a `TESSELLATED_SOLID`. It is `MeshRefusal::Empty` now, as the docs of `weld` and `closed` say, and is written as a shell.
- **The notional solids centroid in a file that is not in millimetres** (`src/validation/assembly.rs`, from #482). It can be read in two ways, and only the nearer was held against the limit. With a limit relative to size the other can hold where the nearer does not. Both are tried now; the nearer is what a difference reports.
- **Distances and sizes past every number** (`src/validation/limits.rs` and `src/validation.rs`, from #488). An infinite distance was within the limit of an infinite size. So a centroid of an assembly in a unit of 1e160 mm matched whatever it was, and so did a centre or box of a part whose size is infinite. An infinite distance or size is near nothing now. The distance of two points is also right where only its square is too large, so a centroid that is right in such a unit still matches.
- **The box of tessellated shapes** (`src/validation/meshes.rs`, from #492). It is about what the file shows, but was taken of a main shape whose meshes are all hidden, and then not checked. It goes to the part's one alternative now, as where the main shape has no mesh.
- **The test of the NIST file** (`tests/validation_meshes.rs`, from #492) passed where the file is there and cannot be read. It fails now.

`docs/research/88-pin-port-inventory.md` (from #487) names the drawn annotations among the tessellated items that are passed over.

## No check that rightly matched has changed

The answers of `compare` before (b761c2d6) and after were compared as text:

- 33 STEP files of the NIST PMI set, 230 answers: the same.
- 128 STEP files in the repository, 224 answers: the same.
- 20,000 variants of two written files (a part; an assembly in an assembly), each with one or two records dropped or a reference turned to another entity. The reader refuses 495 of them before and after, for units it does not find. In the others, 3 answers went from matching to not checked, all in one file: an assembly there had got a cyclic use. 651 went from differing to not checked.
- 3,000 variants with one to three mapped items put into their shapes, about half of them unreadable. For each of the 41,792 answers a separate script worked out from the text alone whether a body of the kind asked for is missing. Its result is that of `compare`, but for 58 answers: there the limit was reached in an earlier part, and the values of the parts after it are `Why::TooMany`. Before, these said that the part has no body.

## Limits

- Without the product tree, and in the older `check`, it is not known what is missing. Both compare as before.
- What the caller leaves out of its `PartBodies` itself is not noticed.
- An occurrence that does not read is not in the product structure at all. The number of children is still said to differ there.
- Solids of kinds that are not read (a CSG solid, for example) do not make a part incomplete, since they may be the same shape written once more.
- Where a limit ends the walk within a part, a body that another representation of the part has placed already may count as missing. The value is then not checked though it could be.
- A left out item that the file hides counts for the box too.
- #492 and `main` have moved apart (`products.rs`, `read.rs`, `lib.rs` and others), so #492 has to take over `main` first. The change that finds the representations that are one shape once per file (part of #436) touches the same functions of `products.rs`. With both in, `src/complete.rs` can take the groups from there instead of its own `related`.

## Tests

`tests/validation_incomplete.rs`, 12 tests. Each names the exact reason, and holds beside it what must still match:

- parts: `a_part_that_lacks_an_item_has_its_values_unchecked`, `a_part_that_lacks_nothing_of_a_value_is_compared`, `a_copy_too_deep_leaves_the_values_of_its_part_unchecked`, `a_part_with_bodies_past_the_limit_has_its_values_unchecked`, `a_part_that_lists_what_is_not_in_the_file_has_no_value_that_differs`, `a_part_whose_body_is_not_in_the_file_has_no_value_that_differs`
- assemblies: `an_assembly_with_a_use_in_itself_has_its_children_unchecked`, `an_assembly_with_uses_too_deep_has_its_children_unchecked`, `an_assembly_the_tree_ends_in_has_its_children_unchecked`, `a_placed_assembly_with_a_use_in_itself_has_its_values_unchecked`, `an_assembly_with_nothing_in_the_tree_is_an_assembly`, `a_use_left_out_brings_what_its_main_shape_has`

The first forms of five of them were run on the code before the change. All five failed: the volume of the part and the centre of the placed assembly matched, and the three numbers of children differed.

For the faults found in review: `triangles_back_to_back_alone_are_no_mesh` (`tests/tessellated/items.rs`), `triangles_back_to_back_are_written_as_a_shell` (`tests/write/mesh.rs`), `each_reading_of_the_ten_has_its_own_limit` and `a_reading_past_every_number_is_none` (`tests/validation_assembly.rs`), `a_size_past_every_number_brings_nothing_near` (`tests/validation_items.rs`) and `a_box_is_not_of_a_main_shape_that_is_hidden` (`tests/validation_meshes.rs`). With the source files of each fix as they were before it, its tests fail and no other test of these programs does.

## Checks

On 660ff1be, which is on #492 at b761c2d6:

- `cargo fmt --all --check`, `cargo metadata --locked`, `cargo xtask lint` and `cargo clippy -p scx-step --all-targets -- -D warnings`: passed.
- The whole tests of `scx-step` and `scx-p21`, with the 33 NIST files: 1296 passed, 0 failed, 9 not run (those the crates mark as ignored). The long ones of `coil_groove_tip_chamfer` and `coil_groove_tip_feet` are among them.
- The answers of `compare` on the 33 NIST files (230) and on the 128 STEP files in the repository (224): the same text as on 7f9b56d8.

On 59a1c623:

- `cargo metadata --locked` for `crates/scx-lab` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- The whole tests of `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`: 196 passed, 0 failed.
- The cases of `scx-difftest` for STEP files, their replays and recorded calls (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`): 29 passed, 0 failed.

On 341bf7b5: the answers before and after the change, and the variants of files, as given above.

On 7f9b56d8: time of `scx_step::read` for 98,051 instances of parts, before and after the change: 24 ms and 22 to 27 ms.

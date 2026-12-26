scx-p21: a deeper usage adds no part, and a usage with a quantity keeps its assembly (#560)

Closes #560. Part of #436.

## Problem

Two assembly records gave a wrong tree. Both are in AP242 since Edition 1.

- A `SPECIFIED_HIGHER_USAGE_OCCURRENCE` names, from the top, one placement of a part that is more than one level down. `ProductStructure::instances` followed it as one more usage. The part stood in the top assembly once more, without a name and without a place.
- A usage with a quantity (`QUANTIFIED_ASSEMBLY_COMPONENT_USAGE`, "four screws here") is written as one instance of several types. The reader took its first record, which has none of the attributes. The usage was refused with `BadParam`, and its part became a root beside its assembly.

## Change

**A higher usage is no node of the tree.** The occurrence stays in `ProductStructure::occurrences` and has the two usages it combines in `Occurrence::higher` (`upper`, `next`). Whoever follows them has the path to the placement. `Occurrence::is_placement` tells the two sorts apart.

**It has to be a path.** The upper usage starts in the same assembly, the next one ends at the same part and starts where the upper one ends, and the next one is no higher usage. One that is not is listed in `left_out` with the attribute at fault. So is one that stands on such a one, or on itself in a circle. Whoever follows `upper` comes to an end.

**An instance of several types is read by its types.** The kind is its most specific one, wherever the file lists it (`product::occurrence_of`). The attributes come from the record `PRODUCT_DEFINITION_RELATIONSHIP`, the reference designator from `ASSEMBLY_COMPONENT_USAGE`.

**A quantity stays with its usage.** `Occurrence::quantity`, and `Use::quantity` in `scx-step`, have the value, whether it counts pieces, and the entity id of the unit. `units::grams`, `units::length_mm` and `validation::unit_name` read the unit. The usage is one node, as the file gives it one place.

In `scx-step`, the volume, area and centroid of an assembly are not compared with the values the file states for it where a usage in it is for another quantity than one piece: only one piece has a place. The outcome is `NotChecked` with `Why::Incomplete`. The number of children and the notional centroid are compared as before, since both count usages.

### Choices the issue leaves open

- A part that only a higher usage names is a root now. Before, the higher usage counted as its use. As nothing places it, it would otherwise be missing from the tree.
- A quantity that cannot be read (zero, negative, no number, a unit that is not in the file) is named in `left_out`. The usage stays, without a quantity.
- A `QUANTIFIED_ASSEMBLY_COMPONENT_USAGE` written as a simple instance is read too, as an `AssemblyComponentUsage` with a quantity. It was ignored before.
- A `PROMISSORY_USAGE_OCCURRENCE` places nothing, written either way, and the import lists it among what it did not use. So does a `MULTI_LEVEL_REFERENCE_DESIGNATOR`, which names a path as a higher usage does. Written as several types, both have an `ASSEMBLY_COMPONENT_USAGE` record and would otherwise have added a part once such instances are read.

## Result

| Case | Expected | Measured |
|---|---|---|
| Top > Sub > Plate, and a higher usage that names the plate from the top (file 02 of the issue) | 3 nodes, the higher usage names Sub:1, Plate:1 | the same, before 4 nodes |
| Two equal axles with two wheels each, all four wheels named from the top | 7 nodes: car, 2 axles, 4 wheels | the same, and the four names are the four wheels of the tree |
| A screw with count 4, the usage of several types (file 03) | 2 nodes, the screw below the assembly at x = 50 mm, quantity 4 | the same, unit "each", before 2 roots |
| A quantity of 0.5 kg | the unit is kept | 0.5 of a unit of 1000 g, for four ways to write the measure and two to write the usage |
| A higher usage whose parts do not fit together | in `left_out`, no node | the same, for nine ways to be wrong |
| Top part as `PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS` (file 01) | assembly with 2 plates | the same, as before |
| Trees of the NIST files and of SolidCraft's files | the same as before | the same |

For the last row, `product::read`, `instances` and `scx_step::read` ran on 237 STEP files before and after the change: the 147 in this repository with the three new ones, the 33 NIST PMI files of `corpus/manifest.tsv`, SolidCraft's 36 regression and 17 conformance files, and the 4 files of the issue. Structure, tree, world placements and warnings differ in files 02 and 03 alone, each there twice. The comparison is not in the repository. 18 of the 237 files have assembly usages, and none of the NIST files does.

A chain of 2,000 higher usages with a fault at its top gives 1,999 faults of the same length, not one that repeats the way to it for each level.

## Limits

- Nothing uses the path of a higher usage yet. The colour or tolerance of one placement is for later, as the issue says.
- The STEP writer does not write a quantity or a higher usage.
- Four screws are one node with the quantity 4, not four nodes: the file does not say where the others are.
- The quantity is not multiplied into any mass or volume.

## Fit with other pull requests

The issue names #460 and #469, which change the same files. Both have landed, and this branch has them merged. One place overlapped: `units::measure_record`, where the reader from #460 is kept. It also takes a measure item, and the quantity is read with it. #494 is open and changes `product.rs`, `products.rs` and `t_p21.rs` too. A trial merge of its head fb4d952171 conflicts in the same 15 files with and without this change.

## Checks

- At 515acdd63f, all tests of `scx-p21` and `scx-step`: 1,922 passed, 0 failed, 9 ignored in the repository. Among them the 12 new ones in `scx-p21/tests/usages.rs` and the 4 in `scx-step/tests/usages.rs`, which read the three files of the issue.
- At ad8f31119c, which only changes how one range in a test is written: that test program again (38 passed), the 9 tests `t_p21` of `scx-difftest` (it leaves the new fields out of the comparison with the pin), and all tests of `scx-iges`, `scx-cadir` and `scx-hybrid` (142 passed), 0 failed.
- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- Left to CI: the other tests of `scx-difftest`, the crates outside the workspace (`scx-fuzz`, `scx-bench`, `scx-lab`), and other platforms. None of these crates names the changed types.

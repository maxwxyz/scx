scx-step: a material that is a product of its own, or on one occurrence, is read

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is point 9 of the issue, the last one.

**Base:** stacked on `claude/step-attributes-write`. Only the commits after that branch are new here.

## What changes

`scx_step::material::read` gives the materials that properties state of a part or of some of its bodies. Its documentation named two forms it left out. Both can be read now:

- **A material on one occurrence.** The new `material::occurrences` gives the material property of a `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, or of its shape. It holds there and nowhere else.
- **A material that is a product.** For `material::read`, a `MAKE_FROM_USAGE_OPTION` from a part to a material's product now gives the part that material, with the density a property states of the product. Of several, the one with the lowest ranking counts. What a property states of the part itself goes first.

`material::products` lists the products of a file that are materials and no parts.

`write::Child` has a `material`, which is written on that occurrence and read back there. A density that is not a finite number above 0 refuses the file with `WriteError::ChildDensity`, as it does for a body.

## Decisions to look at

- **An occurrence's material has a function of its own.** `material::read` still leaves it out, as the test `what_is_not_a_material_is_not_read` from the pinned source says, and `Target` keeps its variants. A caller that reads only `material::read` cannot take an occurrence's material for the part's.
- **The attribute reader still returns such a property too,** where the file gives it a `GENERAL_PROPERTY`. For a part's material it does not. Leaving it out there as well would be one line and one changed expected value.
- **Which product is a material.** `MAKE_FROM_USAGE_OPTION` also says that a part is made from a casting or a blank. A product counts as a material where its category says so (`raw material`, or one of the seven stock materials of the CAx-IF composite materials practice 4.4), or where a part is made from it, a property states its material and it has no shape.
- **A product's density is taken only with its name.** Where the part states another material itself, the product adds nothing.
- **The material's product is still one of the import's parts,** an empty one. `material::products` lets a caller leave it out of its tree. `claude/step-composite-plies` does that for files with laminate tables.
- **Materials are written as properties, not as products.** That is the form the writer already uses for bodies and parts.

## Limits

- A category that is only a subcategory of `raw material` is not followed.
- No real file at hand has either form. The tests use small files written after the PDM schema usage guide 4.3 (section 4.5.3) and the composite materials practice 4.4 (section 3.1.3).

## Tests

`crates/scx-step/src/material_tests.rs`: a material on an occurrence and on its shape, the part keeps its own and the other occurrence has none; a product in each kind of category, with and without a name and a density; a product without a category, with and without a shape; rankings; the part's own material first; usages that name themselves or nothing.

`crates/scx-step/tests/write/attributes.rs`: two occurrences of a steel pin, one of them brass, are written and read back; each density that is none refuses the file.

## Checks run

All on the head, `286cdd0e`, which has `claude/step-attributes-write` at `fac45ea0`, with `SCX_CORPUS_CACHE` set:

- Whole tests of `scx-step`: 899 passed in 43 test programs, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` among them; 11 ignored, all marked so on `main`; 0 failed.
- Whole tests of `scx-p21`: 123 passed, 0 failed.
- `cargo xtask lint` (conflicts, format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test -p scx-difftest --test diff t_step_replay`: 1 passed.

Not run: the other tests of `scx-difftest`, and `scx-bench`.

Still open: `claude/step-export-omitted` has since changed so that what cannot be written is left out and listed by default (decision 4 of the tracker). Both stacked branches take that over next.

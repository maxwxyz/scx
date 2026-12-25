scx-step: a material that is a product of its own, or on one occurrence, is read

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is point 9 of the issue, the last one.

**Base:** stacked on `claude/step-attributes-write`. Only the commits after that branch are new here.

## What changes

`scx_step::material::read` gives the materials that properties state of a part or of some of its bodies. Its documentation named two forms it left out. Both can be read now:

- **A material on one occurrence.** The new `material::occurrences` gives the material property of a `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, or of its shape. It holds there and nowhere else.
- **A material that is a product.** For `material::read`, a `MAKE_FROM_USAGE_OPTION` from a part to a material's product now gives the part that material, with the density a property states of the product. Of several, the one with the lowest ranking counts. What a property states of the part itself goes first.

`material::products` lists the products of a file that are materials and no parts.

Products, categories, usages and shapes that are complex instances read as the simple ones do.

`write::Child` has a `material`, which is written on that occurrence and read back there. A density that is not a finite number above 0 refuses the file with `WriteError::ChildDensity`, as it does for a body: that is damaged input, not something the format cannot hold.

## Decisions to look at

- **An occurrence's material has a function of its own.** `material::read` still leaves it out, as the test `what_is_not_a_material_is_not_read` from the pinned source says, and `Target` keeps its variants. A caller that reads only `material::read` cannot take an occurrence's material for the part's.
- **The attribute reader still returns such a property too,** where the file gives it a `GENERAL_PROPERTY`. For a part's material it does not. Leaving it out there as well would be one line and one changed expected value.
- **Which product is a material.** `MAKE_FROM_USAGE_OPTION` also says that a part is made from a casting or a blank. A product counts as a material where its category says so (`raw material`, or one of the seven stock materials of the CAx-IF composite materials practice 4.4), or where a part is made from it, a property states its material and it has no shape.
- **A product's density is taken only with its name.** Where the part states another material itself, the product adds nothing.
- **The material's product is still one of the import's parts,** an empty one. `material::products` lets a caller leave it out of its tree. `claude/step-composite-plies` does that for files with laminate tables.
- **A name of more than 4,096 bytes is not taken as a material's name.** Many parts can share one material and each keeps its name, so a small file could otherwise ask for a very large result. The property is then listed by the attribute reader as a text that is too long. A product with such a name goes by its id.
- **Materials are written as properties, not as products.** That is the form the writer already uses for bodies and parts.

## Limits

- A category that is only a subcategory of `raw material` is not followed.
- No real file at hand has either form. The tests use small files written after the PDM schema usage guide 4.3 (section 4.5.3) and the composite materials practice 4.4 (section 3.1.3).

## Tests

`crates/scx-step/src/material_tests.rs`: a material on an occurrence and on its shape, the part keeps its own and the other occurrence has none; a product in each kind of category, with and without a name and a density; a product without a category, with and without a shape; rankings; the part's own material first; usages that name themselves or nothing; the same as complex instances; a name at the limit and one past it.

`crates/scx-step/tests/write/attributes.rs`: two occurrences of a steel pin, one of them brass, are written and read back; each density that is none refuses the file.

## Checks run

**final: `a4534e17`**, which contains `claude/step-attributes-write` at `16562173`, `claude/step-attributes-read` at `d53a3a71` and `claude/step-export-omitted` at `a20d18af`. `SCX_CORPUS_CACHE` was set for all tests.

On `a4534e17`:

- `scx-step`: the library's 168 tests, the 51 of `attributes` and the 88 of `write` passed, 0 failed.
- Whole tests of `scx-p21`: 125 passed, 0 failed.
- `t_step_replay` of `scx-difftest`, which uses the changed writer: 1 passed.
- `cargo fmt --all --check`: clean.
- `cargo xtask lint`: passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

On `5fe46626`, before the last merge of `claude/step-attributes-write`, where the larger run was:

- `scx-step` without the two long tests `coil_groove_tip_chamfer` and `coil_groove_tip_feet`: 925 passed in 41 test programs (the library and the other 40 of `tests/`), 7 ignored, 0 failed.
- Whole tests of `scx-p21`: 125 passed, 0 failed.
- `t_step_replay` of `scx-difftest`, which uses the changed writer: 1 passed.
- Format, `cargo xtask lint` and Clippy over the workspace: clean.

On `f43e50a0`, before the merge ahead of that, where the whole tests ran last:

- Whole tests of `scx-step`: 927 passed in 43 test programs, the two long ones among them; 11 ignored, all marked so on `main`; 0 failed.
- Whole tests of `scx-p21`: 124 passed, 0 failed.

Since then came `b6cc3d09`, `fd61b886` and `d53a3a71` of `claude/step-attributes-read`, which change how the units of attributes and material densities are read and named, `16562173` of `claude/step-attributes-write`, two cases in a test, and `5fe46626`, a Clippy fix in one test. The two long tests do not use any of that.

On `1f63c4a8`, run once and not part of the branch: the check of complex instances described in `claude/step-attributes-read`, here also for `products` and `occurrences`. No difference in the 33 NIST files and in 59 small files of the tests.

Not run: the other tests of `scx-difftest`, and `scx-bench`.

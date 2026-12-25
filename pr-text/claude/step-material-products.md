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
- **Which product is a material.** `MAKE_FROM_USAGE_OPTION` also says that a part is made from a casting or a blank. A product counts as a material where its category says so (`raw material`, or one of the seven stock materials of the CAx-IF composite materials practice 4.4), or where a part is made from it, a property states its material and it has no shape. Its shape counts as the product reader takes it, also where a plain `PROPERTY_DEFINITION` has it.
- **A product's density is taken only with its name.** Where the part states another material itself, the product adds nothing.
- **The material's product is still one of the import's parts.** `material::products` lets a caller leave it out of its tree. A product that only its property makes a material has no shape. One in a material's category may have a shape, and its bodies are in the import then, so being listed does not mean that it is empty. `claude/step-composite-plies` leaves listed products out for files with laminate tables.
- **A name of more than 4,096 bytes is not taken as a material's name.** Many parts can share one material and each keeps its name, so a small file could otherwise ask for a very large result. The property is then listed by the attribute reader as a text that is too long. A product with such a name goes by its id.
- **Materials are written as properties, not as products.** That is the form the writer already uses for bodies and parts.

## Limits

- A category that is only a subcategory of `raw material` is not followed.
- No real file at hand has either form. The tests use small files written after the PDM schema usage guide 4.3 (section 4.5.3) and the composite materials practice 4.4 (section 3.1.3).

## Tests

`crates/scx-step/src/material_tests.rs`: a material on an occurrence and on its shape, the part keeps its own and the other occurrence has none; a product in each kind of category, with and without a name and a density; a product without a category, with and without a shape; rankings; the part's own material first; usages that name themselves or nothing; the same as complex instances; a name at the limit and one past it; the name of a product that 20,000 parts are made from, looked through once; the name that 20,000 occurrences and 20,000 parts share, looked through once; a product with a shape in a material's category, which is listed.

`crates/scx-step/tests/write/attributes.rs`: two occurrences of a steel pin, one of them brass, are written and read back; each density that is none refuses the file.

## Review findings

**5052120042:** Correct, fixed in `23c88e86`. A `PROPERTY_DEFINITION` of the product that a `SHAPE_DEFINITION_REPRESENTATION` gives a representation is its shape, as in the product reader. Such a product is a part and no longer in `material::products`. The test compares both forms with what the product reader gives.

**5052120037:** Correct, fixed in `23c88e86`. The name is looked through once for each `PRODUCT`, not for each definition, because several definitions may share one. With a mebibyte of spaces before the name and 20,000 parts the test took 27.6 s before and is now part of a library run of 1.7 s.

**5052120047** and **5052120052:** Correct, fixed in `836e3f1e` of `claude/step-attributes-write`, where that code and that test are, and merged here.

**5052689156:** Correct, fixed in `ba979a93`. The trimmed name of each material is kept and used for every target that has it. With a mebibyte of spaces before the name, 20,000 occurrences and 20,000 parts took 44 s in a test build before; the test is now part of a library run of 1.8 s.

**5052689161:** Correct, fixed in `ba979a93`, in `docs/research/74-step6-idiom-prep.md` and in the documentation of `material::products`. Only a product that its property makes a material has no shape. The test now reads one with a shape in a material's category, too.

## Checks run

**final: `ba979a93b`**, which contains `claude/step-attributes-write` at `95da8dc18`, `claude/step-attributes-read` at `d02bf39895`, `main` at `f61b022f` and `claude/step-export-omitted` at `a20d18af`. `SCX_CORPUS_CACHE` was set for all tests.

On `ba979a93b`:

- `scx-step` without the two long tests `coil_groove_tip_chamfer` and `coil_groove_tip_feet`: 1,004 passed in 46 test programs (the library with 186 and the other 45 of `tests/`, `attributes` with 60 and `write` with 91 among them), 7 ignored, 0 failed.
- Whole tests of `scx-p21`: 139 passed, 0 failed.
- `t_step_replay` of `scx-difftest`, which uses the changed writer: 1 passed.
- `cargo fmt --all --check`: clean.
- `cargo xtask lint`: passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- The check of complex instances described in `claude/step-attributes-read`, here also for `products` and `occurrences`, run once and not part of the branch: no difference in the 33 NIST files and in 69 small files of the tests.

Before `main` was merged in, on `f43e50a0`: whole tests of `scx-step`, 927 passed in 43 test programs, the two long ones among them, 11 ignored, 0 failed. The two long tests have not run since `main` was merged in. They use neither attributes nor materials.

Not run: the other tests of `scx-difftest`, and `scx-bench`.

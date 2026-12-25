scx-step: STEP export writes descriptions, reference designators and user attributes

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is the writing half, points 7 and 8 of the issue.

**Base:** stacked on `claude/step-attributes-read` (the reading half) and on `claude/step-export-omitted` (https://github.com/tangency-labs/scx/issues/422, itself on `claude/step-export-edition`), which is merged in because both change the writer. Only the writer's own commits are new here; the merges bring `claude/step-attributes-read` with its review rounds three to six.

## What changes

The writer leaves the description of a part empty, writes no reference designator and has no user attributes. Now:

- `write::Part` has `description` (written on the `PRODUCT`) and `attributes`.
- `write::Child` has `reference_designator` and `attributes`, and a constructor `Child::new(part, placement)`.
- `write::Body` has `face_attributes`, a list of faces with an attribute each.
- `write::Attribute` is a name, a `Value` as the reader gives it, and the name of a group.

Each attribute is written as section 5.1 of the CAx-IF recommended practices for user defined attributes 1.8 says: a `GENERAL_PROPERTY` and a `PROPERTY_DEFINITION` of the same name with an association between them, and one typed item for the value. A face's attributes are on one `SHAPE_ASPECT` for the face. A group is a property that decomposes into its members (section 5.2.2).

Each part states how many attributes it has, by what they are on and by type (section 8). An occurrence's are counted at the assembly it is in. `Written::attributes` gives the same numbers to the caller. https://github.com/tangency-labs/scx/issues/428 can check against them.

**A file without any of this is unchanged.** The test of `claude/step-export-edition` that compares a plate with PMI byte for byte with the earlier writer still passes. An attribute asks for no edition of its own (decision 3): every supported edition of AP242 holds it.

## Decisions to look at

- **What cannot be written is left out and listed,** as decision 4 of https://github.com/tangency-labs/scx/issues/436 says for PMI. The entry in `Written::omitted` has the part, the place in the input (`AttributePlace`: the list and the index in it), the name and the cause. `plan` gives the same list before anything is written. With `OnUnwritable::Refuse` the first one refuses the file as `WriteError::Attribute`. Nothing else rests on an attribute, and the numbers the file states are of what is in it. The causes: a name that readers take for a PMI note, a validation property or a material; a number that is not finite; a unit that does not measure the quantity; a quantity the schema has no type for; a face the body does not have.
- **A whole number is written as a real** (`3.`), as section 7.2 asks. Above 9e15 a real does not hold every whole number, so a larger one is written as an integer.
- **A unit known only by its name** is written with the name and no size, so that the value comes back as it was. A product with a fractional exponent or one past 9 (`metre second^-0.5`) is written that way too. A product of SI units (`kilogram metre^-3`) is written as those units, so that a density has its dimension.
- **`Part` and `Child` have new public fields.** Struct literals need `..Part::default()` or `Child::new(..)`; the ones in this repository are changed, `scx-bench` among them, which was not built (it needs the pinned checkout).

## Limits

- Attributes on edges, vertices, whole bodies and PMI records can be read and are not written yet.
- An unnamed unit of a ratio, or one with a name that is not a product of SI units, is stated as having no dimension.

## Tests

`crates/scx-step/tests/write/attributes.rs`:

- Round trip: an assembly of two parts and three occurrences with numbers, revisions, descriptions, designators, attributes with units of eight quantities in a group, and materials is written in each of the four editions, read back and compared.
- Part BR-7 revision C with `coating` = ZnNi and a thickness of 0.02 mm is read back equal, with its description.
- Every kind of value and unit is read back as given, including the largest and smallest integers and text outside ASCII.
- Two occurrences keep R1 and R2 and their own attributes; the part's attributes are written once.
- Attributes on faces, also on a face between two solids, which the file has twice.
- Groups, and the numbers of section 8 for an assembly.
- Each cause: the attribute listed with its place, by `plan` and by `write`, the file equal to the one without it, and the refusal where the caller asks for it.
- The part attributes of the 17 NIST AP242 files, written on a block, are read back the same (when `SCX_CORPUS_CACHE` is set).

## Checks run

**final: `16562173`**, which contains `claude/step-attributes-read` at `d53a3a71` and `claude/step-export-omitted` at `a20d18af`. `SCX_CORPUS_CACHE` was set for all tests.

On `16562173`:

- `scx-step`: the library's 161 tests, the 51 of `attributes` and the 87 of `write` passed, 0 failed.
- Whole tests of `scx-p21`: 125 passed, 0 failed.
- `cargo fmt --all --check`: clean.
- `cargo xtask lint`: passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

On `5ead8e82`, before the last merge of `claude/step-attributes-read`, where the larger run was:

- `scx-step` without the two long tests `coil_groove_tip_chamfer` and `coil_groove_tip_feet`: 917 passed in 41 test programs (the library and the other 40 of `tests/`), 7 ignored, 0 failed.
- Whole tests of `scx-p21`: 125 passed, 0 failed.
- Format, `cargo xtask lint` and Clippy over the workspace: clean.

On `79d6d7fc`, before the merge ahead of that, where the whole tests ran last:

- Whole tests of `scx-step`: 919 passed in 43 test programs, the two long ones among them; 11 ignored, all marked so on `main`; 0 failed.
- Whole tests of `scx-p21`: 124 passed, 0 failed.

The two merges since bring `b6cc3d09`, `fd61b886` and `d53a3a71`, which change how the units of attributes and material densities are read and named; `16562173` adds two cases to a test. The two long tests do not use that.

`t_step_replay` of `scx-difftest`, which uses the changed writer: 1 passed, on `a4534e17` of `claude/step-material-products`, which contains this head. Not run: the other tests of `scx-difftest`, and `scx-bench`.

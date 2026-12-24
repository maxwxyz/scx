scx-step: STEP export writes descriptions, reference designators and user attributes

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is the writing half, points 7 and 8 of the issue.

**Base:** stacked on `claude/step-attributes-read` (the reading half) and on `claude/step-export-omitted` (https://github.com/tangency-labs/scx/issues/422, itself on `claude/step-export-edition`), which is merged in because both change the writer. Only the commits after those are new here.

## What changes

The writer leaves the description of a part empty, writes no reference designator and has no user attributes. Now:

- `write::Part` has `description` (written on the `PRODUCT`) and `attributes`.
- `write::Child` has `reference_designator` and `attributes`, and a constructor `Child::new(part, placement)`.
- `write::Body` has `face_attributes`, a list of faces with an attribute each.
- `write::Attribute` is a name, a `Value` as the reader gives it, and the name of a group.

Each attribute is written as section 5.1 of the CAx-IF recommended practices for user defined attributes 1.8 says: a `GENERAL_PROPERTY` and a `PROPERTY_DEFINITION` of the same name with an association between them, and one typed item for the value. A face's attributes are on one `SHAPE_ASPECT` for the face. A group is a property that decomposes into its members (section 5.2.2).

Each part states how many attributes it has, by what they are on and by type (section 8). An occurrence's are counted at the assembly it is in. `Written::attributes` gives the same numbers to the caller. https://github.com/tangency-labs/scx/issues/428 can check against them.

**A file without any of this is unchanged.** The test of `claude/step-export-edition` that compares a plate with PMI byte for byte with the earlier writer still passes.

## Decisions to look at

- **What cannot be written refuses the file with `WriteError::Attribute`,** or is left out and listed in `Written::omitted` when the caller asks for `OnUnwritable::LeaveOut`, as PMI records are. The causes: a name that readers take for a PMI note, a validation property or a material; a number that is not finite; a unit that does not measure the quantity; a quantity the schema has no type for; a face the body does not have.
- **A whole number is written as a real** (`3.`), as section 7.2 asks. Above 9e15 a real does not hold every whole number, so a larger one is written as an integer.
- **A unit known only by its name** is written with the name and no size, so that the value comes back as it was. A product of SI units (`kilogram metre^-3`) is written as those units, so that a density has its dimension.
- **`Part` and `Child` have new public fields.** Struct literals need `..Part::default()` or `Child::new(..)`; the ones in this repository are changed, `scx-bench` among them, which was not built (it needs the pinned checkout).

## Limits

- Attributes on edges, vertices, whole bodies and PMI records can be read and are not written yet.
- An unnamed unit of a ratio, or one with a name that is not a product of SI units, is stated as having no dimension.

## Tests

`crates/scx-step/tests/write/attributes.rs`:

- Part BR-7 revision C with `coating` = ZnNi and a thickness of 0.02 mm is read back equal, with its description.
- Every kind of value and unit is read back as given, including the largest and smallest integers and text outside ASCII.
- Two occurrences keep R1 and R2 and their own attributes; the part's attributes are written once.
- Attributes on faces, also on a face between two solids, which the file has twice.
- Groups, and the numbers of section 8 for an assembly.
- Each refusal, and the same file with the attribute left out and listed.
- The part attributes of the 17 NIST AP242 files, written on a block, are read back the same (when `SCX_CORPUS_CACHE` is set).

## Checks run

All on the head, `fac45ea0`, which has `claude/step-attributes-read` at `571b0ba3` and `claude/step-export-omitted` at `0a393338`, with `SCX_CORPUS_CACHE` set:

- Whole tests of `scx-step`: 893 passed in 43 test programs, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` among them; 11 ignored, all marked so on `main`; 0 failed.
- Whole tests of `scx-p21`: 123 passed, 0 failed.
- `cargo xtask lint` (conflicts, format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

On the head of `claude/step-material-products`, `286cdd0e`, which has this branch: `cargo test -p scx-difftest --test diff t_step_replay`, 1 passed. It is the file of `scx-difftest` that changed.

Not run: the other tests of `scx-difftest`, and `scx-bench`, whose corpus example changed only in how it fills the new fields.

Still open: `claude/step-export-omitted` has since changed so that what cannot be written is left out and listed by default (decision 4 of the tracker). This branch takes that over next.

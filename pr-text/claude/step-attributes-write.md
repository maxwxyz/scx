scx-step: STEP export writes descriptions, reference designators and user attributes

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is the writing half, points 7 and 8 of the issue.

**Base:** stacked on `claude/step-attributes-read` (the reading half) and on `claude/step-export-omitted` (https://github.com/tangency-labs/scx/issues/422, itself on `claude/step-export-edition`), which is merged in because both change the writer. Only the writer's own commits are new here; the merges bring `claude/step-attributes-read` with its review rounds three to eight and `main` at `f61b022f`. The head under "Checks run" is final, so work that needs this branch can start from it.

## What changes

The writer leaves the description of a part empty, writes no reference designator and has no user attributes. Now:

- `write::Part` has `description` (written on the `PRODUCT`) and `attributes`.
- `write::Child` has `reference_designator` and `attributes`, and a constructor `Child::new(part, placement)`.
- `write::Body` has `face_attributes`, a list of faces with an attribute each.
- `write::Attribute` is a name, a `Value` as the reader gives it, and the name of a group.

Each attribute is written as section 5.1 of the CAx-IF recommended practices for user defined attributes 1.8 says: a `GENERAL_PROPERTY` and a `PROPERTY_DEFINITION` of the same name with an association between them, and one typed item for the value. A face's attributes are on one `SHAPE_ASPECT` for the face. A group is a property that decomposes into its members (section 5.2.2).

Each part states how many attributes it has, by what they are on and by type (section 8). An occurrence's are counted at the assembly it is in. `Written::attributes` gives the same numbers to the caller. https://github.com/tangency-labs/scx/issues/428 can check against them.

**A file without any of this is unchanged.** The test of `claude/step-export-edition` that compares a plate with PMI byte for byte with the earlier writer still passes. An attribute asks for no edition of its own (decision 3): every supported edition of AP242 holds it.

**Two fixes to the reader,** for findings on this pull request:

- A value whose unit is an entity that is no unit is listed as `Reason::Unread` with that entity, also where it is in an element of a derived unit. It was returned in a unit named after the entity's type (`cartesian point`).
- Where an aspect is related twice, its items come where it is named first.

## Decisions to look at

- **What cannot be written is left out and listed,** as decision 4 of https://github.com/tangency-labs/scx/issues/436 says for PMI. The entry in `Written::omitted` has the part, the place in the input (`AttributePlace`: the list and the index in it), the name and the cause. `plan` gives the same list before anything is written. With `OnUnwritable::Refuse` the first one refuses the file as `WriteError::Attribute`. Nothing else rests on an attribute, and the numbers the file states are of what is in it. The causes: a name that readers take for a PMI note, a validation property or a material; a number that is not finite; a unit that does not measure the quantity; a quantity the schema has no type for; a face the body does not have.
- **A whole number is written as a real** (`3.`), as section 7.2 asks. Above 9e15 a real does not hold every whole number, so a larger one is written as an integer.
- **A unit known only by its name** is written with the name and no size, so that the value comes back as it was. A product with a fractional exponent or one past 9 (`metre second^-0.5`) is written that way too. A product of SI units (`kilogram metre^-3`) is written as those units, so that a density has its dimension.
- **A product of SI units must fit its quantity.** A force in `metre` is left out and listed, or refuses the file. A name that is no product of SI units says nothing about its dimension and is written as before. The schema has no type for a density, and files state one as a ratio, so a ratio may be in a unit of a dimension that no quantity of the schema has; in `metre` it may not. A plain number and a `CONTEXT_DEPENDENT_MEASURE` have no dimension and may be in any unit, one of the kernel's own such as `Unit::Millimetre` too. They are read back with the unit's name (`millimetre`), because the reader converts only quantities.
- **`Part` and `Child` have new public fields.** Struct literals need `..Part::default()` or `Child::new(..)`; the ones in this repository are changed, `scx-bench` among them, which was not built (it needs the pinned checkout).

## Limits

- Attributes on edges, vertices, whole bodies and PMI records can be read and are not written yet.
- `GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT` and `GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT` end in `_UNIT` too. A value that names such a tolerance as its unit, which no valid file does, still gets a unit named after it.
- An unnamed unit of a ratio, or one with a name that is not a product of SI units, is stated as having no dimension.

## Tests

`crates/scx-step/tests/write/attributes.rs`:

- Round trip: an assembly of two parts and three occurrences with numbers, revisions, descriptions, designators, attributes with units of eight quantities in a group, and materials is written in each of the four editions, read back and compared, each attribute as often as it was given.
- Part BR-7 revision C with `coating` = ZnNi and a thickness of 0.02 mm is read back equal, with its description.
- Every kind of value and unit is read back as given, including the largest and smallest integers, text outside ASCII and each quantity of the schema in an SI unit of its own.
- Two occurrences keep R1 and R2 and their own attributes; the part's attributes are written once.
- Attributes on faces, also on a face between two solids, which the file has twice.
- Groups, and the numbers of section 8 for an assembly.
- Each cause: the attribute listed with its place, by `plan` and by `write`, the file equal to the one without it, and the refusal where the caller asks for it.
- The part attributes of the 17 NIST AP242 files, written on a block, are read back the same (when `SCX_CORPUS_CACHE` is set).
- A plain number and a `CONTEXT_DEPENDENT_MEASURE` in each of the kernel's six units.
- The writer looks through a body's written faces once, however many of them have attributes (in `write/attributes.rs`).

`crates/scx-step/tests/attributes.rs`: six entities that are no unit, each as the unit of three kinds of value and in a derived unit, beside units without a name and currencies, which stay; five orders of related aspects.

## Review findings

**5052111684:** Correct, fixed in `836e3f1e`. The dimension of a product of SI units is compared with that of the quantity, see "A product of SI units must fit its quantity" above. One that does not fit is `AttributeCause::Unit`.

**5052119685** and **5052120047** (the latter on https://github.com/tangency-labs/scx/pull/474): Correct, fixed in `836e3f1e`. The written faces of a body are indexed by their `FaceId` in one pass, with every entity of a face that is written more than once.

**5052120052** (on https://github.com/tangency-labs/scx/pull/474, for a test of this branch): Correct, fixed in `836e3f1e`. Each attribute read back takes one of those expected, and none may be left.

**5052111678** and **5052111682** are about the reader: fixed in `6132dd61` of `claude/step-attributes-read`, which is merged here.

The eighth round of the reader brought a table of the measure types and their dimensions. `f02dfe15` drops the writer's own table of the same values and uses that one. What is written does not change.

**5052693069:** Correct, fixed in `95da8dc1`, but for the two types under "Limits". A unit is an entity whose type ends in `_UNIT`, but not in `_WITH_UNIT`, or a currency. All 61 types of unit in each of the four editions of AP242 have such a name, and a unit of a type this reader does not know stays. Anything else is `Reason::Unread`, as the unit of a value and in an element of a derived unit.

**5052693062:** Correct, fixed in `95da8dc1`. An aspect counts as read when its turn comes, not when it is queued, so of A, B, A the items of A come first. A cycle still ends.

**5052693076:** Correct, fixed in `95da8dc1`. The exception for a plain number and a `CONTEXT_DEPENDENT_MEASURE` is now before the check of the kernel's own units.

## Checks run

**final: `95da8dc18`**, which contains `claude/step-attributes-read` at `d02bf39895`, with it `main` at `f61b022f`, and `claude/step-export-omitted` at `a20d18af`. `SCX_CORPUS_CACHE` was set for all tests.

On `95da8dc18`:

- `scx-step`: the library's 177 tests, the 60 of `attributes` and the 90 of `write` passed, 0 failed.
- Whole tests of `scx-p21`: 139 passed, 0 failed.
- `cargo fmt --all --check`: clean.
- `cargo xtask lint`: passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

On `ba979a93b` of `claude/step-material-products`, which contains this head: `scx-step` without the two long tests `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, 1,004 passed in 46 test programs, 7 ignored, 0 failed. `t_step_replay` of `scx-difftest`, which uses the changed writer: 1 passed.

Before `main` was merged in, on `79d6d7fc`: whole tests of `scx-step`, 919 passed in 43 test programs, the two long ones among them, 11 ignored, 0 failed. The two long tests have not run since `main` was merged in. They do not use attributes.

Not run: the other tests of `scx-difftest`, and `scx-bench`.

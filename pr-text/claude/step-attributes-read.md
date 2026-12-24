scx-step: a STEP file's user attributes are read, typed and with their units

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is the reading half, points 1 to 6 of the issue. Writing (points 7 and 8) is `claude/step-attributes-write`, stacked on this branch. Point 9 follows after that.

## What changes

The importer gives a part one of its three descriptions and none of the user attributes a STEP file carries. This PR reads both.

**Descriptions.** `Part` gets `product_description` and `formation_description` next to `description`, which stays the `PRODUCT_DEFINITION`'s. The caller picks one.

**Attributes.** `scx_step::attributes::read(&Exchange, &Limits)` returns the attributes and a list of what is not among them, following the CAx-IF recommended practices for user defined attributes 1.8. It is a reader of the parsed file, as `material`, `validation` and `pmi` are. It needs no body and cannot fail, so it cannot stop an import.

- The value is a text, an integer, a real, yes or no, or a measure with its quantity and unit.
- Lengths and angles are in millimetres and radians, as the geometry is (0.02 in reads as 0.508 mm). Areas, volumes, masses and times are in mm², mm³, g and s. A unit whose size the file does not state is never taken for 1: the value stays as written, with the unit's name.
- An attribute is on a part, an occurrence, faces, edges, vertices or bodies, or a PMI record. It carries the name of its group.
- Both written forms are read: the `GENERAL_PROPERTY` with its association, and the older `PROPERTY_DEFINITION` alone.
- The default limits are 256 attributes for each part and 4,096 bytes for each text. What is over them is listed with its reason, as is an attribute without a value.
- Validation properties and PMI notes are listed as such and not returned a second time. So is a material, where `material::read` gives all of it; one on a face, or with a value that is neither a name nor a density, stays an attribute.

In `scx-p21`, `Definition` gets `formation_description`, and `units` gets `angle_rad` and `seconds`, which share the code of `length_mm` and `grams`.

## Decisions to look at

- **The reader is a function of its own, not a field of the import result**, like the readers for materials and validation properties.
- **4,096 bytes is for each text, name or unit name**, not for the part's texts together. The issue can be read either way; SolidCraft's reader has it for each text.
- **An occurrence has its own 256.** Attributes on faces and PMI records count with their part.
- **A `PROPERTY_DEFINITION` alone is an attribute only where it is named, on a part, and says one text.** Nothing else marks it, and a looser rule would return validation figures and shape properties. One that is not an attribute by this rule is not listed either; the promise to list what is left out is for the associations.
- **Attributes on a geometric set the writing program keeps for itself are listed, not returned.** Section 6.3 of the practice tells other systems to ignore them.
- **A shared value is read at most as often as the file has entities**, so that a small file cannot ask for a very large result.
- **A material on one occurrence is returned as an attribute,** because no reader of materials takes it yet. Point 9 of the issue adds one.

## Limits

- Density, force, temperature and other quantities are returned in the file's unit, with its name.
- Representation items other than text, integer, real, boolean and measure are listed as not read.

## Tests

`crates/scx-step/tests/attributes.rs`, 30 tests. The small files are written in the test, so no data file is added.

- All 611 associations of the 17 NIST AP242 files end as an attribute or as an entry with a reason: 367 attributes, 56 PMI notes, 184 past the limit of one part and 4 on a geometric set the writing program keeps for itself. The expected numbers for each file come from a separate script that does not use this code. The test also compares with the counts the files state about themselves. It reads the files from `SCX_CORPUS_CACHE` and passes without them.
- The three attributes of `nist_ctc_01` by name, value and target.
- 0.02 in as 0.508 mm, and every other kind of measure with its unit.
- 257 attributes give 256 and one listed. The same for a text of more than 4,096 bytes.
- An attribute without a value is listed and the body imports.
- Two occurrences with their designators and attributes, text outside ASCII in both encodings, each of the three descriptions alone, groups, both written forms, reference cycles.

`scx-p21`: the formation's description, plane angle units and time units.

## Review findings

Each was first reproduced with a test that fails on `e56fd7ee`, except the two on the documentation. No expected value of an existing test was changed.

- 5050417147, 5050429954 (a context's unit without a stated size was taken for a millimetre): fixed in `5e44dd52`. The value stays as written under the unit's name.
- 5050417154, 5050429917 (a material on a shape aspect was listed as read elsewhere although no reader gives it): fixed in `273aef80`. The same held for a value that is neither a name nor a density and for a property that only the general property calls a material; both are covered.
- 5050417159, 5050429940 (a face or edge listed twice through its oriented use): fixed in `d84fc9a1`.
- 5050429914 (a name of more than 128 spaces counted as a name): fixed in `5010578c`. A long name is looked through once, however many attributes share it.
- 5050429920 (a property without an association can be left out without being listed): not changed in behaviour, documented in `a9fd2bed`. Nothing in the file marks such a property as an attribute, and listing it would report every shape and validation property. `a_property_alone_is_read_on_a_part_with_one_text` expects exactly this.
- 5050429923 (`LeftOut::values` counted representations, not values): fixed in `2e0007a5` and `a2edf866`.
- 5050429928 (an aspect's description looked through again for each attribute): fixed in `4d314bf3`. A file with 20,000 attributes on one aspect with a description of 4 MiB took 90 s in a test build.
- 5050429934 (a size that is a datum feature too had no part): fixed in `486e1bcf`.
- 5050429946 (an aspect with items of its own was expanded where another had named them before): fixed in `4ad95fbf`.
- 5050429949 (a unit name that fails was built again for each value): fixed in `ca6a031d`.
- 5050429959 (the name a unit has from its kind was not under the limit of a text): fixed in `b58a63cc`.
- 5050429965 (the crate's summary promised that everything left out is listed): fixed in `a9fd2bed`, see 5050429920.

## Checks run

The whole tests on the new head `a9fd2bed` are still running; the results below are those of the head before the review, `e56fd7ee`, based on `main` at `3e3dc89396`. On `a9fd2bed` so far: `cargo test -p scx-step --test attributes`, 30 passed on `ca6a031d`, the commit before the documentation. The two commits after `ae2fe28a` change the form of `tests/attributes.rs` for Clippy (`0b17a93f`) and the wording of a message, three comments and the note (`e56fd7ee`).

- Whole tests of `scx-p21` and `scx-step` on `ae2fe28a`, with `SCX_CORPUS_CACHE` set: `scx-p21` 122 passed; `scx-step` 855 passed in 43 test programs (the library and all 42 of `tests/`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` among them), 11 ignored, all marked so on `main`. 0 failed.
- `cargo test -p scx-step --test attributes` on `e56fd7ee`: 19 passed, the 17 NIST files among them.
- `cargo fmt --all --check` and `cargo clippy -p scx-step --all-targets -- -D warnings` on `e56fd7ee`: clean.
- `cargo xtask lint` on `0b17a93f` (conflicts, format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings` on `0b17a93f`: clean.

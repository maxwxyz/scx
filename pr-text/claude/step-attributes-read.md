scx-step: a STEP file's user attributes are read, typed and with their units

Part of https://github.com/tangency-labs/scx/issues/420 (tracker: https://github.com/tangency-labs/scx/issues/436). This is the reading half, points 1 to 6 of the issue. Writing (points 7 and 8) is `claude/step-attributes-write`, stacked on this branch. Point 9 follows after that.

## What changes

The importer gives a part one of its three descriptions and none of the user attributes a STEP file carries. This PR reads both.

**Descriptions.** `Part` gets `product_description` and `formation_description` next to `description`, which stays the `PRODUCT_DEFINITION`'s. The caller picks one.

**Attributes.** `scx_step::attributes::read(&Exchange, &Limits)` returns the attributes and a list of what is not among them, following the CAx-IF recommended practices for user defined attributes 1.8. It is a reader of the parsed file, as `material`, `validation` and `pmi` are. It needs no body and cannot fail, so it cannot stop an import.

- The value is a text, an integer, a real, yes or no, or a measure with its quantity and unit.
- Lengths and angles are in millimetres and radians, as the geometry is (0.02 in reads as 0.508 mm). Areas, volumes, masses and times are in mm², mm³, g and s. A unit whose size the file does not state, or whose SI prefix STEP does not define, is never taken for 1: the value stays as written, with the unit's name (`second^0.5` for a derived one). A value whose unit is there but cannot be read is listed, not returned without its unit. A value without a unit of its own is in the unit its context gives for that quantity. Where the type of a unit does not say what it measures, its dimension does. Where the context has none for the value, and one of its units cannot be read or might be the value's without saying so, the value is listed.
- An attribute is on a part, an occurrence, faces, edges, vertices or bodies, or a PMI record. It carries the name of its group. A shape aspect or a PMI record of any subtype in AP242 is recognised, as a simple instance too. Where an aspect names an item that is not in the file, the attribute is listed, not returned on what is left.
- Both written forms are read: the `GENERAL_PROPERTY` with its association, and the older `PROPERTY_DEFINITION` alone.
- The default limits are 256 attributes for each part and 4,096 bytes for each text. What is over them is listed with its reason, as is an attribute without a value.
- Validation properties and PMI notes are listed as such and not returned a second time. So is a material, where `material::read` gives all of it. One on a face, with a value that is neither a name nor a density, or with another name than the one `material::read` keeps for the part, stays an attribute.

In `scx-p21`, `Definition` gets `formation_description`, and `units` gets `angle_rad` and `seconds`, which share the code of `length_mm` and `grams`. All four give `None` for a prefix STEP does not define, also through conversions, and read a unit that is a simple instance (`SI_UNIT(*,.MILLI.,.METRE.)`) as the complex one. `units::declared` gives the attributes of a named unit in either form, `units::measure_record` the value and unit of a conversion factor. How geometry reads such a unit (`unit_factor`, `context`) is unchanged here; `claude/step-unknown-si-prefix` (https://github.com/tangency-labs/scx/issues/292) changes that.

**Materials.** `material::read` now notes which properties it gives in full, and the attribute reader asks for that instead of repeating the rules. What it returns changes in three cases:

- A material on a complex `PRODUCT_DEFINITION_SHAPE`, or on an aspect whose shape is given by complex instances, is read. So is the id of a complex item without a description.
- A density in units that are simple instances, or that have a simple measure item as conversion factor, is read.
- Many aspects can share one long list of solids. The reader takes up to four items for each entity of the file from these lists. A material past that is not returned there and is an attribute instead. A file whose aspects list solids of their own does not get near this.

**Complex instances.** An entity may be written with one record for each of its types. Properties, values, units, targets and materials written that way read as the simple ones do. The reader of products and occurrences in `scx-p21` takes simple instances only, as before.

## Decisions to look at

- **The reader is a function of its own, not a field of the import result**, like the readers for materials and validation properties.
- **4,096 bytes is for each text, name or unit name**, not for the part's texts together. The issue can be read either way; SolidCraft's reader has it for each text.
- **An occurrence has its own 256.** Attributes on faces and PMI records count with their part.
- **A `PROPERTY_DEFINITION` alone is an attribute only where it is named, on a part, and says one text.** Nothing else marks it, and a looser rule would return validation figures and shape properties. One that is not an attribute by this rule is not listed either; the promise to list what is left out is for the associations.
- **Attributes on a geometric set the writing program keeps for itself are listed, not returned.** Section 6.3 of the practice tells other systems to ignore them.
- **A shared value is read at most as often as the file has entities**, so that a small file cannot ask for a very large result.
- **A material on one occurrence is returned as an attribute,** because no reader of materials takes it yet. Point 9 of the issue adds one.

- **A context with several units that all say they are of the value's quantity and differ gives `Unit::Missing`,** with no entry in the list. The file names units there and does not say which one applies. The documentation of `Unit::Missing` says so. Where one of them only has the dimension of the quantity, the value is listed.

## Limits

- Density, force, temperature and other quantities are returned in the file's unit, with its name.
- Representation items other than text, integer, real, boolean and measure are listed as not read.
- An area or a volume without a unit of its own needs an area or volume unit in its context. None is made up from the context's length unit.
- Geometry and `pmi` read units by the layout of a complex instance, as on `main`. An inch given as 2.54 of `SI_UNIT(*,.CENTI.,.METRE.)` has no size for geometry (`unit_factor`), like any unit of no stated size there. `unit_scale` in `pmi.rs` takes the prefix of a simple `SI_UNIT` from the wrong place (seen in the code, not tried). Both are left out here, because reading them changes the size of imports.

## Tests

`crates/scx-step/tests/attributes.rs`, 58 tests. The small files are written in the test, so no data file is added.

- All 611 associations of the 17 NIST AP242 files end as an attribute or as an entry with a reason: 367 attributes, 56 PMI notes, 184 past the limit of one part and 4 on a geometric set the writing program keeps for itself. The expected numbers for each file come from a separate script that does not use this code. The test also compares with the counts the files state about themselves. It reads the files from `SCX_CORPUS_CACHE` and passes without them.
- The three attributes of `nist_ctc_01` by name, value and target.
- 0.02 in as 0.508 mm, and every other kind of measure with its unit.
- Twelve units as a simple and as a complex instance side by side, each as the value's own unit, as its context's and for a number without a type. The same for conversion factors in three forms and for derived units without a stated size.
- Derived units with fractional, large and many exponents by their name, and thirteen units that cannot be read, each value listed with the entity that is the reason.
- Shape aspects of eight subtypes as simple and as complex instances, three more whose aspect attributes come after another supertype's, and six PMI records. Eight ways to name an entity that is not in the file, and a context that is missing or lacks the unit.
- Units known only by their dimension, named and derived ones, each as the value's own and as its context's. 27 contexts with a value each: which unit it gets, when it has none, and when it is listed and with which entity.
- 257 attributes give 256 and one listed. The same for a text of more than 4,096 bytes.
- An attribute without a value is listed and the body imports.
- Two occurrences with their designators and attributes, text outside ASCII in both encodings, each of the three descriptions alone, groups, both written forms, reference cycles.

`scx-p21`: the formation's description, plane angle units, time units, simple units and measure items as conversion factors, simple units of no stated size.

**One-off check of complex instances,** not part of the branch: a script wrote every simple instance whose type has supertypes as a complex one, each record with the attributes its own type declares in the AP242 schema. In the 33 NIST files (17 AP242, 16 AP203) these are 405,112 instances. Attributes, left out entries and materials were then the same as for the original, in each of these files and in 252 small files of the tests. The first run had 716 differences in the NIST files. They led to four of the fixes under "Third round" below. The other way round, with each of the 660 named units of the 33 files written as a simple instance, the attributes were the same too.

## Review findings

Each was first reproduced with a test that fails without the fix, except the two on the documentation. No expected value of an existing test was changed.

First round:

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

Second round:

- Maintainer, 24 December 21:55 UTC, and 5050591248 (a unit with a prefix such as `.KILOO.` was read as if it had none): fixed in `798dbfb5`.
- 5050589714, 5050591243 (material values the material reader discards were in neither reader): fixed in `9fe9bbf5`.
- 5050591237 (a material on a target the material reader does not follow): fixed in `9fe9bbf5`.
- 5050589716 (inherited fields of a complex `GEOMETRIC_ITEM_SPECIFIC_USAGE`): fixed in `afcd83f3`.
- 5050591255 (a context's candidates are to be filtered by their strict size): fixed in `571b0ba3`.

### Replies to the second round

**Maintainer, undefined SI prefix:** Fixed in `798dbfb5`. `length_mm`, `angle_rad`, `grams` and `seconds` give `None` for a prefix STEP does not define, also through a chain of conversions. `unit_factor` and `context` are unchanged here.

**5050589714:** Correct, fixed in `9fe9bbf5`. The material reader now says itself which properties it gives in full, and only those are left out as `Reason::Material`; one with another name or density than its target keeps stays an attribute with all of its values.

**5050589716:** Correct, fixed in `afcd83f3`. The aspect and the items are taken from the record that has them, `ITEM_IDENTIFIED_REPRESENTATION_USAGE` for a complex usage; the same is done for a complex `SHAPE_DEFINITION_REPRESENTATION`.

**5050591237:** Correct, fixed in `9fe9bbf5`. Whether a property is excluded no longer depends on the target the attribute reader finds, but on whether the material reader followed it, so this material stays an attribute on the aspect.

**5050591243:** Correct, the same as 5050589714 and fixed with it in `9fe9bbf5`. This includes other properties on the same part and a second aspect with the same solids; a property that repeats the value that is kept is still excluded.

**5050591248:** Correct, fixed in `798dbfb5`. `LENGTH_MEASURE(2.)` in `SI_UNIT(.KILOO.,.METRE.)` stays 2 in the unit `kiloometre`; how geometry reads the unit is unchanged.

**5050591255:** Correct, fixed in `571b0ba3` with the strict size as the filter. In addition, a context with several units that all have no stated size now gives none, instead of the first.

### Third round

**5050993162:** Correct, fixed in `a0a83410`. Every entry of a shared list now counts against the budget before it is looked at, also one that names nothing.

**5050991146:** Correct, fixed in `e39cef24`. The context's unit is chosen by what the value measures: masses, times, areas and volumes are converted like lengths, any other quantity gets the unit's name. A context with two different units of one quantity gives none.

**5050991155:** Correct, fixed in `2064f7a5`. What a complex `PRODUCT_DEFINITION_SHAPE` is of is taken from its `PROPERTY_DEFINITION` record, for an attribute on the shape and for one on an aspect of it. The same goes for the part number of a complex `PRODUCT_DEFINITION`.

**5050993166:** Correct, fixed in `8794fb73`. The material reader and the exclusion now use one budget and one pass, so a material is given by exactly one of them. A shared list of values is looked through once and needs no budget; only the lists of solids do, see "Materials" above.

Found while reading the whole diff again for the same patterns, each with a test that failed before:

- `548b3fef`: a complex integer, real, boolean or logical item was listed as having no value, and a complex derived SI unit lost its name.
- `9b369221`: a complex edge, vertex, solid or oriented use was `Item::Other`. An oriented shell was too, also as a simple instance.
- `5830a912`: a long label of a named unit was looked through for each derived unit that shares it (18.8 s for 20,000 of them), and a long part number compared for each property that gives it again.
- `b3ed2ec2`: a simple `CONTEXT_DEPENDENT_UNIT` or `CONVERSION_BASED_UNIT` has its label after the dimensions and lost it. A `VELOCITY_UNIT((..))` is now named by its elements.
- `3d2f132d`: a material on a complex shape was not read as one.
- `1858308c`: a complex `DRAUGHTING_MODEL_ITEM_ASSOCIATION` gave its drawing as geometry of the aspect.
- `41c4ec70`: the id of a complex material item without a description was lost.

### Fourth round

**5051480177:** Correct, fixed in `1ffd62aa`. `units::declared` now gives a named unit's own attributes for both forms, behind the dimensions of a simple instance and from the start of a complex one's record. `value.rs` and the sizes in `units.rs` that attributes and materials use are read through it. The test has twelve units in both forms side by side.

Found while checking these places:

- `1ffd62aa`: not only degrees Celsius. A simple unit has no type that says what it measures, so none was found for a value whose unit is in the context, and a length, an angle, a mass or a time in a simple unit of its own was not converted (2 cm stayed 2 `centimetre`). What it measures now follows from its SI name or its conversion factor.
- `588711cd`: a number without a type did not get the quantity of a simple unit.
- `d65d1165`: test that `material::read` reads a density in simple units, which follows from `1ffd62aa`.

Unchanged: `unknown_prefix` is asked only about units with a `LENGTH_UNIT` record, which a simple `SI_UNIT` cannot have, and `target.rs` reads no `SI_UNIT`. For what geometry reads, see "Limits".

### Fifth round

**5051775683:** Correct, fixed in `fd61b886`. A derived unit whose elements are all lengths is of an area or a volume by its exponents, also where the size of a length is not stated; the value stays as written, in the unit's name. This is for a number without a type and for a value whose unit is in the context. A `NUMERIC_MEASURE` stays a plain number in both forms, also in an `AREA_UNIT`, because the file gives it that type.

**5051775690:** Correct, fixed in `b6cc3d09`. The value of a conversion factor is now read by `units::measure_record`, which takes a simple `MEASURE_REPRESENTATION_ITEM` after its name. The sizes in `units.rs` had the same gap, so a length, an angle, a mass or a time with such a factor was not converted (2 `INCH` stayed 2 `INCH`); now it is. The test has each factor as a `.._MEASURE_WITH_UNIT`, a simple item and a complex item, in simple and complex units. How geometry reads a factor is unchanged.

### Sixth round

**5051927833:** Correct, fixed in `d53a3a71`. A derived unit's name is now made from all of its elements, with any exponent, as in `metre second^-0.5`. The bounds of eight elements and of whole exponents up to 9 are only for working out a size, so a unit past them (`metre^12`) keeps its name too; it lost it before. An element that cannot be read, an exponent among them, leaves the value out with `Reason::Unread` and the element's id.

Found while fixing it, in the same commit: a unit or an element that is not in the file, a `DERIVED_UNIT` without elements, and a unit that is no reference also gave the value without a unit and no entry. They are listed as `Reason::Dangling` or `Reason::Unread`.

### Seventh round

**5052095289:** Correct, fixed in `6132dd61`. A simple instance is now a shape aspect by a fixed list of the 110 subtypes in the four editions of AP242, not by the end of its name (`attributes/aspect.rs`). In five of them, such as `COMPONENT_FEATURE_JOINT`, the attributes of the aspect come after another supertype's, and the list has their place. `MATED_PART_RELATIONSHIP` is the one subtype left out, because it is a part's shape first; an attribute on it is listed.

**5052111678** (on https://github.com/tangency-labs/scx/pull/469, for this code): Correct, fixed in `6132dd61`. An item that is not in the file, or the item behind an oriented use, leaves the attribute out as `Reason::Dangling` with the missing id.

**5052111682** (on https://github.com/tangency-labs/scx/pull/469, for this code): Correct, fixed in `6132dd61`. A context that is not in the file is `Reason::Dangling`. A context that is there and has no unit for the value still gives `Unit::Missing`.

Found while fixing them, in the same commit:

- Ten subtypes of PMI records, such as `COMMON_DATUM` and `GEOMETRIC_TOLERANCE_WITH_MODIFIERS`, were not recognised as simple instances either.
- A missing representation of an aspect's shape, a missing aspect of a composite one, a missing shape of an aspect and a missing target of a tolerance were passed over in silence, as was a missing unit in a context that has no other for the value. All are `Reason::Dangling` now.

### Eighth round

**5052241576:** Correct, fixed in `a2bd3be8`. What a unit measures now follows from its dimensional exponents where neither its types nor its SI name nor its conversion factor says it. `CONTEXT_DEPENDENT_UNIT(#dims,'smoot')` with the dimensions of a length gives `LENGTH_MEASURE(2.)` the unit `smoot`, like the complex form. The same goes for a force or a temperature, and for a `CONVERSION_BASED_UNIT` whose factor has no type.

**5052241579:** Correct, fixed in `a2bd3be8`. The dimension of a derived unit is the sum over all of its elements, with any exponent, and no longer has the bounds of the conversion. `metre^12 centimetre^-10` is of an area, and `newton metre^-2` of a pressure. The bounds of eight elements and exponents up to 9 are left only where a size is worked out.

Both are one kind of gap, a unit that is there and dropped in silence, so the same commit closes the rest of it. Without a unit for the value, a unit of the context is listed as the reason when:

- it, one of its elements or its dimensions is not in the file (`Reason::Dangling`) or cannot be read (`Reason::Unread`), or the context's list has an entry that is no reference;
- it has no dimension, and the value is an angle, a solid angle, a ratio or of a type without a dimension;
- it has a dimension that no measure of the schema has, and the value is a ratio or of a type without a dimension;
- it is a temperature unit other than an SI one, and the value is in degrees Celsius;
- two units differ and at least one is of the quantity only by its dimension.

`Unit::Missing` without an entry is left for a context that names no unit for the quantity, and for the one case under "Decisions to look at". A unit whose type names the quantity goes before one that only has its dimension, so a `newton metre` does not disturb a `joule`. The code is in a module of its own, `attributes/measured.rs`. Each unit is looked through once, however many contexts and values share it.

### Ninth round

Two findings on the code of this branch came in on https://github.com/tangency-labs/scx/pull/469 and are fixed there, in `95da8dc1`, not here: 5052693069 (an entity that is no unit, such as a `CARTESIAN_POINT`, gives a value the unit `cartesian point`) and 5052693062 (the order of the items where an aspect is related twice).

## Merging

`main` at `f61b022f` is merged here in `22d3fbd3`. Both sides had changed how `crates/scx-p21/src/units.rs` reads a unit, and both rules hold now: a unit whose size no record states has none, as on `main`, and a simple instance is read by its own attributes for everything that is not geometry. `d02bf398` adds a test for units that both rules are about.

What is left is https://github.com/tangency-labs/scx/pull/485, where a unit with an undefined SI prefix has no size for geometry either. Here geometry still reads it as `main` does. When the two come together, in `units.rs`:

- `stated_prefix()` goes. The `si_prefix()` of https://github.com/tangency-labs/scx/pull/485 returns the same `Option` and takes its place in `in_si` and in `reading`.
- In `reading`, keep the lines of this branch with `bare` and `own`, and take `factor: prefix.unwrap_or(1.0) * base` and `stated: prefix.is_some()` from the other side.
- The last line of the test `a_prefix_step_does_not_define_states_no_size` says that geometry reads the unit as 1000 mm. That is what https://github.com/tangency-labs/scx/pull/485 changes on purpose, so the line has to expect `None`.

Tried on `d02bf398` in `units.rs` alone, not pushed: of the tests in that file this line fails, and one line of `an_undefined_si_prefix_states_no_size` of https://github.com/tangency-labs/scx/pull/485. The latter is between that branch and `main`, which now lists an uncertainty in such a unit in `unreadable_distances` and not in `distances`. The other conflicts of that branch are with `main` too, not with this one.

## Checks run

**final: `d02bf39895`**, with `main` at `f61b022f` merged in. `SCX_CORPUS_CACHE` was set for all tests.

On `d02bf39895`:

- `scx-step`: the library's 169 tests, the 58 of `attributes`, the 62 of `write` and the 8 of `unreadable_units` passed, 0 failed.
- Whole tests of `scx-p21`: 139 passed, 0 failed.
- `cargo fmt --all --check`: clean.
- `cargo xtask lint` (conflicts, format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.

On `a2bd3be8`, before `main` was merged in: the checks of complex and simple instances described under "Tests", run once, with no difference in the NIST files.

On `ba979a93` of `claude/step-material-products`, which contains this head and `main` at `f61b022f`: `scx-step` without the two long tests, 1,004 passed in 46 test programs, 7 ignored, 0 failed.

On `fd61b886`, where the larger run was:

- `scx-step` without the two long tests `coil_groove_tip_chamfer` and `coil_groove_tip_feet`: 883 passed in 41 test programs (the library and the other 40 of `tests/`), 7 ignored, 0 failed.
- Whole tests of `scx-p21`: 125 passed, 0 failed.
- Format, `cargo xtask lint` and Clippy over the workspace: clean.

On `d65d1165`, two commits before that, where the whole tests ran last:

- Whole tests of `scx-step`: 885 passed in 43 test programs, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` among them; 11 ignored, all marked so on `main`; 0 failed.
- Whole tests of `scx-p21`: 124 passed, 0 failed.

Of this branch, the commits since `d65d1165` are `b6cc3d09` and `fd61b886`, which change how the units of attributes and material densities are read, and `d53a3a71`, `6132dd61` and `a2bd3be8`, which change the attribute reader alone. The two long tests use neither.

On `41c4ec70`: `material::read` before and after this branch gave the same result on 40,000 small files made at random (8,190 materials), run once and not part of the branch. The NIST files state no material.

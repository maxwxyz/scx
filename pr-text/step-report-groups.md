scx-step: what the import report leaves out is a list, not a name ending (#561, step 1)

Part of #561, step 1, and of #427.

## Problem

The import names what a file holds and no reader takes. Two rules kept content out of that.

- A kind whose name ends in `_relationship`, `_assignment`, `_association`, `_context`, `_role`, `_unit` or `_representation_item` was silent, whatever it says. Which requirement a part has (`REQUIREMENT_ASSIGNMENT`), which part it is mated with (`MATED_PART_RELATIONSHIP`) and which material it is made of (`PRODUCT_MATERIAL_COMPOSITION_RELATIONSHIP`) end so.
- For 17 areas there was no word. `POINT_CLOUD_DATASET` was given by its entity name, which a user cannot read.

## Change

**A list of helper records replaces the endings.** `HELPERS` names the 378 kinds that only link, place, measure or hold others, or name a role. A link stands there where what it links is reported or read by itself. 169 kinds that were silent for their ending stand in a group now.

**24 groups more.** The 17 of the comment on #427, and `volumes`, `material properties`, `other uses of parts`, `external definitions`, `formulas`, `textures and other styles` and `colours and visibility of single placements`. 1,288 kinds that were given by their entity name have a group. `surfaces`, which was a case of its own in the code, is an entry of the table.

**91 kinds that only serve others are silent now.** They were given by their entity name: points on a curve or a plane, fonts and glyphs of a drawing, the general types a number or an expression names beside its own, and shape representations whose content is told by itself.

**No entity of AP242 is silent by accident.** `every_entity_of_ap242_stands_somewhere` reads the 2,417 names of Editions 1 to 4 and fails for one that is neither read, nor in a group, nor a helper. The list has names only.

**A record that is about others does not hide them.** The report counts a record as the outermost thing it belongs to: a callout holds its annotations. A quality report, a constraint, a requirement or a name does not hold what it is about. Such a group (`POINTERS`) holds records of its own alone. A free curve that a quality report names is still reported as a curve, and a formula of many records counts once. The rule for `ID_ATTRIBUTE` and its like, which went by the ending `_ATTRIBUTE`, is part of this now.

**A unit is not content.** A unit of a type AP242 does not have was silent for its ending. It stays silent, since the readers of units already name one they cannot read and the size they take for it.

Two tests of the laminate reader name the new words: `VALUE_RANGE` is given as "attributes", and the angles and sheets of a table that is only listed count as "composite plies".

### The three silent cases of the comment on #427

| Case | Now |
|---|---|
| Colour of a single placement (`CONTEXT_DEPENDENT_OVER_RIDING_STYLED_ITEM`) | Reported. It counted as read, but no reader gives it back. The same held for `CONTEXT_DEPENDENT_INVISIBILITY`, which hides one placement. |
| Content of a `GROUP` | The record that lists the content (`APPLIED_GROUP_ASSIGNMENT` and its like) is reported with its entity id, under "classes and collections". What it lists is not told. |
| Property without a `GENERAL_PROPERTY` | Open. Four readers take properties by their names. The ones for materials and laminates can say which they took, the one for attributes only for general properties, and the one for validation not at all. Until they can, the report would name properties that are read. |

## Result

| Case | Expected | Measured |
|---|---|---|
| Each of the 2,417 names | read, in a group or a helper | the same: 294 read, 1,745 in a group, 378 helpers |
| One record of each of the 17 areas, and the three links named above | the group's name | the same |
| A plain link (`PRODUCT_DEFINITION_RELATIONSHIP`, `PROPERTY_DEFINITION_RELATIONSHIP`) | silent | the same |
| A kind AP242 does not have, with one of the endings | its entity name | the same, before silent |
| A listed curve that a quality report, a constraint and a group name | still a curve | the same |
| A formula of four records | one | the same, before four entries |
| Reports of 237 STEP files | the same as before | the same, but for `QUANTIFIED_ASSEMBLY_COMPONENT_USAGE` in one file, see below |

The 237 files are the 144 STEP files of this repository, the 33 NIST PMI files of `corpus/manifest.tsv`, SolidCraft's 53 regression and conformance files, and 7 with the small assemblies of #560, three of them twice. None of them has a kind of the new groups, so they show that nothing else moved, and the tests above are what shows the new words. The comparison is not in the repository.

## Limits

- The entity names of the other protocols (AP203, AP209, AP210, AP214) are not checked. A kind only they have is given by its entity name, also with one of the seven endings.
- Written as several types, a record is counted in the group of the first of its types that has one, as before. A general type can stand before the special one.
- A plain `PRODUCT_DEFINITION_RELATIONSHIP` between two parts stays silent. A usage of several types names it too, so the kind does not tell the two apart.
- Point clouds are named, not read.
- Steps 2 and 3 of #561, the records themselves, are not part of this.

## Fit with other pull requests

- #489, which changed the same files, has landed and is in the base.
- The change for #560 reads `QUANTIFIED_ASSEMBLY_COMPONENT_USAGE` and adds the same line to `KNOWN`. Both merge without a conflict in either order. Without it, such a usage is still named, by the fault that refuses it.
- #494 is open and changes how construction geometry is reported. A trial merge of its head fb4d952171 conflicts in the same 15 files with main as with this change, `unused.rs`, `kinds.rs` and `tests/unused.rs` among them.

## Checks

- At b9afbd07b9, all tests of `scx-step`: 1,727 passed, 0 failed, 8 ignored in the repository. Among them the 4 new ones in `tests/unused.rs` and the 2 new ones on the lists.
- At b9afbd07b9, `cargo xtask lint`, which runs `cargo clippy --all-targets -- -D warnings`: passed.
- Merged with the change for #560 (ad8f31119c): the library tests and `composite`, `ids`, `unused` and `usages` of `scx-step`, 443 passed, 0 failed.
- Left to CI: the crates that use `scx-step`. The change has no new or changed public name.

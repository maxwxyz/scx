# #428 Check assemblies, faces and attributes against the values a STEP file states [open] by maxwxyz

A STEP file can carry numbers a reader checks its own result against: volume, area and centroid of each part. scx writes and checks these. For everything above and below a part it does neither: whether an assembly has all its children, whether each one sits in the right place, whether one face or one attribute got lost. And where a check cannot be made, the caller cannot tell that from a check that passed.

## Today

At scx `3e3dc89396`, `crates/scx-step/src/validation.rs` reads part values (line 109) and compares them (541, limit 1e-3 of the value). Its documentation names what is left out: shape aspects, occurrences, face and curve values. The counts and element values of PMI are written and checked (`src/pmi/counts.rs`, `src/pmi/elements.rs`). The writer adds part values by default (`src/write.rs:83`).

solidcore writes no validation values. The SolidCraft adapter compares part values on import.

## Proposed

`scx-step`, `src/validation.rs` and `src/write/validation.rs`.

1. **One answer with four outcomes**: `Matches`, `Differs { stated, found }`, `NotChecked { why }` and `NotStated`. A value in a unit that cannot be read, or on an item that did not build, is `NotChecked`. Today it looks like a pass.
2. **Assembly**: the number of children of each assembly, and the notional solids centroid. For that one a cube of 10 mm is put into every child, its centroid lying at (10, 10, 10) in the child's own axes, and the placed points are averaged.
3. **Occurrences**: the centroid of a placed part.
4. **Bodies, faces and edges**: volume, area or length of one item, as an option when writing, because it makes files larger.
5. **Attributes and notes**: the counts per type ([420](https://github.com/tangency-labs/scx/issues/420), [425](https://github.com/tangency-labs/scx/issues/425)).
6. **Tessellated shapes**: number of triangles, area, centroid ([419](https://github.com/tangency-labs/scx/issues/419)).
7. **Bounding box** of a part.
8. Limits by kind of value, with the practice's examples as defaults: 0.5 % for volume and area, 0.02 mm plus 0.1 % of the part's size for a centroid. The caller can change them.

An integer count is written as a real number, `4.`, and has to be read that way too.

## Checks

| Case | Expected |
|---|---|
| Block 10 × 20 × 30 | 6000 mm³, 2200 mm², centroid (5, 10, 15) |
| Plate 40 × 30 × 12 with two holes of ⌀6 | 13721.416 mm³ |
| Assembly of 4 blocks at x = 0, 100, 200, 300, not turned | 4 children; notional centroid (160, 10, 10) |
| The same with the fourth turned by 90° about z | the fourth cube's centroid at (290, 10, 10), so the mean is (155, 10, 10) |
| The first file with the count changed to 5 | `Differs`, stated 5, found 4 |
| One placement moved by 1 mm | the notional centroid differs by 0.25 mm and the occurrence's centroid by 1 mm |
| The volume in a unit the reader cannot size | `NotChecked` with the unit, not a pass |
| A file without any of these values | `NotStated` |
| The 33 NIST files | no value that matches today differs afterwards |

## Test files

Written by the tests. The NIST files have part and PMI values and no assembly, so the assembly cases need files of our own.

## Order

The four outcomes first, they need nothing else. Then assembly and occurrences. Attributes wait for [420](https://github.com/tangency-labs/scx/issues/420), notes for [425](https://github.com/tangency-labs/scx/issues/425), meshes for [419](https://github.com/tangency-labs/scx/issues/419).

## Sources

[Geometric and Assembly Validation Properties 4.6](https://www.mbx-if.org/home/wp-content/uploads/2024/05/rec_prac_gvp_v46.pdf): 4.4 to 4.11 values, 4.13 comparison, 5 occurrences, 7.1 number of children, 7.2 notional solids. [User Defined Attributes 1.8](https://www.mbx-if.org/home/wp-content/uploads/2024/05/rec_prac_user_def_attributes_v18.pdf), section 8.

## Related

Tracker: [436](https://github.com/tangency-labs/scx/issues/436). SolidCraft: [36633](https://github.com/tangency-labs/solidcraft/issues/36633)


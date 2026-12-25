**A dimension between two parts of an assembly is skipped with a misleading cause**

This came up while checking which inputs a tolerance study can take from a STEP file. It concerns the dimension side of PMI, so it may fit here.

The [recommended practice for PMI 4.1](https://www.mbx-if.org/home/wp-content/uploads/2024/06/rec_pracs_pmi_v41.pdf), section 9.3.4, allows a dimension between faces of two parts, or of two occurrences of one part. Each side is then a `COMPONENT_PATH_SHAPE_ASPECT`. It names the shape aspect on the part and, through a `MULTI_LEVEL_REFERENCE_DESIGNATOR`, the chain of `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s from the root down to the occurrence.

At scx `f61b022f77` neither entity appears anywhere in the crates or in `docs/`. Checked with a small hand-written file, one part used twice and two dimensions of 5 mm:

| Dimension | Result of `scx_step::pmi::read` |
|---|---|
| between two faces of the part | read: `Distance` from face `#10` to face `#11`, 5.0 |
| between the same face of occurrence one and of occurrence two | `Skipped { why: NoItems }` |

`NoItems` stands for "a shape aspect no usage names an item of" (`crates/scx-step/src/pmi.rs:813`). Here the aspect does lead to a face, by way of the occurrence.

Proposed:

- **Now:** a skip cause of its own, for example `OnOccurrence`, so that a report can name the loss.
- **Later:** each item of such a dimension carries its chain of occurrence ids. They are the ids `ProductTree` already gives in `Use::entity` (`crates/scx-step/src/products.rs:66`), so a caller finds the instance and its place in the assembly without new lookups. The dimension belongs to the root of the chain.

Checks:

- [ ] The file above gives two dimensions of 5.0. The second names occurrences one and two and the same face twice.
- [ ] A chain of two levels keeps both occurrences in order from the root.
- [ ] A chain whose occurrences do not follow one another is skipped by name.
- [ ] Files without assembly dimensions read as before.

None of the 17 NIST AP242 files holds an assembly, as [436](https://github.com/tangency-labs/scx/issues/436) notes, so this needs a file of our own. Tolerances and datums that point at an occurrence use the same two entities. They were not tried.

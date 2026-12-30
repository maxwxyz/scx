# Plan for #931: placements from another Part 21 file

Based on `main` at `54e2907924`. `scx-step`, mainly `external/points.rs`, and one
lookup in `links.rs` of `scx-p21`. Checked and corrected before the work: points 2, 3 and 6 and their tests.

**Today.** `Delivery::bind_points` and `bind_points_and_directions` copy a point or a direction from another exchange to the local REFERENCE number. Both are records without references of their own. An `AXIS2_PLACEMENT_3D` or `AXIS1_PLACEMENT` names its point and its directions by numbers of its own file, which in the root may be free or belong to something else, so it is a `WrongType` finding.

**Change**

1. A third call, `bind_placements`, takes points, directions and these two placements. The two calls of today keep what they accept and report.
2. A placement is copied together with the point and the directions it names. Those get fresh numbers, and the copy's references are changed to them. The fresh numbers are above every number in the root: those of its DATA and REFERENCE sections, and also those that a record or an anchor names and nothing defines. Otherwise a dangling `#500` of the root would be bound to a point of the other file. The numbers of the other file are never looked up in the root, so the root's own `#42` stays as it is.
3. An inner entry is looked up in the file that holds the placement. If it is itself a REFERENCE there, it is followed on through the same resolver, with the same limit on hops. For this, `links::Root` gets a lookup that starts in the document of a target it gave. It compares numbers alone.
4. The whole target is checked before any of it is copied: the point is a point, the directions are directions, `$` only where the schema allows it, nothing else in the record.
5. If an inner entry is missing or wrong, the placement is left out as a whole, with exactly one `Finding`. It names the document and the number of the entry that failed. The rest of the model still reads, and only the body that uses the placement is lost.
6. The budget is paid for each copy, the inner ones included, before it is made. A placement that several bodies use is copied and counted once, as the maintainer asked. Of several local names for one placement, each needs a record of its own, but the point and the directions are copied once for all. If the numbers above the root's run out, that is a finding, not an overflow.

**Tests** (`tests/external_join.rs` or beside it, and `external/points/tests.rs`)

- Placement `#42` of `part.stp` puts a block at (2, 3, 5), turned by 90 degrees, while the root has a `#42` of its own that is something else. Corners and volume of the block are checked against values by hand.
- An `AXIS1_PLACEMENT` as the axis of a cylinder or a revolved surface.
- A missing inner point, a missing inner direction, one of the wrong type and one that leads to a third file: one finding each, the second body still built.
- One placement for several bodies, by one local name and by two: the records copied and the units paid are counted.
- A number that the root names and nothing defines stays undefined, also when it is the highest one.
- Budget: enough exactly for all copies, and one unit less. A stop between two copies.
- The two calls of today still refuse a placement as `WrongType`.

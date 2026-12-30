# Plan for #931: placements from another Part 21 file

Based on `main` at `54e2907924`. Only `scx-step`, mainly `external/points.rs`.

**Today.** `Delivery::bind_points` and `bind_points_and_directions` copy a point or a direction from another exchange to the local REFERENCE number. Both are records without references of their own. An `AXIS2_PLACEMENT_3D` or `AXIS1_PLACEMENT` names its point and its directions by numbers of its own file, which in the root may be free or belong to something else, so it is a `WrongType` finding.

**Change**

1. A third call, `bind_placements`, takes points, directions and these two placements. The two calls of today keep what they accept and report.
2. A placement is copied together with the point and the directions it names. Those get fresh numbers above every number in the root's DATA and REFERENCE sections, and the copy's references are changed to them. The numbers of the other file are never looked up in the root, so the root's own `#42` stays as it is.
3. An inner entry is looked up in the file that holds the placement. If it is itself a REFERENCE there, it is followed on through the same resolver, with the same limit on hops.
4. The whole target is checked before any of it is copied: the point is a point, the directions are directions, `$` only where the schema allows it, nothing else in the record.
5. If an inner entry is missing or wrong, the placement is left out as a whole, with exactly one `Finding`. It names the document and the number of the entry that failed. The rest of the model still reads, and only the body that uses the placement is lost.
6. The budget is paid for each copy, the inner ones included, before it is made. Two references to the same placement pay twice. If the numbers above the root's run out, that is a finding, not an overflow.

**Tests** (`tests/external_join.rs` or beside it, and `external/points/tests.rs`)

- Placement `#42` of `part.stp` puts a block at (2, 3, 5), turned by 90 degrees, while the root has a `#42` of its own that is something else. Corners and volume of the block are checked against values by hand.
- An `AXIS1_PLACEMENT` as the axis of a cylinder or a revolved surface.
- A missing inner point, a missing inner direction, one of the wrong type and one that leads to a third file: one finding each, the second body still built.
- Budget: enough exactly for all copies, and one unit less. A stop between two copies.
- The two calls of today still refuse a placement as `WrongType`.

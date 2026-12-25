# #418 Finish the STEP reader cases still open against the pin [open] by maxwxyz

The pin ledger still has STEP reader rows marked `partial`, `unmapped` or `not-ported`. Three of them were run for this issue and are real gaps: two refuse a valid body, one puts a part in the wrong place without a word. SolidCraft reads all three files today.

## Seen in scx

Commit `3e3dc89396`, each on a small file written by hand.

**1. A straight edge without length.** A block whose loop holds a `LINE` edge that starts and ends at the same vertex is refused: `Unbuilt ... Degenerate { edge }`. The pin leaves the edge out (`Builder::bound`, ledger row 29343, [SolidCraft 31793](https://github.com/tangency-labs/solidcraft/pull/31793)).

**2. A B-spline with an end control point nothing uses.** `knots` in `crates/scx-p21/src/part42/read.rs:366` refuses a multiplicity above degree + 1: `BadParam "knot multiplicities from 1 to the degree + 1"`. The pin accepts one more at an end and drops the control point that has no effect (row PF4947, ledger 29248 to 29257, [SolidCraft 30642](https://github.com/tangency-labs/solidcraft/pull/30642)).

**3. A placement listed in a linked representation.** Some programs write the two items of an `ITEM_DEFINED_TRANSFORMATION` the other way round. scx finds out by looking which representation lists which item (`crates/scx-p21/src/product.rs:949` to 960), but only in the two representations the relationship names. The pin also counts the representations plainly linked to them (`plain_link_groups`, ledger 39958 and 39959, "needs the pin case run on scx", [SolidCraft 31491](https://github.com/tangency-labs/solidcraft/pull/31491)). In the test file the assembly's placement (50, 0, 0) and the part's origin are listed only in such linked representations and are written crossed. scx places the part at x = −50 instead of x = +50, with nothing left out and no warning.

## Proposed

1. `scx-step`: leave out an edge whose `LINE` has the same vertex at both ends, or two vertices closer than the file's uncertainty, and note it as the reader notes other collapsed edges. An edge on a closed curve with one vertex stays: that is a full turn.
2. `scx-p21`: accept an end multiplicity of degree + 2, drop the control point outside the active net and its weight, and say so. Any higher multiplicity stays refused, and the counts are checked before anything is expanded, as now.
3. `scx-p21`: build groups of representations joined by relationships without a transformation, once per file, and ask the group instead of the single representation. An item that both sides list says nothing about the order. That rule stays.
4. Then go through what is left of the `solidcore-step` rows in `docs/research/88-data/pin_fn_ledger.tsv`: 54 `partial`, 58 `unmapped`, 2 `not-ported`. Fifteen of the unmapped ones are tessellated shapes and belong to [419](https://github.com/tangency-labs/scx/issues/419). Give each of the others a case that runs, or a reason why scx does not need it. The ones most likely to matter:
   - healing along seams, row PF4938 ([25560](https://github.com/tangency-labs/solidcraft/pull/25560), [25672](https://github.com/tangency-labs/solidcraft/pull/25672), [25811](https://github.com/tangency-labs/solidcraft/pull/25811))
   - seams and poles ([28946](https://github.com/tangency-labs/solidcraft/pull/28946), [30636](https://github.com/tangency-labs/solidcraft/pull/30636), [35300](https://github.com/tangency-labs/solidcraft/pull/35300), [35360](https://github.com/tangency-labs/solidcraft/pull/35360))
   - boundaries apart from each other ([34166](https://github.com/tangency-labs/solidcraft/pull/34166)) and vertices that meet ([36265](https://github.com/tangency-labs/solidcraft/pull/36265))

These were only read in the ledger, not run.

## Checks

| Case | Expected |
|---|---|
| Block 20 × 30 × 10 with one zero-length `LINE` edge in a loop | 6000 mm³, 6 faces, 12 edges, one note |
| The same block with an edge of 5e-8 mm in a file stating 1e-7 mm | the same |
| The same block, one edge a cubic B-spline with an unused last control point | 6000 mm³, 6 faces |
| The same curve with multiplicity degree + 3 | refused, as today |
| Assembly, items crossed, listed only in linked representations | the part's origin at (50, 0, 0) |
| The same, items in the usual order | (50, 0, 0) |
| The same, one shared origin listed on both sides | (50, 0, 0) |
| Two representations linked in a ring | read in finite time, same placement |

For the assembly it is enough to test `scx_p21::product::read`: `item_1` must be the part's origin and `item_2` the assembly's placement.

One more file is worth a decision: `rod_doubled_edge.step` from SolidCraft's `tests/step-regressions` has an edge that runs twice round its loop. scx builds nothing (`Pending ... Seamless`), also with surfaces of refused bodies switched on. SolidCraft main imports the body, meshes four of its five faces and names the fifth.

## Test files

Written by the tests from formulas. `docs/research/80-step9-10-idiom-prep.md` lists the pull requests behind the open rows PF7415 and PF7806.

## Order

Before the swap. The three cases are independent of each other and can be three small pull requests. [417](https://github.com/tangency-labs/scx/issues/417) changes `assemble.rs` too, so settle which of the two goes first.

## Related

Tracker: [436](https://github.com/tangency-labs/scx/issues/436)


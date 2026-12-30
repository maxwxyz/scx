# Plan for issue 704: the agreed cases as tests

Base: main `54e29079240f810284959ef247315f2c3b088e9e`. Tests only, one commit per crate, every body in both proof modes
(`Sample` and `Prove`) with the full check. Every expected number is worked out again here from a formula, without the
kernel. The issue and its comments can't be read from this session, so the shapes are taken from the list in the order;
where the list does not fix the shape, it says so below.

| # | Case | Shape, worked out from the numbers | Expected | Test on main today | Crate |
|---|---|---|---|---|---|
| 1 | Nested cubes | cube 10, void 6, cube 2 in the void | 10³ - 6³ = 784, with the inner cube 792 | `lumps.rs` and `tp_kernel_lump.rs` have 488000 and 56000, but no record written and read back | `scx-record` |
| 2 | Weld chain 0, 0.0009, 0.0018 | sheets whose edges lie at these offsets, neighbours within 0.001 and the outer two not | the same answer in all 24 orders | `points.rs` has a chain in the unit tests, no body in every order | `scx-stitch` |
| 3 | Offset of the quartic at 7.875, 8, 8.125 | **open:** the quartic is not given; 8 is its radius of curvature at the vertex | built below 8, at and past 8 refused or with the fold cut off | to be read | `scx-offset` |
| 4 | Plate with a hole, inch and mm, one trim arc reversed | square 50.8 (2 in) with a hole of diameter 12.7 (0.5 in) | 50.8² - π·12.7²/4 = 2453.963130 mm² | `iges.rs` reads units and a reversed piece, each alone | `scx-iges` |
| 5 | Loft of a quadratic profile, mesh volumes | parabola 4 wide and 4 high over 3: z = 4 - x², length 3 | 32; with n equal chords 32 - 32/n²: 31.5, 31.875, 31.96875 for 8, 16, 32 | `loft.rs` has the parabola's exact volume, not the mesh's | `scx-make` |
| 6 | Rounded cross 83224.667 and the union beside it | **open:** bar sizes and radius are not given | 83224.667 | `crossing` tests with other numbers, to be read | `scx-blend` |
| 7 | Cube 100 with R20, R20, R2 at one corner | the three edges of one corner, in all orders | 983519.263987, by an integration of its own | `corner.rs` (`three_unequal_rounds_at_a_corner_set_back_alike_in_any_order`), other radii, to be compared | `scx-blend` |
| 8 | Loft through five circles, fold limit 2.446427806 | **open:** radii and places of the circles are not given | 2.446427806 | `loft_neck.rs`, `loft_back.rs`, to be compared | `scx-make` |
| 9 | Two cubes on a plate with one common edge | cubes of 20 that touch along one upright edge, on a plate 50 x 50 x 5 | 2·20³ + 12500 = 28500 | `pf48_49.rs`, `shared_corner.rs`, to be compared | `scx-boolean` |

Order of work: 1, 4, 5, 9, 7, 2, then 3, 6 and 8 with the missing sizes. A case that fails is not adjusted: it gets a
text `pr-text/issue-<name>.md`.

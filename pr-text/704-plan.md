# Plan for issue 704: the agreed cases as tests

Base: main `54e29079240f810284959ef247315f2c3b088e9e`. Tests only, one commit per crate, in both proof modes (`Sample` and
`Prove`) where the call has them. Every expected number is worked out again here from a formula, without the kernel. The
issue and its comments can't be read from this session, so the shapes are taken from the list in the order.

The commits lie on a line of their own directly on that main, its head is `97f70a6950ec4ee427710c7771289cac7d341f74`.

| # | Case | Shape, worked out from the numbers | Expected | Equal test on main? | State |
|---|---|---|---|---|---|
| 1 | Nested cubes, record there and back | cube 10, void 6, cube 2 in the void | 10³ - 6³ = 784, with the inner cube 792 | shapes in `lumps.rs` and `tp_kernel_lump.rs`, without a record | passes, `43ef221f05` with e231dd9816 |
| 2 | Weld chain 0, 0.0009, 0.0018 | tetrahedron, one corner written three times at these places | one vertex in all 24 orders | `weld.rs` has such a chain only as a refusal | passes, `149fa059c7` |
| 3 | Offset of the quartic at 7.875, 8, 8.125 | **open:** which quartic, a curve or a surface | not known here | not judged | waits for the shape |
| 4 | Plate with a hole, inch and mm, reversed arc | square 50.8 (2 in), hole 12.7 (0.5 in) | 50.8² - π·12.7²/4 = 2453.963130 mm² | `iges.rs` has units and a turned piece, each alone | passes, `87afcb3f51` |
| 5 | Loft of a quadratic profile, mesh volumes | `y = 4 - x²` over a length of 3 | 32, with n equal chords 32 - 32/n²: 31.5, 31.875, 31.96875 | `loft.rs` has volumes of other parabolas, no mesh | passes, `73c12cb604` |
| 6 | Rounded cross 83224.667 and the union beside it | **open:** sizes of the bars, radius, what the union is | 83224.667 | not judged | waits for the shape |
| 7 | Cube with R20, R20, R2 | side 100, the three edges of one corner, all orders | 983519.263987, own integration agrees to the last digit | `unequal_nets.rs` has 2, 2, 1 on nets in two orders | passes, `97f70a6950` |
| 8 | Loft through five circles, fold limit 2.446427806 | **open:** radii and places of the circles, and what the limit is of | 2.446427806 | not judged | waits for the shape |
| 9 | Two cubes on a plate with one common edge | plate 50 x 50 x 5, cubes of 20 | 12500 + 2·20³ = 28500 | `lumps.rs` has two cubes at an edge, without a plate | passes, `43ef221f05` with e231dd9816 |

**Needed for 3, 6 and 8:** the shapes from the issue or its comments (8125413756, 8128719373, 8162055085), as text in a message.
Nothing is guessed: a shape found by trying sizes until the number fits would prove nothing.

A case that fails is not adjusted: it gets a text `pr-text/issue-<name>.md`.

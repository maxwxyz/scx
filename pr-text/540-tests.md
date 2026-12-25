No error is known at e646c9d309. Six were found after f85338a5c8 and are fixed in e646c9d309, each with a test that fails on f85338a5c8: a cone along the wall of a bore was missing as a run; a nearest corner inside an edge that bends sharply was dropped; a corner of no angle was read as none or as a whole turn by rounding; the corner of a loop of one closed edge was read as a seam; a corner from which one of its edges bends nearer was listed; and Newton's steps that jump to and fro were taken as settled, which ended a search in `Short`. The limits are at the end.

# Test values of `nearest_places` and `rate`

All at e646c9d309 on x86-64 Linux. Lengths in mm, rates in mm per mm or mm per radian, for the motion and against it.

## 1. The cases of #523

Each row in the world frame and in three turned and moved ones. "Deviation" is the farthest that an end of a proved bracket lies from the expected value in any of the four frames, first for the gap and then for the rate. Work is in units of the budget, the most of the four frames.

| Case | Expected | Measured | Deviation gap; rate | Work |
|---|---|---|---|---|
| ⌀9.8 pin tilted 0.5° about the middle of a ⌀10 hole 10 long, more tilt | 2 pairs, one at each rim; −5.043442 and +5.043442 | 2 pairs, 0.0561769378 apart; −5.0434422928 and +5.0434422928 | 3.1e-11; 3.0e-10 | 14,301 |
| Same pin straight and centred, any shift across the axis | 1 area, the whole wall; −1 and −1 | 1 area, 0.1 apart; −1 and −1, asked along x and along (0.6, 0.8) | 1.8e-11; 6.4e-12 | 758 |
| Pin shifted 0.05 toward +x, moved along +x | 1 run along the wall; −1 and +1 | 1 run, 0.05 apart; −1 and +1 | 1.8e-11; 6.1e-10 | 1,920 |
| The same, moved along +y | same run; 0 and 0 | same run; 0 and 0 | 1.8e-11; 6.1e-10 | the same list |
| Facing squares 10 × 10, 3 apart, one turned about an axis through its middle parallel to an edge | 1 area; −5 and −5 | 1 area, 3 apart; −5 and −5 | 3.0e-11; 1.6e-10 | 6,291 |
| Ball ⌀2 midway between walls 4 apart, across the walls | 2 pairs; −1 and −1 | 2 pairs, 1 apart; −1 and −1 | 9.2e-13; 2.3e-13 | 153 |
| Ball 0.01 off the middle, `within` 0.001 | 1 pair; −1 and +1 | 1 pair, 0.99 apart; −1 and +1 | 9.2e-13; 2.3e-13 | 151 |
| Ball 0.01 off the middle, `within` 0.05 | 2 pairs, 0.99 and 1.01 apart; −1 and +1 | 2 pairs, 0.99 and 1.01 apart; −1 and +1 | 9.2e-13; 2.3e-13 | 153 |

The expected value lies in every bracket but for the rounding of the turned coordinates: the squares' gap ends at 3 − 1e-14 in one frame. The bracket of a single place is up to 3.1e-11 off.

The tests also ask the rows with the two bodies swapped.

## 2. Random cases

All from fixed seeds, all at e646c9d309, none contradicted.

| What is compared | In the suite, every fifth case | Every case, in a run of its own |
|---|---|---|
| Walks from random points of one boundary to the nearest point of the other and back, each of which has to end in a listed place | 270 pairs of bodies answered, 130 more refused by name as crossing; 3,100 ends of walks | 1,343 pairs answered, 597 more refused by name as crossing; 15,362 ends of walks |
| Rates against the differences of two proved gaps | 102 poses | 504 poses |
| Lids of 3 to 8 random corners, about half of them inside an edge, against a ball; the expected places are worked out from the polygon | 399 lids, 412 places, 66 of them at a corner inside an edge | the same, all run in the suite |

The end of a walk on an area has to lie on two faces the place names, and not only at its gap.

## 3. Checks

| Check | At | Result |
|---|---|---|
| `cargo test -p scx-bodyq` | e646c9d309 | 158 library tests and 894 in `tests/all.rs` passed, 0 failed, 3 ignored as on main |
| The random tests with every case | e646c9d309 | passed |
| `cargo clippy -p scx-bodyq --all-targets -- -D warnings` | e646c9d309 | passed |
| `cargo xtask lint` (its clippy builds the whole workspace), `cargo xtask test-list`, `cargo xtask located` | e646c9d309 | passed |
| Merged with #521 (161fce83e0) and with the change for #524 (a2ef9824a5) without a conflict, `cargo test -p scx-bodyq` | the merge of the three | 159 library tests and 914 in `tests/all.rs` passed, 0 failed |
| Tests of the crates that use scx-bodyq | f85338a5c8, not repeated since | 270 of the 274 test programs of the crates that use it passed: 10,273 tests, 0 failed. The other four have not run to the end: `all` of scx-blend and scx-boolean take too long on this machine, `diff` of scx-difftest was stopped for want of memory, and `all` of scx-offset is at 1,230 of 1,852 tests. No test of theirs has failed so far. CI has to run them |

`nearest_places` is new and nothing calls it yet. The changes since f85338a5c8 are in `contact/places.rs`, in `contact/places/` and in the tests alone.

## 4. Limits

These end in `Short`, never in a list:

- A cone that touches a cylinder all along a line, at a gap of 0. At any gap above that the line is a run.
- Two spline faces that follow each other at nearly one distance along a line, spline faces with a sharp bend inside, and coincident spline or ellipse outlines in parallel planes.
- A leaning pin in its bore with both bodies as NURBS, within 200,000 units.

The box of a large face reaches all over it, so two plates that face each other cost about the square of the number of holes in them: 5,383 units for 9 holes a plate, 86,053 for 81 and 966,518 for 324. All of it is counted, so the budget and the caller's stop bound it.

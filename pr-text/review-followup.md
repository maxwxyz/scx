# Follow-up to the bot reviews

Each fix is one commit on top of the head of its PR. "Applies" means that the note was checked against the code of that head.

| PR | Note | Place | Applies? | Commit |
|---|---|---|---|---|
| #2570 | 5092728926 | `scx-blend/src/touching_rims.rs:340` | Yes | `cd853a9be0` |
| #2573 | 5092944841 | `scx-planar/src/drawn_lines.rs:466` | Yes | `859272710a` |
| #2575 | 5092563789 | `scx-stitch/src/orient/standing.rs:99` | Yes, wrong body | `9ec428942e` |
| #2575 | 5092563773 | `scx-bodyq/src/range_along.rs:72` | Yes, no wrong body found from it | `9ec428942e` |
| #2575 | 5092563784 | `scx-stitch/src/orient/crossed.rs:269` | Yes | `9ec428942e` |
| #2576 | 5092799969, 5092799977, 5092799982 | `scx-boolean/src/at_zone.rs:117, 122, 199` | Yes | `2da5c8b6cf` |
| #2576 | 5092799987 | `scx-boolean/tests/thin_at_the_zone.rs:1639` | Yes | `2da5c8b6cf` |
| #2593 | 5092944659 | `scx-prismatic/src/hole.rs:1127` | Yes, a hole was refused | `ebe3592c98` |
| #2593 | 5092944653 | `scx-bodyq/src/crease.rs:313` | Yes | `ebe3592c98` |
| #2593 | 5092944664 | `scx-prismatic/src/opening.rs:96` | Yes | `ebe3592c98` |
| #2593 | 5092944669 | `scx-prismatic/tests/sc_b25_hole.rs:1758` | Yes | `ebe3592c98` |
| #2596 | 5092624244 | `scx-blend/src/rim_after_rim.rs:109` | Yes | `a6d0572792` |
| #2596 | 5092624247, 5092624254 | `scx-blend/src/rim_after_rim.rs:292, 403` | Yes | `a6d0572792` |
| #2597 | 5093618826 | `scx-lab/tests/script.rs` | Yes | `67678e2734` |
| #2620 | 5093305953 | `scx-boolean/src/analytics.rs:364` | Yes | `ce5cc4738e` |
| #2620 | 5093305961 | `scx-local/src/motion.rs:888` | Yes | `ce5cc4738e` |
| #2620 | 5093305971 | `scx-offset/src/direct/pull.rs:486` | Yes | `ce5cc4738e` |

## #2575

**A body inside the space was counted twice.** A cube 10 x 10 x 10 with a hood up to 15, and a block 4 x 4 inside the hood, its top a little under the roof:

| Top under the roof, in resolutions | Head of the PR | Now |
|---|---|---|
| 0.5, 1 | not filled, 1048 | not filled, 1048 |
| 1.5, 3, 5, 7 | **filled, two solids, 1547.9998 and less, nothing said** | not filled, 1048 |
| 9, 1000 | not filled, 1048 | not filled, 1048 |

The right volume of the filled space with the block in it would be 1500, so 48 was counted twice. The order of the bodies made no difference. The search for bodies in the space holds two faces clear only from eight resolutions on. A nearer one was passed on before the test whether it lies in the space, and was then taken as standing beside it because the faces are more than one resolution apart. Now the insides are asked, and only `Interiors::Disjoint` counts.

**Range of a turned round face.** For a cylinder or a cone turned inside out the heights run down the frame's axis. The bound went up it and did not hold the face. It is now checked on a bore and on a countersink too.

**Search out of work.** `ContactError::Short` with `Exhausted` is now `StitchError::Exhausted`. The test asks it with every budget below what the search needs.

New tests: `a_block_just_under_the_roof_leaves_the_space_unfilled` (three places, both orders, both modes, eight gaps) and `a_search_cut_short_is_no_answer`. `the_range_of_a_round_face_by_its_axis_holds_the_face` has two more bodies. Ran: the stitch tests of `scx-make` (64), all tests of `scx-stitch`, 153 tests of `scx-bodyq`, Clippy for the three crates.

Not part of this: the crossing test shares its budget over the pairs of faces, and a pair that uses up its share is told as undecided. So a very small budget can still end in `Touching`. That is how the checker works on main too.

## #2570

The split, the imprint and the last stitch of the trim ran on budgets of their own, and what they spent was in no report. They take what the rest has left now, and all of it is noted, whether the blend is built or not. Ran: 168 tests of `scx-blend` (4 ignored) and its unit tests (2096).

## #2573

`outline_region` leaves out a hole that is closed onto a line, and the holes after it move up. The refusal of a hole whose turning sense is not told from rounding kept the number it had after that, and named another hole of the request. It names the right one now. Ran: all tests of `scx-planar` (83 and 785).

## #2576

- The second attempt at an overlap of the resolution has what the first one left, and the report states both.
- A second attempt that runs out of work says so. Before, it answered that the overlap is thinner than the resolution, which was not known.
- The search that compares the flats of the two bodies pays for each pair and can be stopped.
- The test of the leaning overlaps runs the full check on the bodies it keeps.

Ran: all tests of `scx-boolean` (1779, 24 ignored) and its unit tests (1028).

## #2593

A face with material on both sides has no normal out of the material. The search for an opening cut across a crease asked for it, and the hole was refused where such a wall lay in a plane through the datum. The search passes over such a face now. The other three are cost and tests. Ran: all tests of `scx-prismatic`, 142 of `scx-blend` (3 ignored).

## #2596

An ask with no edge beside a rim that a round of the same ball has run over was passed over. It is refused by its place now. The steps share one budget, and the report states them all. Ran: the unit tests of `scx-blend` (2094), 363 of its other tests (6 ignored).

Not part of this, as on main: a refusal in `cone_flat::first` or `outline_region` still loses the work spent before it.

## #2597

The test of the sphere case read the radius from the point it was given, so a script that asked for another radius passed. It reads the one blend of the box now: its kind, its radius and the plane of its edges. With 0.95 of the radius in the script the test fails.

## #2620

- Both helpers that write nets back refuse a body of another document, also when it has no net to write.
- The refusal of a net that does not go back names the net. The old text blamed a setting that has nothing to do with it.
- The report of an edit between nets counts the work of reading the nets and of putting them back. In the test it said 44 units in place of 692.

Ran: the unit tests of `scx-offset`, `scx-local` and `scx-boolean` about these places, 31 tests of `scx-offset` about nets, Clippy for the three crates.

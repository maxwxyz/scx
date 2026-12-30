# Follow-up to the bot reviews

Each fix is one commit on top of the head of its PR. "Applies" means that I checked the note against the code of that head.

| PR | Note | Place | Applies? | Commit or reason |
|---|---|---|---|---|
| #2575 | 5092563789 | `scx-stitch/src/orient/standing.rs:99` | Yes, wrong body | `9ec428942e` |
| #2575 | 5092563773 | `scx-bodyq/src/range_along.rs:72` | Yes, no wrong body found from it | `9ec428942e` |
| #2575 | 5092563784 | `scx-stitch/src/orient/crossed.rs:269` | Yes | `9ec428942e` |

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

# Answers for pull request 659

Compared by reading with `ci/area-lab-pr659-land-1` at fa0ee8f26c. Nothing was built or run on that branch.

## Comment for brett19

Thanks for taking this over. I read fa0ee8f26c against three commits I had ready for the review hints. One of them you already have, two are still open there:

**1. Both outlines of a lens in one ask are refused at the bound (hint 5061853283).** [`taken_whole.rs` line 329](https://github.com/tangency-labs/scx/blob/fa0ee8f26cb106debcd2b3000a35c7b53bad3336/crates/scx-blend/src/taken_whole.rs#L329) adds a face's arcs to `arched` inside the loop, and line 334 asks `mitred` right away. `mitred` reads every asked edge and answers `None` at an arc that is not in `arched`. So with top and foot of the 2 mm lens rounded or chamfered by 1 together, the first face does not know the arcs of the second, and the answer is `TooLarge` with 0.99, though 1 builds. No wrong body comes out of it.

- Fix: https://github.com/maxwxyz/scx/commit/c1b7e84e97b5ac70bef84291014b6219067b8968 reads all such faces before the first is judged.
- Test: `arched_top_taken::both_rims_of_a_lens_used_up`. Without the fix it fails with that refusal at size 1, round, seam at 0°; with it it passes. From reading, it fails at the same place on your branch.
- It does not apply cleanly, because your loop reads outlines now. Only faces of one loop belong in the pass in front (`Top::of(body, f, plane, &uses, &[])`); a top with a post or a hole can stay as you have it.

**2. A single place on the sides of both extents is lost (hint 5061853286).** `crossing::clipped` keeps a part of the section only if its middle lies in both extents, and [`level.rs` line 114](https://github.com/tangency-labs/scx/blob/fa0ee8f26cb106debcd2b3000a35c7b53bad3336/crates/scx-ssi/src/analytic/level.rs#L114) always returns an empty list of points. Example: two tori 9/1 with their centres 19 apart, the first read over a quarter turn above the line of centres, the second over a quarter turn below it. They share two points, (9.5, 0, ±0.866) from the first centre, and the answer is `Empty`. The other closed forms return points there (`Clip::clip`). I have no body that comes out wrong because of it.

- Fix: https://github.com/maxwxyz/scx/commit/0d210feb52a2608b36ffcfa913a68752b32ecca0. A part no longer than the tolerance becomes a point too. Two crossing cylinders (`crossing::section`) leave such places out as before.
- Test: `level::tests::a_place_on_the_sides_of_both`. It fails without the fix with 0 points in place of 2.
- The commit applies without a conflict, but its test uses the field `u` of `Ring`, which comes with the tests of https://github.com/maxwxyz/scx/commit/974d709ff01e90f8d792f397573f48dbe1d86ba4. Your `sections_of_tubes_anywhere` expects no points; I expect that to hold for its random extents, but I have not run the two together.

**3. Reversed sense (hint 5061853288)** is the same change in your 521006b2f4 and in my 974d709ff0. Nothing is missing there.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

## Replies to the hints

**5061853283** (`crates/scx-blend/src/taken_whole.rs`)

> Right. With both outlines of a lens in one ask the first face was judged before the arcs of the second were known, so half the thickness was refused with 0.99 although it builds. https://github.com/maxwxyz/scx/commit/c1b7e84e97b5ac70bef84291014b6219067b8968 reads all such faces first; `both_rims_of_a_lens_used_up` fails without it. It is not on the landing branch yet.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

**5061853286** (`crates/scx-ssi/src/analytic/level.rs`)

> Right. Where a side of one extent meets a side of the other on the section, `level::section` answered that the tubes do not meet. https://github.com/maxwxyz/scx/commit/0d210feb52a2608b36ffcfa913a68752b32ecca0 returns such a place as a point, as the other closed forms do; `a_place_on_the_sides_of_both` fails without it. It is not on the landing branch yet.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

**5061853288** (`crates/scx-ssi/src/analytic/level.rs`)

> Right, and it mattered: two mirrored tubes were answered as not meeting where they have two curves. Fixed on the landing branch in https://github.com/tangency-labs/scx/commit/521006b2f4a29786bfc45bf507318efa95a75081, where `sections_of_tubes_anywhere` covers both senses.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

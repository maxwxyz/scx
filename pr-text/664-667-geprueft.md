# Checks of the eight fixes on #664, #665 and #667

All runs below were made on the finished commits. I compared the trees: each PR head holds exactly the files I tested, so the results hold for the heads too.

| PR | Head | Tested commit | Tree of both |
|---|---|---|---|
| #664 | 7b2924c665 | 5589421c52 | 685a155097 |
| #665 | 0e54239a8b | d07fb3b5b9 | 0cc052e5d0 |
| #667 | 1bb9c0ae80 | ac48f1207c | 957b4b7d07 |

## How the tests were run

The integration tests were not run as `cargo test -p scx-blend --test all`. That binary holds the tests of the whole crate and takes very long to build. I built the same test files, unchanged, in a small binary of their own: `between_faces.rs`, the second file named below, and the shared helpers `sc` and `x`. The binary is not in the repository. The tests are the same; that they are registered in `tests/all.rs` is checked by `cargo xtask lint`.

Not run: the other tests of `scx-blend` and the rest of the workspace.

## Results

| PR | Integration tests | `cargo test -p scx-blend --lib -- between::` | `cargo xtask lint` |
|---|---|---|---|
| #664 | 33 passed, 0 failed (24 `between_faces`, 9 `between_touching`) | 6 passed, 0 failed | passed |
| #665 | 49 passed, 0 failed (25 `between_faces`, 24 `between_lids`) | 8 passed, 0 failed | passed |
| #667 | 49 passed, 0 failed (25 `between_faces`, 24 `between_tapered`) | 10 passed, 0 failed | passed |

`cargo xtask lint` includes the format check and clippy.

## Which test covers which fix

"Fails without the fix" means that I put the old source back, kept the new tests and saw this test fail.

| PR | Commit on the PR | Test | Fails without the fix |
|---|---|---|---|
| #664 | 59196a1d68, two sizes for the rounds no ask names | new lines in `asks_that_say_nothing_are_refused` | not tried |
| #664 | 7b2924c665, the filling stays out of a thin tube's bore | `tubes_with_thin_walls_are_filled` | not tried with this test. A probe on the old code refused walls of 0.14 mm and less as `InTheWay` and built 0.16 mm |
| #665 | a53d63d38b, a ball or cylinder on top | `tops_on_a_ball_or_cylinder_no_wider_than_the_gap_needs` | yes |
| #665 | 906e3bef5a, the least radius | `the_least_radius_may_lie_just_below_the_most` (unit test) | it failed on a first version of the fix that missed the point; not tried on the old code |
| #665 | 0e54239a8b, the names of a round | `a_wall_parted_across_names_the_face_the_round_starts_on`, `several_gaps_in_one_call` | yes, both |
| #667 | 8f58e358f6, the source of a failure | `a_failure_below_is_the_source` | not tried |
| #667 | 5ef87e3881, reading the walls is charged and stops | `reading_the_walls_is_within_the_budget` | yes |
| #667 | 1bb9c0ae80, the names of a round | `a_wall_parted_across_names_the_face_the_round_starts_on`, `each_ask_may_name_the_sides_in_its_own_order` | yes, both |

## Found on the way, not fixed

On #667 (ac48f1207c) a later ordinary round along the foot of two separate rounds is built, but the full check does not always decide it. I tried R 16, taper 0.2, D 40, ball 8, both bosses 9 high. With a later round of 0.2 and of 1 the body is clean. With 0.4, 0.5 and 0.6 the check reports no fault and leaves four pairs of the later round's own faces open (`SsiRefused`). The test on #667 uses a later round of 1. #684 has the same limit and does not change it.

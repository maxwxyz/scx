# scx 3711 (#3416): the tests that did not finish

Measured on this machine (4 cores, dev profile), not in CI.

## Cause

The commit "Roll a rim's foot back onto its face before the side" is the cause, not a slow machine.

`back_on` in `plan.rs` asks whether a ball that rolls off its face comes back before the end of the chain. Until then it left out every face that an end face meets. The commit removed that rule completely.

The top edge of a block beside its rounded upright is such a case. The ball rolls onto the upright's round, goes on round it and never comes back. Its path turns along the planes the march takes its sections in. The march creeps toward that point in ever shorter steps and stops only at `MAX_SPANS`, after 65,536 sections. That is 262,000 units of work and about 8 s for each edge, each time a plan is made. The result was the same as before, only late.

Users would have met it: rounding one top edge beside a rounded upright took 8.3 s instead of 0.01 s.

## Fix

1. A face that stands at the end of the chain itself is left out again (`stands_at` in `plan.rs`). The chain runs on into it, so the ball does not come back. The round beside a hole of #3416 does not stand there: it only shares an edge with the end face.
2. The march over a face that has to give the ball back ends where the sections it has left cannot reach the end any more. `trace.rs` had this reading for runs past an edge's end (row PF7460), it now holds for this piece too (`Stretch::OffAndBack`). This is needed where the face is not at the end: a round along a slope under the front of a block, with the end of the block before the point where that round comes to the top.

No time limit is raised, and no test is shortened or left out.

## Times

One test at a time, limit 180 s before the commit and 140 s with it. The last column is from the run of all tests, four at a time.

| Test | 4754f1ac73 | 54d5c484f3 | Fixed |
| --- | --- | --- | --- |
| `blends::link::tests::many_points_of_three_rounds_are_read_once_each` | 8.5 s | over 140 s | 8.4 s |
| `rims_stop_at_uprights::rims_follow_a_face_they_stand_on` | 19.0 s | over 140 s | 19.9 s |
| `rim_beside_upright::a_rim_round_moves_with_either_support` | 5.6 s | over 140 s | 5.7 s |

One round on a cube of 20, upright rounded 3, rim 1.25:

| | 54d5c484f3 | Fixed |
| --- | --- | --- |
| One top edge | 8.3 s, over 262,000 units | 0.01 s, 5,463 units |
| Both top edges | 24.0 s | 0.05 s, 22,068 units |

The volumes are the same before and after.

## New tests

They count units of work, not time.

- `rim_foot_back::a_rim_beside_a_rounded_upright_is_not_followed_round_it`: one edge within 20,000 units, both within 80,000, four sizes, the volumes by hand.
- `plan::back_tests::a_ball_is_not_rolled_onto_the_face_its_edge_runs_on_into`: under 1,000 units.
- `plan::back_tests::a_ball_that_turns_away_along_a_round_is_not_followed_to_the_last_section`: under 10,000 units, the round along a slope.

## Merge with `main` 0.9.0

`main` at 6a39924916 (0.9.0) is merged in, cb12172a28. The one conflict was in `docs/research/88-pin-port-inventory.md`, where both sides are kept.

Nothing that landed makes a part of this change needless. On `main` 0.9.0 alone, block round 10:

| Shape | By hand | `main` 0.9.0 | cb12172a28 |
| --- | --- | --- | --- |
| #3416, hole r 2.5, `a` 4.5, `h` 2.4, chamfer 2.3 | 41.767944 | refused | 41.767940 |
| the same, round 2.3 | 17.230145 | refused | 17.230145 |
| #2724, the same hole, chamfer 2.6 | 54.328877 | 54.336698 | 54.328875 |
| the same, round 2.6 | 22.358412 | 22.439360 | 22.358412 |

`past_opening/rim_past_edge.rs` (#2977) is new on `main` and also about a rim that is blended past its face's edge. It does not take these shapes.

## Tests

All passed, none failed.

On 24c398b0fa, the fix on 54d5c484f3 (`main` 0.8.0), everything of the two crates except the doctests:

| | Passed | Ignored | Time, four at a time |
| --- | --- | --- | --- |
| `scx-offset`, unit tests | 714 | 0 | 39 s |
| `scx-offset`, `all` | 3193 | 40 | 40 min |
| `scx-blend`, unit tests | 2523 | 0 | 5 min |
| `scx-blend`, `all` | 6257 | 78 | 173 min, other builds ran beside it |

On cb12172a28, with `main` 0.9.0:

| | Passed | Ignored | Time, four at a time |
| --- | --- | --- | --- |
| `scx-offset`, unit tests | 718 | 0 | 39 s |
| `scx-offset`, `all`: rims, rounds, uprights, corners, blends | 990 | 8 | 19 min |
| `scx-blend`, unit tests | 2615 | 0 | 5 min |
| `scx-blend`, `all`: rims, rolls, tangent edges, overflows, end faces | 1486 | 21 | 45 min |
| `t_slice7` and `t_fillets` without `form_twin` | 78 | 1 | 10 min |
| `t_rig` | 26 | 0 | 7 min |

The three tests alone on cb12172a28: 8.6 s, 22.7 s and 5.7 s.

`cargo xtask lint`, which runs clippy on all targets, passed on both.

The 138 random plates of `pr-text/3416.md` on cb12172a28: the same counts as before the fix, no wrong volume, and no size newly refused.

**Is anything else slower?** 51 tests of between 8 and 40 s, taken evenly from both crates, ran on 4754f1ac73 and on 24c398b0fa: 969 s and 991 s of processor time. Single tests differ by up to a quarter either way, more when others run beside them. Those that seemed slower were run again alone and are not. All of the slow tests were not compared.

The slowest on 24c398b0fa, `scx-offset`:

| Test | Time |
| --- | --- |
| `procedural_rounds_shell::a_rounded_turned_spline_placed_shells_as_in_place` | 263 s |
| `rims_stop_at_uprights::rims_on_nets_follow_or_are_refused` | 210 s |
| `twisted_joins::a_low_twisted_wall_is_joined_to_its_quarter_turn` | 151 s |
| `direct::meet::a_round_cut_in_two_by_a_bore_goes_back_on_both_pieces` | 149 s |
| `acid_tower_shells::a_scaled_rounded_tower_keeps_its_rounds_or_is_refused` | 145 s |

and `scx-blend`:

| Test | Time |
| --- | --- |
| `pass_order::an_l_boss_and_an_l_pocket_round_every_corner` | 385 s |
| `pocket_corner::a_small_floor_rail_moves_with_the_turned_pocket` | 351 s |
| `ridge_crossing::a_budget_spent_in_the_crossing_test_is_said_at_every_limit` | 285 s |
| `dual_ellipse_mitre::crossed_ellipses_round_at_9_99` | 247 s |
| `circle_bite::a_round_as_high_as_the_wall_builds_beside_every_bite_proved` | 243 s |

## Also found

A round too large beside a rounded slope takes 8 s to be refused, on 4754f1ac73 already. It is another march, of the edge itself. Text in `pr-text/issue-slow-refusal-over-slope.md`. Not checked on `main` alone.

# Notes for other sessions

`417-ball-cases.rs.txt` is a test file for #417, not for a pull request of #418. Four of its tests are about the side of a ball or an ellipsoid between flats, with a rim shared with a neighbour, and round a C-shaped pocket (`a_ball_between_flats_...`, `a_ball_with_one_rim_...`, `a_ball_round_a_c_shaped_rim_...`, `an_ellipsoid_between_flats_...`). Some of them still failed on `claude/step-ball-ring-side` when they were last run there. To run it, copy it to `crates/scx-step/tests/ball_cases.rs`.

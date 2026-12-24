# Notes for other sessions

`417-ball-cases.rs.txt` is a test file for #417, not for a pull request of #418. Four of its tests are about the side of a ball or an ellipsoid between flats, with a rim shared with a neighbour, and round a C-shaped pocket (`a_ball_between_flats_...`, `a_ball_with_one_rim_...`, `a_ball_round_a_c_shaped_rim_...`, `an_ellipsoid_between_flats_...`). Some of them still failed on `claude/step-ball-ring-side` when they were last run there. To run it, copy it to `crates/scx-step/tests/ball_cases.rs`.

Seen on `claude/step-turned-shell-finding` alone at ddff4703 (2026-12-24, 23:00 UTC), nothing of #418 merged in. Two tests of `main` fail there and need a decision in #417:

- `sc_b18_step a_plane_that_does_not_confirm_a_sphere_faces_loop_leaves_it_the_patch`: "the flat clockwise" now has the finding `FaceAndShellTurned`, and the test asks for none.
- `tp_step only_a_ring_torus_with_no_bounds_is_read_whole`: the ring (R 3) with a `VERTEX_LOOP` off any pole is now read as the whole ring, and the test asks for a refusal.

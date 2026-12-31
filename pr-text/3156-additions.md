Text for #3156, for its four new commits on a5ab9b5616. They do not need the change for #3416.

- **A face the chain runs on into is no end face** (62401e50af). Two of the four equal corner arcs of a plate 1.1 thick, rounded 1.09 alone, were refused, and `main` builds them (`pt-8bad8f9ec073381c`). All four take 3.106517 again. Test: `overflow_first::each_corner_arc_of_a_plate_alone_takes_the_same`.
- **The change of support is read from its own section on** (0e4a1db0a7). At a long rim the last piece may be shorter than a step of the march, and the end was built on one piece over the wrong support. Block round 10, hole r 10.21, `a` 10.88, `h` 4.14: a round of 1.45 took 18.962085, by hand it is 18.961944. Test: `rim_foot_past_corner::a_large_rims_foot_changes_in_a_short_last_piece`.
- **A cut on the end face keeps its own corner** (d8e4d1f15c). A piece of the end face's edge about 0.00001 long was left beside the cut and the blend was refused between sizes that build. Block round 8, hole r 6.74, `a` 7.07, `h` -3.72: rounds of 1.424, 1.6355 and 1.64725. Test: `rim_foot_past_corner::a_rims_cut_on_the_side_keeps_its_own_corner`.
- **A split of one surface is no change of support** (07f1d53a5b). `mixed_end_overflow::tilt_40_wall_split_short_of_the_rail_end_refused` names the fit again.

d8e4d1f15c belongs with 0e4a1db0a7: without it, a round of 1.2719 on the shape with r 6.74 is newly refused.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

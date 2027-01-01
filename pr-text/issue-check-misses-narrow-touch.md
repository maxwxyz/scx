# scx-check: The full check does not see two loops of a flat that touch on a narrow crest

Found while working on #4103. It is not caused by that change: measured on main 40e3be1075 (release 0.10.0).

## Shape (mm)

1. Plate 90 x 90 x 8 with a pocket 40 x 40 from z = 3 up, its walls at x, y = -20 and 20.
2. In the pocket a boss from x = 5 to about x = 18, y = -10 to 10. Its side towards the wall at x = 20 is one spline: it leans away from the wall by 0.0005 per mm, and has a crest 0.01 high and 0.6 wide at y = 0. The crest's highest point is at x = 18, y = -0.00075.
3. In one call a round of 1 on the wall's foot and one of 1 on the foot of that side, each in an ask of its own.

The two contact lines touch at (19, -0.00075, 3). The shape is built in `a_touch_the_search_misses_is_owed_by_the_finished_body` in `crates/scx-blend/tests/touching_rails.rs` on the branch for #4103.

## Result

The blend does not find the touch and sets no vertex there. It says so: the body owes `RailMeetings`, with a warning for each rail. The pocket's floor then has two loops that touch at a point where neither has a vertex.

The full check answers clean for this body: no finding and nothing undecided.

## Expected

`LoopNotNested`, as for the same body with an arc in place of the crest, or an undecided answer that names the two loops.

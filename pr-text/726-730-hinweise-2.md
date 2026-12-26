# Replies to the second round of review notes on #726 and #730

Commits: `b61843f932` (726) and `f87e254723` (730). `726.md` and `730.md` are changed where these change what
they say.

## #726

**5063304477**, `solids/area.rs`, all segments listed before the limit:

> Right. A composite curve can list one long polyline many times, and that is one piece each time. The
> segments are now counted one by one, none of them held, each on `work` and with a look at `cx.stop`. Past
> 1,000,000 of them the area is refused as `too_many_items`. The limit of 2,000 loops stays as it was, for a
> single polyline too. Only the ends of the segments are held for it, at most as many as that first limit,
> and it looks at `cx.stop` as well.
> Tests: `an_area_of_very_many_lines` (1,001 times a polyline of 1,000 lines) and `lines_on_the_budget`
> (4,000 lines on a budget of 3,000).

**5063304481**, `solids/tree.rs`, faces that share one large boundary:

> Right. What counts now is each list that is read, by the entity that has it, and before it is read: the
> bounds of a face, the edges of a loop, the boundaries of a `CURVE_BOUNDED_SURFACE`, the segments of a
> composite curve. The first time a list is read is free, as it is then no longer than in the file. Every
> further time counts toward the limit of 1,000,000, whichever face it is read for, and in the first face
> too. So the trees of a file hold at most what the file has, and 1,000,000 entries more. Your example, a
> face that names a loop of 1,000 edges 999 times, takes 998,000 of that, and a second such face is refused
> as `too_many_instances`.
> Tests: `very_many_times_one_list` (that example) and `very_many_solids_of_one_list` (one face, faces of
> their own on one loop, and discs on one composite curve; each at the last number that is read and at one
> more; it takes the place of `very_many_solids_of_one_area`).

**The same elsewhere.** Two more places in #726 were like that, and are changed in the same commit:

- The faces of a shell were counted only once they were read. A `BREP_WITH_VOIDS` in a tree can list one
  shell many times. They are counted before the first of them is read (`very_many_times_one_list`). How the
  shells of a body are told is now shared with `composite/shape.rs`, which already counted them this way.
- The segments of a composite curve were gone through again for every solid on it, without a limit.

## #730

**5063339634**, `curves/directrix.rs`, a zone larger than `near`:

> Right, changed as you suggest. Test: `an_end_in_a_coarse_document`, a resolution of 1e-2 mm and ends 5e-3 mm
> inside a line.

**5063339638**, `solids/disc.rs`, the rim moves farther than the curve:

> Right. How far an end is moved is now asked of the whole disc: along an arc of radius R, a disc of radius r
> moves by up to (R + r) times the angle. Your example is refused as `step_directrix_kind`, as a rational
> spline is not cut. With r 2 the same end is moved, and `Note::DirectrixMoved` says 8.5e-4 mm, not the
> 7.1e-4 mm of the curve. Test: `the_rim_moves_farther_than_the_curve`.

**The same elsewhere.** The movement of the curve alone also stood in these places, all changed in the same
commit:

- A parameter past the end of an arc, and a circle or an arc made whole. Same test, for each of them. Where
  the rim would move too far, the first is refused as `step_directrix_outside` and the others as `path`.
- A rational spline that is taken for an arc. The two are within the zone of each other, but a short spline
  can end at an angle to the arc that moves the rim by more. That angle is now measured at the ends and the
  knots, and counts. Test: `a_spline_that_ends_another_way`, 1 mm long at R 100, disc r 90.
- Pieces of the curve left out as shorter than the zone. An arc is now measured at the rim, and pieces that
  follow one another are measured together. Test: `short_pieces_that_are_no_less`. A row of lines that are
  each shorter than the zone, but not all together, is refused as `path`. Before, they were left out without
  a word.

What `aligned` does at the joints counted the rim before.

One thing stays: a piece shorter than the zone is left out even where a caller sets a zone larger than
`near`. `scx-make` does not sweep along a piece that short, and the document does not tell its ends apart.

## Checks

- On each of the two commits: `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`
  pass.
- On `b61843f932`, passed: the four new tests named above, seven that stood there in `solids` and touch the
  same code, `the_faces_of_a_shared_shell_are_counted` in `composite`, and the three unit tests of `solids`.
- On `f87e254723`, passed: the 18 tests of `solids/discs.rs`.
- Without the fixes, the four new tests of #726 fail, and of #730 the four new ones and
  `what_is_moved_is_said`, whose values now are those of the rim.
- The rest of the test suite was not run here.

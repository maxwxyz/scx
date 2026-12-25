scx-step: Make a face turned with its shell a finding, drop points at no pole (#417)

Part of https://github.com/tangency-labs/scx/issues/417 (steps 3 and 4).
Stacked on `claude/step-ball-ring-side` (steps 1 and 2); step 5 waits for SolidCraft's writer.

## What was wrong

- A `VERTEX_LOOP` on a sphere at a point that is no pole was refused, `Pending { waits:
  VertexLoop }`. SolidCraft writes one where another body touches a ball at a point.
- A face taken on the wrong side of its loops is turned over, and its shell after it. The body
  that comes out is closed and passes the check. The caller saw two notes that each read as a
  repair.

Both are so on `main` at f61b022f7 too.

## What changed

- **Points at no pole** (`seam::points`, new) bound nothing. On a sphere, and on a ring torus
  beside other bounds, they are left out with their vertices before the faces beside each other
  are read, and noted, `Note::PointsLeftOut { face, points }`. A sphere with no other bound is the
  whole ball and gets its seam, also where several bounds name one vertex. A cone's point off the
  apex, and a ring with no bound but points, wait as before.
- **`Finding::FaceAndShellTurned { face }`** takes the place of `Note::TurnedFace` and
  `Note::TurnedShell` where a face on a sphere or a torus was turned over and then its shell. The
  new module `build::turned` adds it to the import's findings; `scx_check::check` never gives it,
  since the body does not show it. It stays through a heal. In a body sewn from faces built one by
  one (`closing_gaps`) the stitch turns the shell without a note, so there it is read from the way
  the faces point. Nor does it ask for the second build that a body with a spline gets under Defer
  and Sample where its check finds a fault: the side is settled by gaps that are always proved.

The pair is a finding only where a face that was not turned ends up against the sense the file
gives it, as the flat of a cut ball does when the cap is what comes out. Otherwise both notes stay
notes: on a rod bent through patches of a torus with one loop run the wrong way round every other
face keeps its sense, and where every face was turned they all have the sense the file gives them.

## Tests

Ten new tests in `tests/closed_surfaces.rs`: the whole ball, also with two bounds at one vertex, a
whole ring and a cut ball with points on them; a drilled ball whose flat has the wrong sense, read
and healed, the same with a spline floor in the hole, read under Defer and Sample on the budget of
one proved build, and a ball sewn on the wrong side, each a finding; and a domed rod with every face
turned, a bent rod and a whole ring, none a finding. The balls of the issue with the bounds of their
face run backwards, a test of the base, are no finding either.

Two tests in `tp_step.rs` changed:

- `a_vertex_loop_off_the_poles_waits` asserted the refusal that step 3 of the issue takes away. It
  is now `a_vertex_loop_off_the_poles_is_left_out_of_the_whole_ball` and asserts the whole ball,
  500π/3 mm³ and 100π mm², with the note.
- `a_ball_bounded_by_its_seam_and_a_point_it_touches_at` was ignored for the same refusal
  (PF4987) and runs now, otherwise unchanged.

## Limits

- `scx-cadir` builds with `scx_step::assemble` and its own check, so it keeps the two notes.

## Review findings

- 5053048904: right, fixed in `cf8b91f40`. The finding is left out of the condition for the second
  build, as it is from the heal. Test:
  `a_ball_turned_with_its_shell_is_not_built_again_for_its_spline_floor`, refused before with its
  budget exhausted in the second build. One build takes 50 to 68 % of that budget now.

## Checks

final: `cf8b91f4044f999aeabd0c1e734f0aa2f1490cb8`

All on that commit:

- Whole tests of `scx-step`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` among them:
  949 passed, 0 failed, 8 ignored.
- `cargo test -p scx-check -j 4 --no-fail-fast`: 686 passed, 0 failed, 2 ignored.
- `cargo xtask lint`: passed.

Base: `claude/step-ball-ring-side` at 8b6999991.

scx-step: a face turned with its shell is a finding

Part of https://github.com/tangency-labs/scx/issues/417 (step 4). Steps 1 and 2 landed with
https://github.com/tangency-labs/scx/pull/496. Step 5 waits for SolidCraft's writer.

## What was wrong

On a sphere or a torus a face's loop bounds a patch or, run the other way, all the rest. Where the
file contradicts itself about the side, the face is turned over, and faces of its shell with it. If
that was the wrong side, the body that comes out is closed and passes the check. The caller sees
`Note::TurnedFace` and in most files `Note::TurnedShell`, which each read as a repair. A drilled ball
of radius 5 whose flat has the wrong sense comes in as the cap with a peg, 60.74 mm³ in place of
462.86 mm³, without a finding.

## What changed

`Finding::FaceAndShellTurned { face }` takes the place of those notes where

- a face on a sphere or a torus was turned over for its own loops, and
- a face of its shell that was not turned for its own ends up with the material on the side the file
  says is outside.

The new module `build::turned` adds it to the import's findings. `scx_check::check` never gives it,
since the body does not show it.

- It stays through a heal.
- It does not ask for the second build that a body with a spline gets under Defer and Sample where
  its check finds a fault.
- In a body sewn from faces built one by one (`closing_gaps`) the stitch turns faces without a note.
  They count too.

Where no other face ends up against the file, the notes stay notes: a rod bent through a torus with
one loop run the wrong way round, a whole ring, and a rod with every face turned.

Volumes and topology do not change.

## After the merge with main

- **Points at no pole** (step 3) are gone from this branch. `main` keeps such a `VERTEX_LOOP` as a
  loop of its own (PF8777), which holds more of the file than leaving it out did.
- **Order of the faces.** The finding used to ask for `Note::TurnedShell`. The reader turns the faces
  to agree with the first one the file lists, and the whole shell only where that one then points
  inwards, so the finding depended on the order.
  `a_rim_turned_and_a_face_turned_over_come_to_one_end_in_any_order` from `main` showed it. The
  finding asks for the way the faces point alone now.
- **`turn_band_rims`** and the band rims it turns give `Note::RimTurned` and leave the face's sense as
  it is, so they are no part of this.

## Tests

Seven new tests in `tests/closed_surfaces.rs`. A finding:

- `a_ball_whose_flat_contradicts_itself_is_a_finding`, read and healed
- `a_ball_turned_with_only_some_of_its_shell_is_a_finding_in_any_order`
- `a_ball_turned_with_its_shell_is_not_built_again_for_its_spline_floor`, under Defer and Sample on
  the budget of one proved build
- `a_ball_sewn_on_the_wrong_side_is_a_finding`

No finding:

- `a_domed_rod_whose_loops_all_run_the_wrong_way_round_is_no_finding`
- `a_bent_rod_run_the_wrong_way_round_is_no_finding`
- `a_whole_ring_run_the_wrong_way_round_is_no_finding`

They name the new finding, so they do not compile on `main`.

I also read 5470 generated files, balls and rings as written and with single senses and bounds
flipped (not part of the PR). None of the 425 files as written whose volume is known has the finding.
Of the files with a flip, 236 with a known volume have it: 220 come in with the wrong volume. The
other 16 are half balls, and cylinders with a half ball on one end and one out of the other, whose
wrong side has the same volume.

## Limits

- A file with flipped senses that is also the consistent file of another body gives that body without
  a finding. 897 of the generated files with a flip come in with another volume than the file they
  were made from and no finding.
- `scx-cadir` builds with `scx_step::assemble` and its own check, so it keeps the notes.

## Review findings

- 5053048904: right, fixed. The finding is left out of the condition for the second build, as it is
  from the heal. Test: `a_ball_turned_with_its_shell_is_not_built_again_for_its_spline_floor`.

## Checks

final: `6b3b824506c3aafafb87bbd019c4c7bb1947a9ed`

All on that commit:

- `cargo test -p scx-step -j 4 --no-fail-fast`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet`
  among them: 1441 passed, 0 failed, 8 ignored.
- `cargo test -p scx-check -j 4 --no-fail-fast`: 697 passed, 0 failed, 2 ignored.
- `cargo test -p scx-iges -j 4 --no-fail-fast`, which reads through `scx-step`: 41 passed, 0 failed.
- `cargo xtask lint`: passed.
- `cargo clippy -p scx-step -p scx-check --all-targets -- -D warnings`: passed.

Base: `main` at 9ca028b8aa.

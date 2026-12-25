scx-step: a ball with holes across its seam is written with a pole and its rims

Part of #417. This is point 5, the write side. The read side, points 1 to 4, is in #496 and #497.

## The problem

The kernel closes every loop in `uv`, so a sphere's face that holds both poles has an edge from the one to the other, its seam. Where holes lie across it, the seam runs in pieces from rim to rim, and one loop goes along a piece, round one side of a hole, on along the next piece, and back round the other sides. The file had that loop as the face's only bound.

The seam is no edge of the solid, and a reader can lose its way on such a bound and take the piece cut away for the ball. SolidCraft measured this in another system for the same form (SolidCraft 38462) and writes a point at a pole and one bound for each hole instead.

## What changes

- **A ball with holes across its seam** has a `VERTEX_LOOP` at the pole along its axis and one `FACE_BOUND` for each rim. The seam's pieces are not in the file. The point is on the face, so it says on which side of the rims the ball is. A whole sphere is written this way already.
- **`Item::unseamed`** (`write/topology/ball.rs`) takes the place of `sphere_pole`. It takes the loop apart at the edges it runs out and back along. What is left between them are the two poles and the rims, whichever edge the loop starts with.
- **The point is where a reader looks for the pole.** The pole's vertex may be off it by its own recorded accuracy, which the file does not state; a reader has the file's uncertainty alone. A vertex off by more than that has the pole itself written, which is on the sphere and within the vertex's accuracy. This holds for a whole ball too: main wrote the vertex's point, and its reader left that ball unbuilt.
- **The new form is used only where**
  - the seam runs from one pole to the other, each piece an arc of a meridian used by this face alone, with nothing on it but the rims it crosses;
  - nothing else meets a pole, and no PMI refers to a piece of the seam or to a pole. Colours, names, layers and check values are on faces and bodies, never on edges, so PMI is all there is to look at;
  - no two rims share a vertex;
  - some meridian is clear of every hole. This is decided by the calculation the reader uses to place its own seam (`seam_has_room` in `assemble/seam.rs`), with the uncertainty the file states;
  - no rim runs more than a quarter turn round a pole between two of the points the reader follows it by.
- **Everything else is written to the byte as before**: a whole ball whose pole is where the uncertainty has it, a hole clear of the seam, an ordinary dome, a hole round a pole, tori and cylinders.

## Measured

Each body was made by the kernel, written, read with main's reader, and its volume and area compared with the formula. A bore of ⌀6 through the middle of a ball of radius 10.5 leaves 4/3 π (R² - r²)^(3/2) and 4 π h (R + r); a blind bore, a flat and a hollow ball have closed forms too, and bores beside the middle were integrated. The sphere's axis and seam lie in all 24 placements along the coordinate axes; the holes stay where they are.

| Body | Volume by formula, mm³ | Placements in the new form | Largest relative error, volume / area |
|---|---|---|---|
| One bore through, ⌀6 | 4267.574949 | 8 of 24 | 4.0e-15 / 1.2e-15 |
| The same at a slant | 4267.574949 | 16 | 4.3e-15 / 1.5e-15 |
| One blind bore at a slant, ⌀6, floor 5 from the centre | 4699.683274 | 8 | 2.1e-15 / 9.2e-16 |
| Two blind bores at a slant, ⌀6 and ⌀4, floors at 6 | 4672.613075 | 10 | 1.6e-15 / 2.1e-15 |
| Three blind bores, ⌀6, ⌀4 and ⌀5, floors at 6 | 4587.205860 | 10 | 1.2e-15 / 1.4e-15 |
| One bore through at a slant, ⌀4, 2 beside the centre | 4592.487379 | 4 | 2.0e-15 / 5.3e-10 |
| Three flats at a slant, 9 from the centre | 4636.990757 | 6 | 7.8e-16 / 3.3e-16 |
| Bore ⌀6 through and a flat 8 from the centre | 4077.770393 | 6 | 4.6e-15 / 1.1e-15 |
| Hollow ball, radii 12.5 and 10, bore ⌀6 through at a slant | 3848.426595 | 12 | 1.2e-14 / 3.7e-15 |

In the other placements a hole lies round a pole or clear of the seam, and the file is the same to the byte. The area of the bore beside the centre is as far off on the body before it is written; the mass integral was asked for 1e-9.

| Set | Bodies | New form | Wrong with main's reader |
|---|---|---|---|
| 18 kinds in 24 placements (the table above has 9 of the kinds) | 432 | 134 | 0 |
| A rim through a pole, or 1e-6 to 1 mm beside one | 954 | 368 | 0 |
| Bores 1e-6 to 1 mm apart, and flats all round with such gaps | 198 | 66 | 0 |
| One to five holes at random, one ball in five hollow | 200 | 134 | 0 |

- **Every start of the bounds.** Each new file was read again with its rims started at each of their edges. Each old file was read from each start of its loop and written again: always in the new form, always the right body.
- **The readers of #496 and #497** read the 702 new files as well, from every start of their rims, 3,679 readings each: every body right.
- **A pole's vertex off the pole.** 18 kinds of ball, each pole's vertex moved six ways by 1.2e-5 and 1e-4 mm with its accuracy recorded: 408 bodies, 204 files other than main's. Main's reader has 388 right, 328 of main's files, and none that was right before is wrong now. The other 20 have the moved pole on a sphere whose seam is still written, as on main. The readers of #496 and #497 have all 204 new files right, from every start. Keeping the seam instead was worse: a bored ball whose pole is off sideways came in as the piece cut away, and most whole balls were not built.
- `ball_two_holes_one_touching_the_seam.step`, which the issue names, is written in the new form too and reads back with 3739.897664 mm³. The hole that only touches the seam gets a bound of its own.

## Limits

- **The seam is still written** where a hole's rim runs through a pole or lies round one, where a rim passes just beside a pole between two of the reader's points, where the holes leave no meridian clear, where a vertex cuts a piece of the seam in two, where two rims share a vertex, and where PMI is on the seam or a pole.
- The rule about a rim beside a pole follows SolidCraft 38462 and is for readers that follow a rim by other points. Main's reader also read right the 50 files I wrote without the rule where the rule keeps the seam.
- **A file read and written again** has a seam once more. The reader puts its own seam where no hole is, and a seam clear of the holes is written as before.
- `ball_through_hole_seams_in_two_and_three_edges.step` still comes in with a wrong volume on main. That is the read side, #496.
- What other systems make of the new files was not measured here.

## Checks

At 565f5d18851a47c0e9804fc164be6459643484c5; the two commits after it are what clippy asked for, one call in the writer and one line of a test:

- `cargo nextest run` over `scx-p21`, `scx-step`, `scx-rig`, `scx-iges`, `scx-cadir` and `scx-cadir-model`: 1,536 passed, 0 failed, 10 skipped.

At ebb36e5f8ac14301b3aac92c602c595c1c3dbd40:

- the `write` tests of `scx-step`, which hold the changed ones: 139 passed;
- the tests of `scx-difftest` that reach `scx-step` (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`), read against the records in the repository: 29 passed;
- `step_round_trip` of `scx-lab`: 2 passed;
- `cargo xtask lint`: passed;
- the 1,784 bodies of the four sets above, and 216 whole balls, hollow balls, domes and quarter balls, written again: every file the same to the byte as the one measured.

Not run: `scx-pin-record` and `cargo xtask pin-ledger --check`, which need the pin. `pin_fn_ledger.tsv` names the new function, and `--list-scx` lists it under that name.

Tests:

- `only_whole_spheres_are_bounded_by_a_pole` is now `spheres_with_no_hole_clear_of_their_seam_are_bounded_by_a_pole`. The ball bored across its seam has a pole; its other five bodies are as they were.
- `tests/write/ball_rims.rs` is new: bores and flats in 24 placements, straight and at a slant, against the formulas; a hollow ball; every start of every bound; rims through and beside a pole; flats nearly touching; a sheet; a pole's vertex off by up to 1e-4 mm along the axis and beside it, on a bored ball and a whole one; PMI on each piece of the seam, on a pole and on a rim.

## Next to other open pull requests

Independent of #496 and #497: their readers take the new files, and main's does too, so this can land before or after them. It touches `assemble.rs` and `assemble/seam.rs`, as they do, and adds no conflict to those they already have with main.

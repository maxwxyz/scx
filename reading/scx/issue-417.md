# #417 STEP import gives the wrong side of some balls and refuses others [open] by maxwxyz

Some balls with holes or flats come in as a closed solid of the wrong size, and nothing in the import says so. The reader takes the wrong side of the sphere: the piece that was cut away instead of the piece that is left. Other files of the same kind are refused although they are valid.

solidcore had the same faults and fixed them after the current pin. SolidCraft would get them back by moving to scx.

## Seen in scx

Commit `3e3dc89396`, `scx_step::import` with default options. Healing, closed gaps and surfaces of refused bodies switched on change nothing. The files are in SolidCraft's [`tests/step-regressions`](https://github.com/tangency-labs/solidcraft/tree/main/tests/step-regressions).

| File | scx | Right |
|---|---|---|
| `ball_through_hole_and_flat_axes_turned.step` | closed, 24086.091 mm³, no finding | 41363.564 mm³ |
| `ball_two_flats_seam_runs_on_to_a_pole.step` | closed, 0.600407 mm³, no finding | 3.588384 mm³ |
| `ball_through_hole_beside_flat_axes_turned.step` | not built, `LoopOrientation` | 2.936399 mm³ |
| `ball_through_hole_seams_in_two_and_three_edges.step` | not built, `LoopOrientation` | 2854.578745 mm³ |

The first two results are exactly the rest of the ball: 0.600407 + 3.588384 = 4.188790 = 4π/3.

The same happens when a cut lies a hair off the edge the file gives it, which rounding in other programs does:

- A ball of radius 5 cut at z = 3, its sphere's axis along x or y, the cutting plane written 1e-5 to 3e-3 mm beside the circle: scx returns the small cap, 54.454 mm³, closed and without a finding, in all 12 variants tried. Right is 448π/3 = 469.1445 mm³. With the axis along z it is right.
- A ring (radii 20 and 5) with a flat at x = 23, the plane 5e-6 mm or more off its edge, or tilted by 1e-5: not built, `LoopOrientation`. Right is 9738.568 mm³.
- A ball of radius 6 with a `VERTEX_LOOP` at a point that is no pole: not built, `Pending ... VertexLoop`. The point bounds nothing, so right is the whole ball, 288π = 904.7787 mm³ and 144π = 452.3893 mm².

Both wrong solids carry the notes `TurnedFace` and `TurnedShell`. The reader turns the sphere face (`crates/scx-step/src/assemble.rs:2326`), and the shell then has a negative volume and is turned as a whole (`assemble.rs:2907`), which makes a closed, valid and wrong body.

## Proposed

All in `crates/scx-step`, in `src/assemble.rs` and `src/assemble/seam/`.

1. Settle which side of a closed carrier (sphere, torus) a face keeps from what the file says: the sense of the loops, the sense of the face and the faces beside it. A gap of the size the file's edges allow must not change the answer.
2. Tell the two kinds of seam apart. A seam between two rims belongs to the loop. A seam that runs from pole to pole, in one or several edges, belongs to the sphere.
3. Drop a vertex loop that lies on no pole and say so in a note.
4. When a face on a sphere or torus was turned and then its whole shell, make it a finding instead of two notes. That pair is how a wrong side looks, and a caller must be able to see it.
5. Write side: a ball with holes across its seam is written with the seam running through the holes (`sphere_pole`, `src/write/topology.rs:632`, held by `only_whole_spheres_are_bounded_by_a_pole` in `tests/write.rs:628`). [SolidCraft 38462](https://github.com/tangency-labs/solidcraft/pull/38462) writes a pole and one bound for each hole instead, because such a file came back wrong. It is still open. Follow it once it has landed.

## Checks

- The four files with the volumes above. By hand, with R the ball's radius, r the hole's and h the height of a cut cap: (4/3)π(R² − r²)^(3/2) − πh²(3R − h)/3. For the third file R = 1, r = 0.3, h = 0.519.
- The same volume wherever the sphere's loop starts in the file, and for 24 directions of the sphere's axes. SolidCraft's tests do both.
- The variants above: plane offsets 0, 1e-6, 1e-5, 1e-4 and 3e-3 mm, sphere axis along x, y and z.
- Files that are right today must stay right: `ball_two_holes_one_touching_the_seam.step` 3739.897664 mm³ and `torus_ring_flat_one_loop.step` 9738.568039 mm³.
- A round trip of each body through `scx_step::write` and `import`.

## Test files

Copy the four files, and the 13 further regression files scx does not have yet, to `crates/scx-step/tests/data` with a row in its `NOTICE`, as was done for the files already there. The 13 come in right today and guard the change: `ball_screw_flank`, `ball_two_holes_one_touching_the_seam`, `bar_stepped_end_sloped`, `block_hole_two_half_arc_rims`, `block_hole_two_half_arc_rims_reversed`, `block_vertex_off_its_edges`, `elliptic_ring_ends_a_rounding_apart`, `elliptic_ring_seam_opposite_spline_start`, `elliptic_ring_seam_opposite_spline_start_above`, `elliptic_ring_stretched_ends_a_rounding_apart`, `elliptic_segment`, `thin_plate_spline_round`, `tiny_rounds_stepped_bar`. They are licensed MIT OR Apache-2.0.

`crates/scx-step/tests/closed_surfaces.rs` is a good home for the tests.

## Order

First, because these are wrong bodies without a warning. Check before starting whether a newer pin has already brought the cases over. [418](https://github.com/tangency-labs/scx/issues/418) touches the same files.

## Related

Tracker: [436](https://github.com/tangency-labs/scx/issues/436). SolidCraft: [37949](https://github.com/tangency-labs/solidcraft/issues/37949), [38243](https://github.com/tangency-labs/solidcraft/issues/38243), [39138](https://github.com/tangency-labs/solidcraft/issues/39138), [39255](https://github.com/tangency-labs/solidcraft/issues/39255), [38462](https://github.com/tangency-labs/solidcraft/pull/38462)


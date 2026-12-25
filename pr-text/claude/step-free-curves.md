scx-step: free curves and face-based surface models are read

Closes #427 together with #458, #459, #489, #490 and #494. This is its step 3. Part of #436.

**Stacked** on #494 (`claude/step-construction-geometry`), which lands first. Its last commit, fb4d9521, changes one test only, and this branch has the same change.

A `GEOMETRIC_CURVE_SET` or a wireframe model beside a part's body was only named as not used, and a file with nothing else gave no result. A `FACE_BASED_SURFACE_MODEL` was not read at all. Now the curves and points come back with their part, name and colour, and the surface model is a sheet.

## What a caller gets

- **`Import::curves`**: one `CurveSet` for each set of the file, with its curves and points in millimetres. Each curve is a list of bounded pieces (`CurvePiece`: a kernel curve and its range), run in the file's direction. Curves and points have their entity id, name and colour (their own, else the set's). What cannot be made is in `left_out`, with its reason.
- **`ProductTree::curves`**: where each set is, with its part, the representation, the mapped items it is reached through and its placement. `curves_of(instance)` gives the sets of one use of the part, placed in the world.
- **`Imported::curves`**: the sets a `read` finds, without geometry.
- **`FACE_BASED_SURFACE_MODEL`**: a body of `Imported::bodies` and `Import::built`, as `SHELL_BASED_SURFACE_MODEL`, always a sheet.

## What is read

- `GEOMETRIC_CURVE_SET`, the curves and points of a `GEOMETRIC_SET`, `EDGE_BASED_WIREFRAME_MODEL` and `SHELL_BASED_WIREFRAME_MODEL`, and curves listed by themselves, in any shape representation of a part: its own, one a plain relationship says is the same, or one a mapped item places. Drawings in the plane (a context of two dimensions) lie at z = 0.
- Circles, ellipses, polylines and B-splines whole; `TRIMMED_CURVE`s of any of these and of lines, parabolas and hyperbolas; composite curves, replicas and surface curves of these; edges between their vertices; loops of points.

## Decisions

- **A trimmed curve is its trimmed piece**, by ISO 10303-42: an angle in the file's unit, a parameter along a line's written vector, round the start of a closed curve where the sense says so. An end off its curve by more than the file's uncertainty (at least 0.001 mm) leaves the curve out.
- **A face-based model is a sheet**, also where its edges close, as its faces bound nothing by the standard. All its face sets are one shell, since they may share edges.
- **Body numbers stay.** Bodies of a face-based model were not there before, so they are numbered after all others, in `Imported::bodies` and in `ProductTree::placed`.
- **Missing units** skip a set with that cause and do not refuse the file. For a face-based model they refuse it, as for any body.
- **Limits**: 100,000 placed sets, 1,000,000 curves, points and pieces followed in one import, composite curves 16 deep, and the bounds of the walk #494 has. What is past a limit is said by a warning.
- **`unused/kinds.rs`**: `FACE_BASED_SURFACE_MODEL` moved to the kinds that are read, and its group is gone. The sets of curves stay in the table, because one that belongs to no part's shape is still not read, and still named. The report passes over the ones that are placed.

## Limits

- A trim by parameters on a trimmed curve that starts at a point, and itself lies on a trimmed curve or a replica, is in `left_out`.
- An edge or a loop a representation lists by itself is still only reported.
- The surfaces of a `GEOMETRIC_SET` are not read. Such a set is still reported, though its curves come back.
- A set in a construction sketch stays an item of the construction geometry, with id and placement.
- `OFFSET_CURVE_3D`, a trimmed composite curve, `POINT_ON_CURVE` and the like are in `left_out`.
- The edges of bodies have the first finding's fault too, on main as here: an `EDGE_CURVE` on a `TRIMMED_CURVE` with `sense_agreement` `.F.` is built on the other arc. This PR does not change how bodies are built.
- A face-based model no representation lists is reported, not read.
- The writer writes no free curves. `docs/api` is not regenerated.

## NIST files

26 of the 33 files have sets of curves a part's shape leads to. All their curves and points are made, none is left out: 109 curves and 9 points in 118 sets in `nist_stc_09_asme1_ap242-e3.stp`, for example. In all, they have 1,592 curves and 432 points in 286 sets. Bodies and placements of all 33 are the same as before. The report changes only for "curves" and "geometric sets". Two files still name curves: `nist_ctc_05` (AP242) has two sets that only a style refers to, and `nist_stc_08` a curve that is no part of the shape of a part.

## Tests that changed

In `tests/unused.rs`, cases expected these kinds to be reported because nothing read them. Where a part has the curve, the set or the model, they now expect no group. The rules of the report are still tested with the same expected values, on a representation that belongs to no part, or with a surface in the place of the curve. NIST's `nist_ctc_01` no longer has the group "curves", as its one set is read.

## Two findings on #494, fixed here

Codex reported them on #494 at a02465ad. Both apply. They are fixed here, as #494 is being landed. Each has a test that fails without its fix.

- **5053896674** (a sketch tied to no part that another one maps was listed twice when it stands first in the file): Fixed in beaad5f9: loose construction geometry is walked from the representations no other one places, so what is mapped is listed only where that puts it, whatever the entity numbers. What is left after that maps one another in a ring, and the first of it starts. Test `a_loose_sketch_another_maps_is_listed_there_alone`.
- **5053896678** (a part with many shape representations of one group had the whole group gone through for each of them): Fixed in beaad5f9: all shape representations of a part are walked together with one set of visited representations, in the walk of bodies, of construction geometry and curves, of templates and of occurrences. Test `the_shapes_of_a_part_are_gone_through_together`, which counts the representations looked at: fewer than 10,000 for 1,000 of them, and 1,002,000 without the fix.

This lifts the limit #494 names for a sketch tied to no part that maps another one.

## Review findings at beaad5f9

Both apply and are fixed. Each has a test that fails without its fix.

- **5054255131** (an edge on a `TRIMMED_CURVE` that runs against its basis came back as the other arc): Fixed in dcbb004f: the sense of every trimmed curve down to the basis, also through surface curves and replicas, is combined with the edge's `same_sense`. Test `an_edge_on_a_turned_trimmed_curve_is_the_trimmed_arc`.
- **5054255134** (a composite curve too deep in one curve was missing where the set lists it by itself): Fixed in 11ae3baf: a depth fault belongs to the way and is not kept for the curve. What is followed again counts against the bound of 1,000,000 again. Test `a_curve_too_deep_in_one_is_made_by_itself`, which checks that bound too.

## Review findings at 500f0e30

Both apply and are fixed. Each has a test that fails without its fix.

- **5054577626** (a free `TRIMMED_CURVE` on a `CURVE_REPLICA` of a turned trimmed curve came back as 270 degrees, not 90): Fixed in ecee02a3: the senses under a trim are taken through replicas, with the same function an edge uses. Test `a_trimmed_curve_on_a_replica_of_a_turned_one_is_the_trimmed_arc`.
- **5054577631** (curves listed by themselves did not count against `MAX_CURVES`): Fixed in 320ca4ee: each counts before it is made. Test `curves_listed_by_themselves_are_bounded`.

## Review findings at 6e8511cc

Both apply and are fixed in a805c2f4, with the test `a_trim_by_parameters_counts_as_the_curve_it_is_on`, which fails without it.

- **5054974510** (a trim by `PARAMETER_VALUE` on a trimmed curve against its basis was left out): The parameter counts from the first trim of that curve on, the way it runs (ISO 10303-42), and is taken to the basis so. This also corrects a case that was not said: on a trimmed curve that runs with its basis but does not start at 0, another piece came back (0 to 45 degrees where 90 to 135 is meant).
- **5054974516** (the same on a `CURVE_REPLICA` was left out): A replica counts as its parent; the point there is moved with it.

## Review findings at 09e2b6ab

All three apply and are fixed in 7ed37b5e. Each has a test that fails without the fix.

- **5055284271** (a trim by parameters over a whole turn on a replica came back as almost nothing): Two numbers are taken as numbers to the curve under all trims and replicas, and the piece is moved up again, so the turns between them are kept. Test `a_trim_by_parameters_keeps_its_turns`.
- **5055284272** (a parameter past the seam of a closed spline or polyline under a trimmed curve left the curve out): The count goes on round the closed curve. A parameter outside the domain of the curve itself, or past the end of an open one, is still refused. Test `a_trim_by_parameters_passes_the_seam_of_a_closed_curve`.
- **5055284275** (a context of two dimensions written as a simple instance was taken for one of three): Its dimension is read as its last attribute, in both forms. Test `a_wireframe_of_the_plane_is_read_from_a_simple_context`.

## The comparison with the pin

`scx-difftest` stopped because the product structure has fields of scx's own that the pin's has not: `construction` and `unlocated`, and `construction` of a link. The comparison leaves these out at the end of their texts and nothing else.

## With main at 3d2378fa

a107805a is main merged in, 500f0e30 the fixes after it. Main's own changes to the readers are the ground, and what this PR adds is on them:

- Relationships of construction geometry join neither the sides of a placement nor parts for external files.
- `pmi::on_bodies` takes the bodies as an iterator, so that those with curves beside them need no list of their own.
- The warnings on units and uncertainties stand in the order of the representations.
- `unused.rs`: the test `a_used_face_does_not_hide_its_plane_among_construction_geometry` puts its list into the part's own shape, because a sketch beside the part is read now and is no group. Its expected values are the same.

## Checks

At 7ed37b5e, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 1391 passed, 0 failed, 10 ignored.
- The tests of `scx-iges` and `scx-cadir`, which use `scx-step`: 41 and 48 passed, 0 failed.
- The `t_p21` tests of `scx-difftest`, `p21_corpus` and `p21_units_of_no_stated_size` among them: 9 passed, 0 failed.
- Bodies, placements and warnings of the 33 NIST files: the same as before the merge with main.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

New tests are in `tests/curves.rs`: every kind of curve as the piece it is, units, wireframe models, the plane, names and colours, a curve listed by itself, reasons for what is left out, placements in an assembly, missing units, the limits, the box of 20 x 10 x 30 as a face-based model (6 faces, 2200 mm²), body numbers, and four NIST files. The solid with three free curves beside it, read without a warning, is in `tests/unused.rs`.

final: 7ed37b5e7fad7c666d705b1c361686a0b1a65141

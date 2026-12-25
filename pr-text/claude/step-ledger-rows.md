STEP: every ledger row has its case or its reason, and the faults that turned up are mended

Part of #418 (step 4).

**What was asked.** The ledger `docs/research/88-data/pin_fn_ledger.tsv` had 99 rows of solidcore's STEP reader and writer as "partial", "not ported" or "not looked at" (without the tessellated ones, which belong to #419). Each was to get a case that runs or a reason why scx does not need it.

**How.** The 815 STEP files that solidcore's own STEP tests write were read by both readers and compared body by body: `docs/research/88-data/step_pin_comparison.md` has the method, the numbers and every difference. 97 rows are filled in from that and from the tests named in them. The other two (`patch_beside`, `complete_sphere_outside`) are rewritten on the branch for #417 and left alone here.

**Faults found and mended here**

1. A wall between two rims that the file winds the same way round was refused as `Seamless`, except on a cone. One rim is now turned, on a cylinder, a sphere's zone, a revolution and a spline too, with the note `RimTurned` that cones already had. Only where the two rims are proved apart and nothing else winds round the face. A reversed surface, such as a mirrored `SURFACE_REPLICA`, is measured the way its own parameter runs. On a torus nothing is turned, because there are two regions between two rims.
2. An ellipsoid written as one closed spline face bounded by a `VERTEX_LOOP` at its pole or by nothing was refused. It gets its first column as seam. A point off the poles is still refused.
3. The same ellipsoid with a hole, its seam written as a bound of its own and the hole marked as the outer bound, was refused with "turns the wrong way in uv". The seam is now taken as the outer bound, as on spheres and revolutions.
4. An `OFFSET_SURFACE` or a `SURFACE_REPLICA` of a `RECTANGULAR_TRIMMED_SURFACE` whose senses differ kept the normal of the untrimmed surface, and the offset went to the wrong side (in solidcore's case a radius of 6 instead of 4, which refused the body). ISO 10303-42 4.4.39 turns the normal, and an offset runs along it.
5. The writer: a transparency was an element of `SURFACE_SIDE_STYLE`. By ISO 10303-46 it belongs under `SURFACE_STYLE_RENDERING_WITH_PROPERTIES`, and readers that follow the schema did not find it. `u_closed` and `v_closed` of a written B-spline surface now say `.T.` or `.F.` where that is known, instead of always `.U.`.

**Decisions to review**

- `bands::tests::invalid_multi_band_loop_layouts_are_refused` had the layout "two rims of one side, apart" among the refused ones. That is what fault 1 asks to read, and solidcore changed its own test the same way. The layout is now two of one side on one circle.
- Closed flags: the two ends are one point where they are no further apart than 1e-12 of how far the lines of the spline go from their start, and than the zone. The flag is written only where that is proved. `.T.` needs a bound from below, three points of the line itself. `.F.` needs one from above, the control points, because with positive weights no point of the spline lies outside their hull, and the ends must be further apart than the rounding of the net's coordinates too. Everything else is `.U.`. For a surface this is asked in each direction by its own lines. Curves are written by the same measure now; `main` took 1e-12 of the largest coordinate and wrote open curves as closed. solidcore takes the model's tolerance. A reader takes the flag as exact, so the tighter measure stays.
- Two vertices written at one point stay two vertices, as decided with SP2. solidcore joins them. This refuses 5 of the 815 files.
- Case 1 is merged into this branch, and its two rows are "ported". The rows of case 2 stay "partial" with a pointer to their tests, because that is a pull request of its own.
- A face of no size no longer hides a vertex written wrong. Where a loop beside it uses one of its edges of no length at another corner, the body is refused by that edge, as it is without the face. `main` leaves the face out and builds the body. It belongs to case 1 and is on its branch too (74a07021 there, 2f25bdff here).
- Rows for the side of a ball or ring face stay "partial" with a pointer to #417.

**Limits**

- An ellipsoid between flats with no seam in the file is still refused (`complete_revolved_outside`, next to #417).
- The comparison covers the files of solidcore's tests and says nothing about others.
- Contexts for each accuracy are not written. scx writes one context and lists the entities that are worse.

**Base.** `main` (3e3dc893) with `claude/step-zero-length-edges` (case 1, #473) merged in, so #473 goes first. Merges without conflict with the branches for #417 and for the other parts of #418.

## Checks

On 71e78429:

- `cargo xtask lint` (format, Clippy as in CI): passed. No pin checkout, so the derivation records were not compared.
- `cargo test -p scx-step`: all 44 test programs and the doc tests pass, the two long coil tests included. 866 tests passed, 0 failed, 11 ignored (none of them touched by this branch).
- `cargo test -p scx-iges -p scx-cadir`, which use the writer: 89 passed, 0 failed.
- `cargo xtask pin-ledger --check` with the pin at c72e97cac7: fails on main as well, on rows of other crates. Of `solidcore-step`, 20 rows are named on main and 11 here. None of the 11 was changed on this branch.

Compared with other states:

- The 815 STEP files of solidcore's tests read again on 71e78429: the two with a `LINE` edge of no length now build as solidcore builds them, and none of the other 813 changed.
- Counter check, the new tests on the sources of 3e3dc893, done on db81ff13: `a_wall_between_two_rims_is_the_band_however_they_wind`, `an_ellipsoid_bounded_by_a_point_at_its_pole_is_whole`, `an_ellipsoid_cut_flat_with_its_seam_as_a_bound_of_its_own_keeps_the_rest`, `an_offset_or_a_replica_of_a_trimmed_surface_has_its_turned_normal` and `write colours_and_layers_round_trip_through_the_reader` fail. The other three tests of `rims_and_slits` pass there too: they are cases for ledger rows where scx was right already.
- Not run: `scx-difftest` and `scx-epoch`.

## Review findings

- **5050854902** (the rims are ordered along the frame's z without the surface's sense): right, mended in af685795.
  - On a reversed cylinder, cone or sphere `v` runs against the frame's z, so the wrong rim was turned. A file gets there with a mirrored `SURFACE_REPLICA`. Such a wall was refused as `Seamless`, not built wrong. For cones `main` has the same fault.
  - Tests: `bands::tests the_rim_with_the_face_beyond_it_is_turned_on_a_reversed_surface_too` (cylinder, cone and ball, about +z and -z, both senses, rims wound both ways), and a mirrored cylinder and a mirrored ball's zone in `rims_and_slits a_wall_between_two_rims_is_the_band_however_they_wind`. Both fail with the old line.
- **5050854906** (`BuildError::Exhausted` becomes `false` and so `Pending`): right, mended in af685795. `rims_apart` and `turn_band_rim` return the error, and a stop is `Cancelled`. Test `bands::tests a_budget_that_ends_among_the_rims_is_an_error`. A nearest point search elsewhere in the seam pass that does not decide still counts as no answer, as on `main`; this branch does not change that.
- **5050854910** (the tolerance of the closed flags grows with the distance from the origin): right, mended in 4d694667, for curves too, where `main` has the same fault. The place of the spline no longer counts, see "Decisions to review". Test `write::geometry::tests a_spline_far_from_the_origin_is_closed_only_where_its_ends_meet`: a strip and its rim with a gap of 1e-6 mm are `.F.` at the origin and at 3e6 mm (before: `.T.` there), without a gap `.T.` at both, and `.U.` where the gap is one rounding of a coordinate of 3e6 mm.
- **5051316364** (a far control point of little weight makes the measure larger than the surface, and an open one is written `.T.`): right, mended in c01e17c3 and 7e3e6e71, for both directions and for curves.
  - Measured on 4a62df69: a wall 0.25 mm high on a curve of a few millimetres with poles at 1e12 mm of weight 1e-12 is written closed over its height, whichever direction is u. The curve itself, its ends 0.25 mm apart, is written closed too, on `main` as well.
  - The measure is now how far the lines go, see "Decisions to review". Two more false `.T.` go with it: a strip 1e6 mm long was closed across for being 1e-7 mm wide, and a curve 1e9 mm out and back was closed with its ends 1e-4 mm apart.
  - Tests in `write::geometry::tests`: `a_far_pole_of_little_weight_does_not_close_a_spline` and `a_long_spline_is_not_closed_by_its_length`, each for the curve and for the wall on it, the curve along u and along v. Both hold as well that the same splines with ends that meet are still `.T.`. Both tests fail on 4a62df69.
- **5051359130** (a sliver takes its edges of no length out of every loop, so one at another corner goes unseen): right, mended in 2f25bdff, and on the branch of case 1 (#473) in 74a07021, because the code is case 1's.
  - Measured with the block 20 x 30 x 10: two lines from a vertex to itself in the loop of its bottom at one corner, their vertex the opposite one, and a face bounded by these two lines alone. 26216597 builds the plain block. `main` does so as well for a bare `LINE` and for one under a `SURFACE_CURVE` or a `TRIMMED_CURVE`, and refuses only a line with direction (0, 0, 0). So the last of these was new with case 1, the others were not.
  - The rule by which such an edge is left out by itself, that every loop runs on without it, is one function now (`Reading::left_by_loops`), and the slivers ask it too. It is asked once, of the file as it is, so the order of the faces does not matter. A misplaced edge in the loop of the face itself does not count, because that loop goes.
  - Test `no_length_edges a_face_of_no_size_does_not_hide_an_edge_at_another_corner`: all four ways to write the line, the face listed first and last. At the right corner the block is built and the face noted. At the wrong one the body is refused by one of the two edges. The refusal in `a_loop_beside_a_poly_loop_is_looked_at_too` stays as it is.
- **5051464138** (reported on #473: a use with an orientation that cannot be read is passed over, and its edge of no length is left out everywhere): right, mended there in bbc574e3 and merged in here. The reply is in the text of #473.
- **5051694478** (reported on #473: an edge of no length is kept with every face whose loop holds it): right, mended there in e08bf006 and merged in here with 41fe81bb. The reply is in the text of #473.
- **5051479040** (three points of a line miss a short spike between them, and ends the rule calls one point are written `.F.`): right, mended in 71e78429.
  - `.F.` is now written only where the ends are further apart than the bound from above allows, see "Decisions to review". The example of the finding, a polyline with a spike of 1e9 mm between two close knots and its ends 5e-6 mm apart, is `.U.`, as a curve and as a wall on it in either direction. With the ends 2e-5 mm apart it is `.F.`, with ends that meet `.T.`, and without the spike `.F.` as before.
  - On a surface the farthest control point of a line of the net from the first one of that line is such a bound only where the weights are products of one along and one across. Otherwise the bound is larger by what the weights are off that. Weights that are not positive cannot occur, because the spline types refuse them.
  - Tests in `write::geometry::tests`: `a_spike_between_the_points_looked_at_leaves_a_spline_unknown` and `a_line_goes_as_far_as_its_two_bounds_say`, which holds 60 nets with even and uneven weights against both bounds. Without the addition for uneven weights it fails.
  - The bound does not cost many flags: of the 548 flags of the splines in the 815 STEP files of solidcore's tests, 246 of curves and 302 of surfaces, none is `.U.`, and none differs from before.

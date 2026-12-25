STEP import: a straight edge without length is left out of its loops

Part of #418 (case 1).

**What was wrong.** A block whose loop holds an `EDGE_CURVE` on a `LINE` that starts and ends at one vertex, or at two vertices written at one point, was refused as `Degenerate`. Nothing of the body came in.

**What changes.** Such an edge is left out of its loops and noted as `Note::EdgeCollapsed`, the note the reader already gives for an edge no longer than the document's zone. The body is read as the body without it. A line meets a point once, so the edge has no length whatever its direction says; its direction is not read, because writers often give `(0, 0, 0)` there. The `LINE` is also found as the 3D curve of a surface curve and as the basis of a trimmed curve, as deep as the reader follows such curves (`MAX_GEOM_DEPTH`, 12).

An edge on a closed curve with one vertex stays the full turn it is.

**Where.** `crates/scx-step/src/build/no_length.rs` (new), called last in `Reading::joins` in `build.rs`, after the passes that leave out faces narrower than the zone. A body `main` builds has no such edge left at that point, so nothing changes for it. The walk over a body's edge loops is split out of `body_edges` as `each_edge_loop` and used by both. `assemble.rs` is not touched.

**Decisions**

- Only an edge its loops run on without is left out: in each loop the use before it ends where the use after it starts, at the edge's own vertex. Otherwise a vertex is written wrong, and the edge is refused by its number as before (`analytic an_edge_of_no_length_is_refused`, unchanged). A use whose orientation cannot be read, such as `$`, holds the edge as well, and the body is refused.
- The same rule holds for a face of no size: it does not take such an edge with it where another loop has it at another corner. `main` leaves the face out and builds the body. With the vertex written wrong it is refused now (74a07021).
- The issue suggests the file's uncertainty as the limit for two vertices close to each other. The limit stays the document's zone (1e-5 mm by default), as decided on 12-05 with PF1121: files state uncertainties coarser than edges they mean to keep, and two existing tests show it. The issue's own case (5e-8 mm in a file stating 1e-7 mm) lies below the zone and reads; it did before this change too, and now has a test.
- One existing test expected the refusal this issue asks to change. `tp_step a_line_edge_between_two_vertices_at_one_point_is_refused_as_a_closed_edge` is now `..._is_left_out_of_its_loop` and expects the unit square: area 1, 4 edges, one note. solidcore reads the case with two vertices the same way and still refuses the one with a single vertex.
- `slivers.rs` no longer keeps a sliver because another loop would be left without an edge. A sliver's short edges are no edges whether it goes or not, so such a loop bounds nothing either way: its face is a sliver itself, or the build refuses the body by an edge of that loop, as before. The condition only made faces of no size hold each other back by the order the file lists them in, on `main` too (112ae178, 7fdce96a). `tp_step a_hole_of_no_size_is_refused_by_its_edge` holds that nothing is dropped without a word.

**Limits**

- An edge without length on another curve than a `LINE` is handled as before.
- A lens or a wall that runs out and back (`lenses`, `hairpins`) is looked for before the edge is left out. Where such an edge is one of its sides, the face stays a face. `main` refuses these files.

**Base.** `main` (3e3dc893), not stacked. It merges without conflict with the branches for #417 and for the other parts of #418.

## Checks

On e08bf006:

- `cargo xtask lint` (format, Clippy as in CI): passed. No pin checkout, so the derivation records were not compared.
- `cargo test -p scx-step`: all 43 test programs and the doc tests pass, the two long coil tests included. 851 tests passed, 0 failed, 11 ignored (none of them touched by this branch).
- Not run: `scx-difftest` and `scx-epoch`.

What the tests hold:

- The new tests: a block 20 x 30 x 10 with one or two such edges, in one loop or two, on one vertex or two: 6000 mm³, 6 faces, 12 edges, 8 vertices, one note for each edge left out and nothing else. The block with a square hole whose rims are `POLY_LOOP`s: 5000 mm³, 10 faces. The box with faces of no size and slivers in every order: 6 faces, no finding.
- **Round trip of an edge just above the resolution** (`write an_edge_just_above_the_resolution_is_there_after_reading`): a block with one edge of 1.001, 1.1 and 1.9 times the resolution of 1e-5 mm, written with the default and with the loosest uncertainty, once as it is and once with a vertex elsewhere recorded as accurate to 1e-3 mm only, so that the file states 1e-3 mm. After reading: 7 faces, 15 edges, 10 vertices, no note, the short edge as long as it was to 1e-13 mm, the volume to 1e-12. It passes on `main` as well: nothing was lost there, but no test held it.
- Counter check, the tests on the code of 3e3dc893: `a_line_from_a_vertex_to_itself_is_left_out`, `a_line_between_two_vertices_at_one_point_is_left_out`, `the_line_is_known_however_it_is_written`, `the_line_is_known_as_deep_as_the_reader_reads`, `a_loop_beside_a_poly_loop_is_looked_at_too`, `a_face_of_no_size_does_not_hide_an_edge_at_another_corner`, `an_edge_with_a_use_that_cannot_be_read_is_not_left_out`, `tp_step a_line_edge_between_two_vertices_at_one_point_is_left_out_of_its_loop` and `tp_step faces_of_no_size_are_left_out_in_any_order` fail. The full circle on one vertex, the edge below the zone and the loop of nothing but such edges hold what did not change and pass there too.

## Review findings

- **5050566600** and **5050605349** (a face with a `POLY_LOOP` among its bounds is passed over, so an edge in its `EDGE_LOOP` is left out without a look at its neighbours): right, mended in 0f808fec. Each `EDGE_LOOP` is now read by itself, whatever else bounds the face. Test `no_length_edges a_loop_beside_a_poly_loop_is_looked_at_too`: the edge at the right vertex is left out, the one at another vertex is refused by its number. On d04bd2c0 the second one builds.
- **5050605347** (a loop of nothing but such edges keeps a sliver in the same shell): right, a step back against `main`, mended in 0f808fec. The edges were left out before the slivers were looked for. Now that comes last. Test `tp_step a_sliver_beside_a_face_of_no_size_is_left_out_with_it`: on d04bd2c0 the sliver stays with the finding `EdgesWithinCoincidence`, now the box has its 6 faces and no finding. `main` builds the same box where the file lists the sliver first and the lines have a direction, and refuses it where the direction is (0, 0, 0). All of them read now.
- **5050868321** (a face of no size listed before another one whose edges are already collapsed is kept, and the build ends with `Degenerate`): right, mended in 7fdce96a. `main` has the fault too.
  - Measured on 112ae178 with a box whose corners 0 and 7 are cut off by nothing (lines from a point to itself) or by 1e-7 mm. No size first and 1e-7 mm second is refused, the other order builds. Two cuts of 1e-7 mm are refused in both orders, because each waits for the other, and so are cuts parted in two faces.
  - So a second pass would not have been enough. The condition that made them wait is gone, for the reason under "Decisions". Test `tp_step faces_of_no_size_are_left_out_in_any_order`: both sizes, both orders, whole and parted cuts, lines with and without a direction, 32 files, each the box of 6000 mm³ with 6 faces and no finding.
- **5050868317** (a `LINE` under nine to twelve curves is not found): right, mended in e7653b9f. The limit is now `scx_p21::part42::read::MAX_GEOM_DEPTH` itself. Test `no_length_edges the_line_is_known_as_deep_as_the_reader_reads`: left out under 2, 8, 9 and 12 curves. Under 13, and under two curves that wrap each other, the edge stays and the reader refuses its curve as nested too deep.
- **5051464138** (a use with an orientation that cannot be read is passed over, so the edge is judged by its other uses and left out everywhere): right, mended in bbc574e3.
  - Measured on 74a07021 with a block: two such lines in the loop of its bottom at the right corner, and one of them once more in the loop of its top with the orientation `$`. It was built with 6 faces, 12 edges and 8 vertices. `main` refuses it, but builds it too where a face of no size uses the same edges.
  - The walk over the loops now hands on such a use without an orientation, and it holds its edge. The build then refuses the body, also where the use stands at the right corner, because the file is malformed there. Edges that have a length below the zone are handled as on `main`.
  - Test `no_length_edges an_edge_with_a_use_that_cannot_be_read_is_not_left_out`: a second use at the wrong corner with and without an orientation, at the right corner with and without one, and the wrong ones with a face of no size on the same edges too. Only the well written one is built.
- **5051694478** (`left_by_loops` keeps an edge of no length with every face whose loop holds it, so a loop shared by F faces gives E x F entries before the body is refused): right, mended in e08bf006.
  - Two different faces are kept for an edge at most. They answer both questions asked of them: whether a face holds the edge, and whether one other than a given face does. Which files are read or refused does not change.
  - Test `build::no_length::tests::a_loop_many_faces_share_is_kept_with_two_of_them` counts the faces kept, not the time: 20 such edges in one loop shared by 1, 2, 3 and 50 faces, with and without an orientation, at the right corner and at another. On bbc574e3 it fails from three faces on.
  - One thing stays as on `main`: the search for slivers copies the whole loop for each face that uses it (`file_faces` in `build/slivers.rs`), so a file like that still takes memory by E x F there. This branch does not change that.
- **5051359130** (reported on #479: a sliver takes its edges of no length out of every loop, so one at another corner goes unseen): right, mended here in 74a07021, because the code is case 1's.
  - Measured with the block: two lines from a vertex to itself in the loop of its bottom at one corner, their vertex the opposite one, and a face bounded by these two lines alone. 26216597 builds the plain block. `main` does so as well for a bare `LINE` and for one under a `SURFACE_CURVE` or a `TRIMMED_CURVE`, and refuses only a line with direction (0, 0, 0).
  - The rule by which such an edge is left out by itself is one function now (`Reading::left_by_loops`), and the slivers ask it too, once and of the file as it is, so the order of the faces does not matter. Test `no_length_edges a_face_of_no_size_does_not_hide_an_edge_at_another_corner`.

final: e08bf006

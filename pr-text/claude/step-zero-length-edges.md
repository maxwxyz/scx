STEP import: a straight edge without length is left out of its loops

Part of #418 (case 1).

**What was wrong.** A block whose loop holds an `EDGE_CURVE` on a `LINE` that starts and ends at one vertex, or at two vertices written at one point, was refused as `Degenerate`. Nothing of the body came in.

**What changes.** Such an edge is left out of its loops and noted as `Note::EdgeCollapsed`, the note the reader already gives for an edge no longer than the document's zone. The body is read as the body without it. A line meets a point once, so the edge has no length whatever its direction says; its direction is not read, because writers often give `(0, 0, 0)` there. The `LINE` is also found as the 3D curve of a surface curve and as the basis of a trimmed curve.

An edge on a closed curve with one vertex stays the full turn it is.

**Where.** `crates/scx-step/src/build/no_length.rs` (new), called last in `Reading::joins` in `build.rs`, after the passes that leave out faces narrower than the zone. A body `main` builds has no such edge left at that point, so nothing changes for it. The walk over a body's edge loops is split out of `body_edges` as `each_edge_loop` and used by both. `assemble.rs` is not touched.

**Decisions**

- Only an edge its loops run on without is left out: in each loop the use before it ends where the use after it starts. Otherwise a vertex is written wrong, and the edge is refused by its number as before (`analytic an_edge_of_no_length_is_refused`, unchanged).
- The issue suggests the file's uncertainty as the limit for two vertices close to each other. The limit stays the document's zone (1e-5 mm by default), as decided on 12-05 with PF1121: files state uncertainties coarser than edges they mean to keep, and two existing tests show it. The issue's own case (5e-8 mm in a file stating 1e-7 mm) lies below the zone and reads; it did before this change too, and now has a test.
- One existing test expected the refusal this issue asks to change. `tp_step a_line_edge_between_two_vertices_at_one_point_is_refused_as_a_closed_edge` is now `..._is_left_out_of_its_loop` and expects the unit square: area 1, 4 edges, one note. solidcore reads the case with two vertices the same way and still refuses the one with a single vertex.
- One line in `slivers.rs` mends a fault `main` has too: a face already left out counted as one that another face must not empty. So a face of no size kept a sliver in the same shell when the file lists it first. This is a commit of its own (112ae178).

**Limits**

- An edge without length on another curve than a `LINE` is handled as before.
- A lens or a wall that runs out and back (`lenses`, `hairpins`) is looked for before the edge is left out. Where such an edge is one of its sides, the face stays a face. `main` refuses these files.

**Base.** `main` (3e3dc893), not stacked. It merges without conflict with the branches for #417 and for the other parts of #418.

## Checks

On 112ae178:

- `cargo test -p scx-step`: all 43 test programs pass, the two long coil tests included. 844 tests passed, 0 failed, 11 ignored (none of them touched by this branch).
- `cargo xtask lint` (format, Clippy as in CI): passed. No pin checkout, so the derivation records were not compared.
- The new tests: a block 20 x 30 x 10 with one or two such edges, in one loop or two, on one vertex or two: 6000 mm³, 6 faces, 12 edges, 8 vertices, one note for each edge left out and nothing else. The block with a square hole whose rims are `POLY_LOOP`s: 5000 mm³, 10 faces. The box with a sliver and a face of no size, listed in either order: 6 faces, no finding.
- Counter check, the tests on the code of 3e3dc893: `a_line_from_a_vertex_to_itself_is_left_out`, `a_line_between_two_vertices_at_one_point_is_left_out`, `the_line_is_known_however_it_is_written` and `tp_step a_line_edge_between_two_vertices_at_one_point_is_left_out_of_its_loop` fail. The full circle on one vertex, the edge below the zone and the loop of nothing but such edges hold what did not change and pass there too.

## Review findings

- **5050566600** and **5050605349** (a face with a `POLY_LOOP` among its bounds is passed over, so an edge in its `EDGE_LOOP` is left out without a look at its neighbours): right, mended in 0f808fec. Each `EDGE_LOOP` is now read by itself, whatever else bounds the face. Test `no_length_edges a_loop_beside_a_poly_loop_is_looked_at_too`: the edge at the right vertex is left out, the one at another vertex is refused by its number. On d04bd2c0 the second one builds.
- **5050605347** (a loop of nothing but such edges keeps a sliver in the same shell): right, a step back against `main`, mended in 0f808fec. The edges were left out before the slivers were looked for. Now that comes last. Test `tp_step a_sliver_beside_a_face_of_no_size_is_left_out_with_it`: on d04bd2c0 the sliver stays with the finding `EdgesWithinCoincidence`, now the box has its 6 faces and no finding. `main` builds the same box where the file lists the sliver first and the lines have a direction, and refuses it where the direction is (0, 0, 0). All of them read now.

final: 112ae178

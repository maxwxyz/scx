STEP import: a straight edge without length is left out of its loops

Part of #418 (case 1).

**What was wrong.** A block whose loop holds an `EDGE_CURVE` on a `LINE` that starts and ends at one vertex, or at two vertices written at one point, was refused as `Degenerate`. Nothing of the body came in.

**What changes.** Such an edge is left out of its loops and noted as `Note::EdgeCollapsed`, the note the reader already gives for an edge no longer than the document's zone. The body is read as the body without it. A line meets a point once, so the edge has no length whatever its direction says; its direction is not read, because writers often give `(0, 0, 0)` there. The `LINE` is also found as the 3D curve of a surface curve and as the basis of a trimmed curve.

An edge on a closed curve with one vertex stays the full turn it is.

**Where.** `crates/scx-step/src/build/no_length.rs` (new), called from `Reading::joins` in `build.rs`. `assemble.rs` is not touched.

**Decisions**

- Only an edge its loops run on without is left out: in each loop the use before it ends where the use after it starts. Otherwise a vertex is written wrong, and the edge is refused by its number as before (`analytic an_edge_of_no_length_is_refused`, unchanged).
- The issue suggests the file's uncertainty as the limit for two vertices close to each other. The limit stays the document's zone (1e-5 mm by default), as decided on 12-05 with PF1121: files state uncertainties coarser than edges they mean to keep, and two existing tests show it. The issue's own case (5e-8 mm in a file stating 1e-7 mm) lies below the zone and reads; it did before this change too, and now has a test.
- One existing test expected the refusal this issue asks to change. `tp_step a_line_edge_between_two_vertices_at_one_point_is_refused_as_a_closed_edge` is now `..._is_left_out_of_its_loop` and expects the unit square: area 1, 4 edges, one note. solidcore reads the case with two vertices the same way and still refuses the one with a single vertex.

**Limits.** An edge without length on another curve than a `LINE` is handled as before.

**Base.** `main` (3e3dc893). It was planned on top of the branch for #417, but the two do not touch the same functions.

## Checks

On d04bd2c0:

- `cargo test -p scx-step`: 41 of the 43 test programs pass, 838 tests passed, 0 failed, 7 ignored (as on main). The two long ones, `coil_groove_tip_chamfer` and `coil_groove_tip_feet`, are still running. Do not mark the PR ready before their result stands here.
- `cargo xtask lint` (format, Clippy as in CI): passed. No pin checkout, so the derivation records were not compared.
- The new tests: a block 20 x 30 x 10 with one or two such edges, in one loop or two, on one vertex or two: 6000 mm³, 6 faces, 12 edges, 8 vertices, one note for each edge left out and nothing else.
- Counter check, the tests of this branch on the code of 3e3dc893: `a_line_from_a_vertex_to_itself_is_left_out`, `a_line_between_two_vertices_at_one_point_is_left_out`, `the_line_is_known_however_it_is_written` and `tp_step a_line_edge_between_two_vertices_at_one_point_is_left_out_of_its_loop` fail. The other three new tests hold what did not change (the full circle on one vertex, the edge below the zone, the loop of nothing but such edges) and pass there too.

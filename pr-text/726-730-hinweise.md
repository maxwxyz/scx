# Replies to the review notes on #726 and #730

Commits: `635364c30a` (726) and `4e4b7acf5b` (730). The first has the fix for 5063077622 too, whose code came
with #726. The fixes touch what #726 and #730 say in their descriptions, so `726.md` and `730.md` are changed
with them.

## #726

**5063078567**, `solids/area.rs`, loops counted by pieces:

> Right. A polyline is one piece however often it comes back to a point. The loops are now counted between
> the knots of each piece, before they are joined and nested. A polyline round 2,001 triangles of one
> corner is refused as `too_many_items`. Before, the test ran for 37 s and ended in
> `step_area_parts`. Test: `a_polyline_of_very_many_loops`.

**5063078574**, `solids/tree.rs`, one area unfolded for every solid:

> Right. The curves and edges of an area that a further solid lists again now count toward the limit of
> 1,000,000 that the nodes and faces read again have. The faces of a shell that two solids share count the
> same way. It holds within one tree and over all trees of a file, and past it the solid is skipped as
> `too_many_instances`. Test: `very_many_solids_of_one_area`.

**5063078577**, `unused.rs`, only the first record of a complex instance:

> Right. All records of the instance are looked at now, so an operand such as
> `(GEOMETRIC_REPRESENTATION_ITEM()MANIFOLD_SOLID_BREP(...)...)` belongs to its tree and is not listed as an
> unused body beside it. The tree itself is still skipped: a solid by faces written as a complex instance is
> not read as an operand. Test: `a_skipped_tree_is_done_on_a_complex_instance`.

## #730

**5063077606**, `curves/directrix.rs`, a spline whose knots do not start at zero:

> Right, and it could give the wrong part without a word. The parameter of a `B_SPLINE_CURVE` that is the
> directrix itself is now that of its knots. A `TRIMMED_CURVE` or a segment of a composite curve made of it
> still counts from zero, as ISO 10303-42 says. Test: `a_spline_counts_by_its_knots`, with knots 0.5, 1, 1.5
> and spans that start inside. Before, the first half asked for gave the second: its centroid was at 15
> and not at 5.

**5063077610**, `curves/directrix.rs`, an end of a rational spline near in parameter only:

> Right. How far such an end is moved is now measured in space, by the hull of the part of the spline that
> it passes over, and not by a share of the whole parameter. Farther than the allowed distance it is not
> taken for the end of the curve: a rational spline is not cut, so the solid is refused as
> `step_directrix_kind`. Before, half of a quarter bend was passed over that way and the whole bend built.
> Nearer, it is moved and `Note::DirectrixMoved` has the distance. Tests: "half of a
> short parameter" in `curves_no_disc_is_swept_along`, "a spline" in `what_is_moved_is_said`.

**5063077602**, `curves/directrix.rs`, an end moved by up to 1e-3 mm:

> Partly. An end that the file gives on an open curve is now taken where it is, unless it is within the
> document's zone of the end of the curve (test `an_end_beside_that_of_the_curve`, 5e-4 mm from either end).
> The 1e-3 mm stays for three cases: an end past the curve, where there is nothing to cut; a curve that
> closes, which would otherwise be left with a slit; and a rational spline, which is not cut. It is the least
> distance that the import allows between the curves of a file everywhere (`curves::near`), because many
> files state an uncertainty finer than the digits they write. The move is reported as
> `Note::DirectrixMoved` wherever it is more than the zone.

**5063077615**, `solids/disc.rs`, two moves one after the other:

> Right. The moves are added up now, and each step may only use what the ones before it left of the allowed
> distance. So no point of the solid is moved by more than that in all. Tests: "apart and past" in
> `what_is_moved_is_said` (1e-4 mm twice, reported as 2e-4), and in `a_path_that_is_none` a path with 6e-4 mm
> twice, which is refused.

**5063077619**, `solids/disc.rs`, two quarter turns in an S:

> The reason given was wrong, and that is fixed: only arcs about one centre and axis add up to a half turn.
> The solid is still not built. `scx_make::sweep` refuses a disc round two bends in a row that it reaches the
> axis of (`tight_arc`, its row PF3280), and the report now says that, at the solid. Test:
> `a_disc_that_turns_about_its_rim`.

**5063077622**, `solids/tree.rs`, an operand with undecided checks:

> Right. The tree is still built, as a body of its own with undecided checks is, and the new
> `Note::OperandUndecided` names the operand and how many checks were left open. The code came with #726, so
> the fix is in the commit for that. Test: `an_operand_left_undecided_is_said`. It hands in a build with one
> check left open, as I have no file that leaves one.

## Checks

- On `635364c30a`: `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass, and
  in the library `an_operand_left_undecided_is_said` and `operations_have_a_limit_of_their_own`. The three
  new tests in `crates/scx-step/tests/solids` and eight that stood there and touch the same code passed just
  before the note on undecided checks was added to it.
- On `4e4b7acf5b`: the same lint and Clippy pass, and the 14 tests of `solids/discs.rs`.
- Without the fixes the three new tests of #726 fail, and six of the 14 of #730, each as described above.
  `an_operand_left_undecided_is_said` was not run without its fix, as its note is new.
- The rest of the test suite was not run here.

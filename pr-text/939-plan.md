# Plan for #939: the rest of the locally refined splines

On main, a face on an open patch of degree one, two or three, the same both ways, is read if the patch is a simple instance and
the face is on it directly. Order of the work, each part a commit with its tests:

1. **One basis for all degrees.** The coefficients on the common grid come from one exact recurrence (the polar form of a
   local function at the inner knots of the grid's function), for any degree up to the 32 of ordinary splines, and for another
   degree in u than in v. It replaces the three special cases. The domain may be inside the knots, as with an ordinary
   spline that is not clamped.
2. **Complex instances.** Every component is checked: only the ones that make up the entity, each with its number of
   attributes, in any order.
3. **Nested patches.** `scx-p21` gets a way to be given the surface or curve of an entity it has no form for. Trimmed, bounded and
   offset surfaces and replicas over a patch then read as over an ordinary spline.
4. **Curves.** `LOCALLY_REFINED_SPLINE_CURVE` and its rational kind, as the curve of an edge, below a trimmed or composite curve, and
   as a free curve. With its own note of the lost refinement and its own error, naming edge and curve.
5. **Closed patches and curves.** The schema has only a flag for closed, no rule for functions that run over the seam. They are
   read as they are written, on their domain. The flag is passed on as with an ordinary spline.
6. **The T-spline kinds.** The schema names three (standard, semi-standard, analysis-suitable) and gives all five kinds the same
   attributes: products, points, scale factors. So they are read by the same rule: the scaled functions have to add up to
   exactly one. What a kind promises beyond that is not checked.

Not in it: writing or editing the refinement, and volumes.

The measurement that a control point on a face of another model styles that face was taken at 893e3fc449. It is fixed on
main since 58481a79d4, and `a_bad_control_point_cannot_colour_or_hide_a_face_on_another_sheet` passes at 54e2907924. The same
test is to run for complex instances too.

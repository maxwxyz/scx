# Replies to the review notes on #715 and #683

All seven notes apply. The two on #683 have commits of their own, d2cd350590 and on top of it
d7819eda9b, which applies onto d2cd350590 and passes clippy for `scx-step` there. d2cd350590 touches
only `solids/area.rs` and `tests/solids/swept.rs`, which are the same before it as in 5cf1ac004f, the
state of #683 on its way to main; d7819eda9b touches `solids/area.rs` and one line of `solids.rs`. The
four earlier ones on #715 are in a1cfb19daf, the later one is in f457e35133. Here `cargo xtask lint`
and `cargo clippy --workspace --all-targets -- -D warnings` ran on f457e35133; the tests were not run
here, they are for the CI.

## #683

### 5062105240, `solids/area.rs`: how far an area reaches

Confirmed, in 5cf1ac004f as well, and fixed in d2cd350590. The distance was taken at the corner of
the box of each curve: a quarter circle of radius 1,500 mm about the axis's point counted as
2,121 mm. An axis near enough to the plane was refused, and the note `AxisIntoPlane` said more than
the axis was moved by. The distance is now that of the curve's own farthest point: exact for a line,
and for any other curve no less than it is and at most a thousandth more. Test:
`an_area_reaches_as_far_as_its_curves`: with a lean of 5e-7, a quarter disc of radius 1,500 mm is
built and the note says 0.0015 mm; one of radius 2,100 mm is refused as `solid_axis`.

### 5062443618, `solids/area.rs`: the work of that search

Confirmed and fixed in d7819eda9b. `Area::reach` and `farthest` ran beside the build's budget and did
not look at the stop flag. A curve can be halved up to ten times, so up to 2,047 parts for each curve
round the area. Each part is now one unit of the build's budget, a line whole, asked for before the part
is looked at, and the stop flag is read there too: the build ends with `BuildError::Exhausted` or
`BuildError::Cancelled`. Test: `how_far_a_curve_reaches_is_work` in `solids/area.rs`: a line takes one
unit, a circle is refused with one unit less than it takes, and with the flag set neither is measured.

## #715

### 5062182559, `products.rs`: what a later walk finds missing

Confirmed and fixed in a1cfb19daf. It takes a first walk that ends at a limit before it comes to the
part: the first walk also goes through mapped items and looks for items that are not in the file, so
without a limit it finds all that the later ones do. After a limit, `lacking` and `dangling` had no
entry for a part whose solids by construction were placed by the later walk. The later walks now add
what is not known yet. Test: `what_is_missing_after_a_limit`.

### 5062182566, `solids/area.rs`: the budget of the edges

Confirmed and fixed in a1cfb19daf. Every curve and edge had the whole limit of the settings for the
search of its ends, and none of it was charged to the build. They now draw on what is left of the
build's budget, which has what they used when they are done or refused. The free curves of a part are
not part of a build and keep a limit each. Test: `curves_on_one_budget`: of four equal arches, which
one a budget ends at depends on the budget.

### 5062182569, `solids/area.rs`: loops in no order

Confirmed and fixed in a1cfb19daf. `MAX_LOOPS` was held against the number of runs in the order of the
file, so a polygon with more than 2,000 sides in no order was refused. Now the pieces are counted
whose two ends are already joined by the pieces before them. That number does not depend on the order
or the direction of the pieces, and no way to divide them into loops gives more. It is found in one
pass over the ends and only for an area of more than 2,000 pieces. Test: `sides_in_no_order`: 2,004
sides in no order are built, and 2,001 triangles with one corner in common are refused.

What neither count sees: a single spline that passes through one of its own points very often is one
piece here and many loops in `scx-planar`.

### 5062182572, `unused.rs`: a solid by faces in a skipped tree

Confirmed and fixed in a1cfb19daf. The primitives of a skipped tree were known to be of that tree, a
`MANIFOLD_SOLID_BREP` in it was reported as a body no product lists. It is now of the tree with all
that it is made of, also as the parent of a `SOLID_REPLICA` in it. One that nothing refers to is still
reported. Test: `what_a_skipped_tree_is_done_on`.

### 5062443628, `tests/solids.rs`: the body that is written and read again

Confirmed and fixed in f457e35133. `comes_back` held the body read again to its faces, volume, area,
centroid, name and colour and to an empty list of findings of the full check, but neither to an empty
`undecided` there nor to no findings of its own import. It now asks for both, as `holds` does of the
first body.

## For whoever lands them

5062182559, 5062182566 and 5062182569 are about code that #683 brought: the walks for each kind of
body, `curves::pieces` and `MAX_LOOPS`. The fixes for them do not need anything of #715.

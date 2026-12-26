# Replies to the review notes on #683

All five notes apply. Each has a test in `crates/scx-step/tests/solids/` that failed on `aadaf9cd5e`
and passes with the commit named. The commits stand on top of that state and touch only `scx-step`.

## 5061813749, `read.rs`: body numbers

Confirmed and fixed in f9a96a8391. Listed before a `FACE_BASED_SURFACE_MODEL`, a `BLOCK` took
number 0 and the model, which was number 0 before this PR, became number 1; the places and the
bodies of alternative shapes moved in the same way. Each kind of body now has the turn in which it
came to be read, and bodies, places and places in alternatives are numbered turn by turn: first what
was always read, then face-based surface models, then solids by construction. `number_as` needed no
change, it keeps the order it is given. Tests: `a_face_based_surface_model_keeps_its_numbers`,
`a_face_based_surface_model_of_an_alternative_keeps_its_numbers`.

## 5061813741, `products.rs`: the limit on places

Confirmed and fixed in 12b2aaa54b. With 10,000 places of a primitive listed first, a face-based
surface model after them was left out. Face-based surface models and solids by construction are now
placed by a walk each, with its own limit on places and on items looked at. Neither takes a place
from the other. The cost is one more walk of the assembly for a file that has both kinds. Test:
`neither_kind_takes_the_places_of_the_other`, both ways round.

## 5061813754, `solids/area.rs`: the edges of a face

Confirmed and fixed in 1250532fa0. The loops of a face are counted against the limit on the pieces
of a boundary (1,000,000) before their edges are listed, so bounds that share one long loop are
refused at the loop that goes past it, without the memory. Test: `an_area_of_very_many_edges`.

## 5061813737, `curves.rs`: the points of a turned spline

Confirmed and fixed in e2d87d3f10. The segments of a composite curve counted the control points of a
turned spline, the boundary of an area counted only its pieces. Both now use one function, which
counts pieces and points before it copies. Before the fix the test, a spline of 20,000 points that
210 edges run against, used up the 15 GB of the machine it ran on; now it is `too_many_items`. Test:
`a_long_spline_turned_very_often`.

## 5061813763, `solids/area.rs`: the axis of a revolution

Confirmed and fixed in 2de44ea871. The limit on the angle stays, as the bound on what a rounded
direction can be. In addition, the distance of the axis from the plane is now measured as far out as
the area reaches, and has to stay within the distance at which two ends of the area's curves count
as one: the uncertainty the file states, or a default where that is less or absent. An area that
reaches farther is refused as `solid_axis`. Test: `an_axis_that_leans_too_far_for_its_area`: with a lean of 5e-7, an area 1,500 mm
long is built and one 2,500 mm long is not, unless the file states an uncertainty of 0.01 mm.

## The description of #683

Up to `aadaf9cd5e`, the sentence that the numbers of the other bodies stay the same was wrong for a
file that lists a solid by construction before a face-based surface model. It holds from f9a96a8391
on. Suggested wording:

> Bodies that were read before keep their numbers, face-based surface models included: solids by
> construction are numbered after all of them, and so are their places in the assembly.

// Written for solidcorex. Apache-2.0.
//! A plane face moved away from the corner it stands at, where the face behind that corner
//! should show beside it (row PF9536).
//!
//! A notch, a bevel or a round that ends part way along an edge has a small plane face for its
//! end. Where that end stands at the corner of another wall, three faces share one straight line:
//! the wall runs along it, first beside the end, then beside the face the notch was cut from (the
//! post). Moved along the notch, the end leaves the line. The wall has no business there, it
//! stops at the line as it does all the way up: what the end now meets is the post, uncovered
//! down to the notch's floor. The replacement and the swept space keep the faces round the end as
//! they are, so both would run the wall on past the post to meet the end, a lip outside the part
//! (or a slit into it, where the notch is a fill).
//!
//! Where the end's new plane passes the notch's edge on the post altogether (the two are parallel, say)
//! the end does not end on the post, and the wall runs on beside a step, as ever.

use scx_brep::{Brep, Edge, EdgeShape, Face, FaceId};
use scx_num::vector3d::Point3;
use scx_surface::Plane;

/// Whether `f`, moved onto `to`, leaves a corner past which it would end on another face than the
/// wall it stands beside (module docs). A wall that `moves` with it takes its own corner along.
pub(crate) fn uncovers_the_next(
    body: &Brep,
    f: Face<'_>,
    to: &Plane,
    moves: impl Fn(FaceId) -> bool,
    zone: f64,
) -> bool {
    let (origin, z) = (to.frame().origin(), to.frame().z().as_vec());
    let Some(here) = f.uses().next().map(|u| u.start().point()) else {
        return false;
    };
    let way = if z.dot(here - origin) > 0.0 {
        -1.0
    } else {
        1.0
    };
    // How far past the new plane a point stands, along the way.
    let past = |p: Point3| way * z.dot(p - origin);
    let on = |e: Edge<'_>, g: FaceId| e.fins().any(|x| x.face == g);
    let across = |e: Edge<'_>, g: FaceId| {
        let mut others = e.fins().map(|x| x.face).filter(|&x| x != g);
        others.next().filter(|_| others.next().is_none())
    };
    let straight = |e: Edge<'_>| match e.shape() {
        EdgeShape::Curve { curve, .. } => curve.as_line().is_some(),
        EdgeShape::Collapsed => false,
    };
    let ends = |e: Edge<'_>| past(e.start().point()).max(past(e.end().point()));
    // How far past the new plane the edge comes, a bulge between its ends included. `None` where
    // that is not told.
    let most = |e: Edge<'_>| match e.shape() {
        EdgeShape::Curve { curve, .. } if curve.as_line().is_some() => Some(ends(e)),
        EdgeShape::Curve { curve, interval } => {
            scx_curve::circle_gap::distance_range(curve, *interval, origin, z)
                .map(|(lo, hi)| (way * lo).max(way * hi))
        }
        EdgeShape::Collapsed => Some(ends(e)),
    };
    let reaches = |e: Edge<'_>| most(e).unwrap_or_else(|| ends(e)) > zone;
    f.uses().any(|u| {
        let e = u.edge();
        let Some(wall) = across(e, f.id()).filter(|&w| straight(e) && !moves(w)) else {
            return false;
        };
        let at = ends(e);
        // A round wall that bulges on past its corner, with both its ends behind it, still
        // bounds the end there.
        let behind = body.face(wall).is_some_and(|w| {
            w.uses()
                .all(|x| most(x.edge()).is_some_and(|m| m <= at + zone))
        });
        behind
            && [(e.start(), e.end()), (e.end(), e.start())]
                .into_iter()
                .any(|(v, foot)| {
                    let Some(along) = (v.point() - foot.point()).normalized() else {
                        return false;
                    };
                    v.edges().any(|g| {
                        if g.id() == e.id() || !on(g, wall) || !straight(g) {
                            return false;
                        }
                        let end = if g.start().id() == v.id() {
                            g.end()
                        } else {
                            g.start()
                        };
                        let on_from_v = end.point() - v.point();
                        let goes_on = on_from_v.dot(along.as_vec()) > zone
                            && on_from_v.cross(along.as_vec()).length() <= zone;
                        let Some(post) = across(g, wall).filter(|&p| goes_on && p != f.id()) else {
                            return false;
                        };
                        v.edges()
                            .any(|r| on(r, post) && !on(r, wall) && !on(r, f.id()) && reaches(r))
                    })
                })
    })
}

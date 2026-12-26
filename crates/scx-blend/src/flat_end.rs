// Written for solidcorex. Apache-2.0.
//! A blend's flat end behind a wall on a curved face, read back from the body (row `PF9454`).
//!
//! Where a blend's edge ends on a curved face that stops at the wall it runs into (a block's
//! upright edge over a log cut flush with it), the end is closed by that face carried on, or by
//! its tangent plane at the wall ([`crate::SurfaceExtension`]). The second leaves a flat face of
//! its own that belongs to the blend: on the body without the blend it has no place, and the gap
//! does not close round it. Whoever takes the blend off takes the flat with it, and whoever puts
//! it back reads the choice here: a flat, [`crate::SurfaceExtension::Tangent`].
//!
//! **What is taken for one.** A plane beside the blend's end, none of its supports, with one loop:
//!
//! - one edge meets a curved face smoothly, and goes straight on from the foot of one support, the
//!   wall, at a vertex the blend ends at. The wall has no edge on the plane;
//! - every other edge is the blend's, or lies on the plane of the other support (the face itself,
//!   or a second face in that plane: a log's end beside the block's), or is on a face that both
//!   supports end on (the block's top, where the plane climbs out through it).
//!
//! Those edges leave the plane no room but the corner the blend took, on the tangent plane the
//! blend's own end lies on. A flat drawn on the part reaches out past the corner or has other
//! faces about it; so has an end that a later operation cut. Neither is read, and the caller does
//! what it did before.

use std::collections::BTreeSet;

use scx_bodyq::{BodyqError, Tangency, tangent_all_along};
use scx_brep::op::Cx;
use scx_brep::{Brep, Edge, EdgeId, FaceId, VertexId};
use scx_local::blend::Recognised;
use scx_local::{LocalError, TANGENT_ANGLE};
use scx_num::budget::{Budget, Stop};
use scx_num::vector3d::{Point3, Vec3};
use scx_ssi::general::Implicit;
use scx_surface::Surface;

use crate::runout::leaving;

/// A blend's flat end, and the curved face it goes straight on from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlatEnd {
    /// The flat face.
    pub face: FaceId,
    /// The curved face whose tangent plane it is.
    pub from: FaceId,
}

/// The flat ends of the face `blend` of `body`, a blend of the edge of `supports`, by face (module
/// docs). A tangency is proved only for a plane that stands as a flat end does.
///
/// # Errors
///
/// [`BodyqError::Exhausted`] and [`BodyqError::Cancelled`] of that proof; one that is not
/// decided is no flat end.
pub fn flat_ends(
    body: &Brep,
    blend: FaceId,
    supports: [FaceId; 2],
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<FlatEnd>, BodyqError> {
    let ends: BTreeSet<FaceId> = about(body, blend)
        .filter(|f| !supports.contains(f))
        .collect();
    let mut out = Vec::new();
    for face in ends {
        let Some((from, junction)) = stands_as_one(body, blend, supports, face) else {
            continue;
        };
        match tangent_all_along(body, junction, TANGENT_ANGLE, budget, stop) {
            Ok(Tangency::Tangent { .. }) => out.push(FlatEnd { face, from }),
            Err(e @ (BodyqError::Cancelled | BodyqError::Exhausted { .. })) => return Err(e),
            Ok(_) | Err(_) => {}
        }
    }
    Ok(out)
}

/// `faces` with the flat ends of the rounds among them: what comes off `body` when those rounds do.
/// A face is read as a round only where a plane beside it stands as a flat end does, and then by
/// [`scx_local::blend::identify`].
///
/// # Errors
///
/// [`LocalError::Stopped`] alone. A round or an end that is not read adds nothing.
pub fn with_flat_ends(
    body: &Brep,
    faces: &[FaceId],
    cx: &mut Cx<'_>,
) -> Result<Vec<FaceId>, LocalError> {
    let mut out = faces.to_vec();
    for &f in faces {
        let beside: BTreeSet<FaceId> = about(body, f).collect();
        let stands = |sides: [FaceId; 2]| {
            let mut ends = beside.iter().filter(|e| !sides.contains(e));
            ends.any(|&e| stands_as_one(body, f, sides, e).is_some())
        };
        let mut pairs = (beside.iter().enumerate())
            .flat_map(|(i, &a)| beside.iter().skip(i + 1).map(move |&b| [a, b]));
        if !pairs.any(stands) {
            continue;
        }
        let chain = match scx_local::blend::identify(body, f, cx) {
            Ok(Recognised::Found(chain)) => chain,
            Err(LocalError::Stopped) => return Err(LocalError::Stopped),
            Ok(_) | Err(_) => continue,
        };
        let of = chain.faces().iter().zip(chain.supports());
        for sides in of.filter(|(g, _)| **g == f).map(|(_, s)| s) {
            let mut each = sides.iter().copied();
            let (Some(a), Some(b), None) = (each.next(), each.next(), each.next()) else {
                continue;
            };
            match flat_ends(body, f, [a, b], &mut cx.budget(), cx.stop) {
                Ok(ends) => {
                    let new = ends.iter().map(|e| e.face).filter(|e| !out.contains(e));
                    let new: Vec<FaceId> = new.collect();
                    out.extend(new);
                }
                Err(BodyqError::Cancelled) => return Err(LocalError::Stopped),
                Err(_) => {}
            }
        }
    }
    Ok(out)
}

/// The curved face `end` would go on from, and the edge between the two, where all but the
/// tangency is a flat end's.
fn stands_as_one(
    body: &Brep,
    blend: FaceId,
    supports: [FaceId; 2],
    end: FaceId,
) -> Option<(FaceId, EdgeId)> {
    let face = body.face(end)?;
    if !matches!(face.surface(), Surface::Plane(_)) || face.loops().len() != 1 {
        return None;
    }
    let sides: Vec<(EdgeId, FaceId)> = face
        .uses()
        .map(|u| {
            let e = u.edge();
            let mut over = e.fins().map(|f| f.face).filter(|&f| f != end);
            match (over.next(), over.next()) {
                (Some(f), None) => Some((e.id(), f)),
                _ => None,
            }
        })
        .collect::<Option<_>>()?;
    let [a, b] = supports;
    let mut found = [(a, b), (b, a)].into_iter().filter_map(|(wall, other)| {
        let mut from = None;
        for &(e, over) in &sides {
            if over == wall {
                return None;
            }
            if over == blend || over == other || in_plane_of(body, over, other, e) {
                continue;
            }
            if goes_on_from(body, blend, (wall, over), e) {
                if from.replace((over, e)).is_some() {
                    return None;
                }
                continue;
            }
            if !(about(body, over).any(|f| f == wall) && about(body, over).any(|f| f == other)) {
                return None;
            }
        }
        from
    });
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// Whether the edge `e`, between a plane and the curved face `curved`, goes straight on from
/// `wall`'s foot on `curved`, at a vertex `blend` ends at.
fn goes_on_from(body: &Brep, blend: FaceId, (wall, curved): (FaceId, FaceId), e: EdgeId) -> bool {
    let tol = body.resolution().approx().mm();
    if body
        .face(curved)
        .is_none_or(|f| plane_of(f.surface(), tol).is_some())
    {
        return false;
    }
    let at = |v: VertexId| -> Option<bool> {
        let vertex = body.vertex(v)?;
        let holds = |x: &Edge<'_>, f: FaceId| x.fins().any(|n| n.face == f);
        if !vertex.edges().any(|x| holds(&x, blend)) {
            return None;
        }
        let on = leaving(body, e, v)?;
        let foot = vertex
            .edges()
            .find(|x| holds(x, wall) && holds(x, curved))?;
        let back = leaving(body, foot.id(), v)?;
        Some(on.cross(back).length() <= TANGENT_ANGLE && on.dot(back) < 0.0)
    };
    body.edge(e)
        .is_some_and(|x| x.ends().into_iter().any(|v| at(v) == Some(true)))
}

/// The faces across `f`'s edges.
fn about(body: &Brep, f: FaceId) -> impl Iterator<Item = FaceId> + '_ {
    body.face(f)
        .into_iter()
        .flat_map(scx_brep::Face::uses)
        .flat_map(|u| u.edge().fins().map(|n| n.face).collect::<Vec<_>>())
        .filter(move |&n| n != f)
}

/// Whether the faces `f` and `g` are both planar and one plane holds them where the edge `e` of
/// `f` is.
fn in_plane_of(body: &Brep, f: FaceId, g: FaceId, e: EdgeId) -> bool {
    let tol = body.resolution().approx().mm();
    let plane = |f: FaceId| plane_of(body.face(f)?.surface(), tol);
    let (Some((_, m)), Some((o, n)), Some(edge)) = (plane(f), plane(g), body.edge(e)) else {
        return false;
    };
    m.cross(n).length() <= TANGENT_ANGLE
        && [edge.start(), edge.end()]
            .iter()
            .all(|v| (v.point() - o).dot(n).abs() <= tol)
}

/// A point and the unit normal of the plane `s` is, or, a net, lies within `tol` of all over.
fn plane_of(s: &Surface, tol: f64) -> Option<(Point3, Vec3)> {
    match s {
        Surface::Plane(p) => Some((p.frame().origin(), p.frame().z().as_vec())),
        Surface::Nurbs(net) => {
            let form = Implicit::planar(s, &net.domain())?;
            let (o, n, within) = form.plane()?;
            (within <= tol).then_some((o, n))
        }
        _ => None,
    }
}

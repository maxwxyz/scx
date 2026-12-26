// Written for solidcorex. Apache-2.0.
//! Rounds that other faces cut along their length: a relief in the end of a sheet's bend, a slot
//! beside it (row `PF9490`).
//!
//! Such a round is still the round of the two faces it is tangent to ([`read`]) and follows them.
//! The cut's walls stand where they are, and the round made again runs into them. That is the part
//! as modelled, moved first and cut after, only while the walls still cut it as they did. [`held`]
//! reads that off the result's faces and refuses by name ([`BlendWhy::Cut`]) where not:
//!
//! - the round must reach as far along its axis as it did: a cut that takes a whole contact line
//!   leaves no edge there to round, and the flat beside it would be left sharp;
//! - a wall that cut it cuts it still, or the round has moved clear of it and the wall opens on
//!   the round's faces, a mouth with convex rims. A wall that ends under one of them instead was
//!   covered by it: the move would fill the cut.
//!
//! The pin takes such a round off with the faces round it extended, and refuses every one of
//! these moves that a cut along the round takes part in.

use std::collections::BTreeSet;

use scx_bodyq::{Convexity, convex_mid};
use scx_brep::op::Cx;
use scx_brep::{Brep, Changes, EdgeId, EdgeShape, Face, FaceId};
use scx_curve::Curve;
use scx_local::TANGENT_ANGLE;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;

use super::{Carried, at_an_angle, rail_normal, rules, unsupported};
use crate::error::{BlendWhy, OffsetError};

/// The two faces the cylinder or torus `f` of `radius` rolls on where cuts run along it too, one
/// of them asked and meeting at an angle. A face across a ruling is one of three things:
///
/// - proved tangent: a face the round rolls on;
/// - proved further than `zone / radius` from tangent somewhere: a cut's wall (a relief in the end
///   of a sheet's bend, a slot along it). A ball touching a face at a smaller angle stands within
///   the resolution of the edge, so only past it is the face certainly none the round rolls on.
///   It says nothing of the round, as the pin's `identify_fillet` reads a blend by its section and
///   its two contact lines, whatever cuts it;
/// - neither: not told, and a round that would follow with it is refused by name
///   ([`BlendWhy::NotTangent`]), never moved as an ordinary face.
///
/// A wall that is tangent too makes a third face it rolls on: refused ([`BlendWhy::Supports`]).
///
/// `None` for a face that is no such round: one tangent to one face alone, as an arc of an outline
/// that ends in a corner.
///
/// **Cost.** Only a face just refused as a round for one of its rulings is read: up to two
/// tangency proofs per ruling.
pub(super) fn read(
    body: &Brep,
    f: FaceId,
    radius: Length,
    asked: &std::collections::BTreeMap<FaceId, Length>,
    cx: &mut Cx<'_>,
) -> Result<Option<[FaceId; 2]>, OffsetError> {
    let Some(face) = body.face(f) else {
        return Ok(None);
    };
    let surface = face.surface();
    let most = body.resolution().zone().mm() / radius.mm();
    let mut on: BTreeSet<FaceId> = BTreeSet::new();
    let mut unsure: Option<EdgeId> = None;
    for u in face.uses().filter(|u| rules(surface, u.edge().shape())) {
        let e = u.edge();
        let mut across = e.fins().map(|n| n.face).filter(|g| *g != f);
        let (Some(g), None) = (across.next(), across.next()) else {
            continue;
        };
        if body.face(g).is_none_or(|h| h.surface() == surface) {
            continue;
        }
        if crate::standing::tangent(body, e.id(), cx)? {
            on.insert(g);
            continue;
        }
        match scx_bodyq::tangent_all_along(body, e.id(), most, &mut cx.budget(), cx.stop) {
            Ok(scx_bodyq::Tangency::NotTangent { .. }) => {}
            Err(scx_bodyq::BodyqError::Cancelled) => return Err(OffsetError::Stopped),
            Err(scx_bodyq::BodyqError::Exhausted { .. }) => return Err(OffsetError::Exhausted),
            _ => {
                on.insert(g);
                unsure = Some(e.id());
            }
        }
    }
    if on.len() < 2 || !on.iter().any(|g| asked.contains_key(g)) {
        return Ok(None);
    }
    if let Some(edge) = unsure {
        return Err(unsupported(f, BlendWhy::NotTangent { edge }));
    }
    let mut it = on.into_iter();
    let (Some(a), Some(b), None) = (it.next(), it.next(), it.next()) else {
        return Err(unsupported(f, BlendWhy::Supports));
    };
    Ok(at_an_angle([rail_normal(body, f, a, cx)?, rail_normal(body, f, b, cx)?]).then_some([a, b]))
}

/// The faces along the rulings of the round `c` that it does not roll on: the walls of cuts that run
/// along it. None for a round of a chain, whose others are along it, and for a stored or a net one.
pub(super) fn walls(body: &Brep, c: &Carried) -> BTreeSet<FaceId> {
    let Some(face) = body
        .face(c.face)
        .filter(|f| !c.linked && matches!(f.surface(), Surface::Cylinder(_) | Surface::Torus(_)))
    else {
        return BTreeSet::new();
    };
    face.uses()
        .filter(|u| rules(face.surface(), u.edge().shape()))
        .flat_map(|u| u.edge().fins().map(|n| n.face).collect::<Vec<_>>())
        .filter(|g| *g != c.face && !c.supports.contains(g))
        .filter(|g| body.face(*g).is_some_and(|h| h.surface() != face.surface()))
        .collect()
}

/// The refusal `e` of the rounds `carried` made again, by the cut's name where each of them is cut:
/// the blend's own names a size that fits short of the cut, which no one asked for.
pub(super) fn renamed(body: &Brep, carried: &[Carried], e: OffsetError) -> OffsetError {
    use scx_num::error::ErrorKind;
    if !matches!(e.kind(), ErrorKind::Refused | ErrorKind::Unsupported) {
        return e;
    }
    let cut: Option<Vec<(FaceId, FaceId)>> = carried
        .iter()
        .map(|c| walls(body, c).pop_first().map(|by| (c.face, by)))
        .collect();
    match cut.as_deref() {
        Some([(face, by), ..]) => unsupported(*face, BlendWhy::Cut { by: *by }),
        _ => e,
    }
}

/// How far `face` reaches along `axis`: the most it can by its edges' boxes (`most`), or the least
/// by their ends. An edge that is a line, or an arc square to the axis, gives both exactly.
fn reach(face: Face<'_>, axis: Vec3, most: bool) -> [f64; 2] {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    let mut take = |p: Point3| {
        let h = p.to_vec().dot(axis);
        out = [out[0].min(h), out[1].max(h)];
    };
    for e in face.uses().map(scx_brep::Use::edge) {
        take(e.start().point());
        take(e.end().point());
        let exact = match e.shape() {
            EdgeShape::Curve {
                curve: Curve::Line(_),
                ..
            }
            | EdgeShape::Collapsed => true,
            EdgeShape::Curve {
                curve: Curve::Circle(c),
                ..
            } => c.frame().z().as_vec().cross(axis).length() <= TANGENT_ANGLE,
            EdgeShape::Curve { .. } => false,
        };
        if most && !exact {
            for p in e.bounding_box().into_iter().flat_map(|b| b.corners()) {
                take(p);
            }
        }
    }
    out
}

/// Whether the cuts of each round of `carried` cut it in the result as they did (module docs).
/// `new` holds the faces made again, each with the rounds it stands for.
///
/// # Errors
///
/// [`BlendWhy::Cut`], naming the round and the wall.
///
/// **Cost.** A round no face cuts costs a walk of its edges.
pub(super) fn held(
    body: &Brep,
    carried: &[Carried],
    new: &[(FaceId, Vec<FaceId>)],
    (out, changes): (&Brep, &Changes),
) -> Result<(), OffsetError> {
    let now = |f: FaceId| -> BTreeSet<FaceId> {
        changes
            .faces
            .kept(f)
            .into_iter()
            .filter(|g| out.face(*g).is_some() && new.iter().all(|(n, _)| n != g))
            .collect()
    };
    let around = |b: &Brep, f: FaceId| -> BTreeSet<FaceId> {
        b.face(f).map_or_else(BTreeSet::new, |face| {
            face.uses()
                .flat_map(|u| u.edge().fins().map(|n| n.face).collect::<Vec<_>>())
                .filter(|g| *g != f)
                .collect()
        })
    };
    for c in carried {
        let cut = walls(body, c);
        let (Some(&by), Some(old)) = (cut.first(), body.face(c.face)) else {
            continue;
        };
        let refuse = |by: FaceId| Err(unsupported(c.face, BlendWhy::Cut { by }));
        let made: Vec<FaceId> = new
            .iter()
            .filter(|(_, of)| of.contains(&c.face))
            .map(|n| n.0)
            .collect();
        // as far along its axis as it was
        let clear = if let Surface::Cylinder(s) = old.surface() {
            let axis = s.frame().z().as_vec();
            let tol = body.resolution().zone().mm();
            let was = reach(old, axis, true);
            let is = made
                .iter()
                .filter_map(|f| out.face(*f))
                .map(|f| reach(f, axis, false))
                .fold([f64::INFINITY, f64::NEG_INFINITY], |a, b| {
                    [a[0].min(b[0]), a[1].max(b[1])]
                });
            if is[0] > was[0] + tol || is[1] < was[1] - tol {
                return refuse(by);
            }
            true
        } else {
            false
        };
        let beside: BTreeSet<FaceId> = made.iter().flat_map(|f| around(out, *f)).collect();
        let on: BTreeSet<FaceId> = c.supports.iter().flat_map(|s| now(*s)).collect();
        for w in around(body, c.face) {
            if c.supports.contains(&w) || carried.iter().any(|o| o.face == w) {
                continue;
            }
            let is = now(w);
            // a wall flush with a face the round rolls on is one with it, and cuts nothing
            if is.is_empty() || !is.is_disjoint(&on) {
                return refuse(w);
            }
            if is.is_disjoint(&beside) && !(clear && opens(out, &is, &on)) {
                return refuse(w);
            }
        }
    }
    Ok(())
}

/// Whether the walls `of` meet the faces `on`, and only in edges proved convex.
fn opens(b: &Brep, of: &BTreeSet<FaceId>, on: &BTreeSet<FaceId>) -> bool {
    let rims: BTreeSet<EdgeId> = of
        .iter()
        .filter_map(|f| b.face(*f))
        .flat_map(|f| f.uses().map(scx_brep::Use::edge).collect::<Vec<_>>())
        .filter(|e| e.fins().any(|n| on.contains(&n.face)))
        .map(scx_brep::Edge::id)
        .collect();
    !rims.is_empty()
        && rims
            .iter()
            .all(|e| matches!(convex_mid(b, *e, TANGENT_ANGLE), Ok(Convexity::Convex)))
}

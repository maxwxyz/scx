// Written for solidcorex. Apache-2.0.
//! Rounds that other faces cut along their length: a relief in the end of a sheet's bend, a slot
//! beside it (row `PF9490`).
//!
//! Such a round is still the round of the two faces it is tangent to ([`read`]) and follows them.
//! The cut's walls stand where they are, and the round made again runs into them. That is the part
//! as modelled, moved first and cut after, only while the walls still cut it as they did. [`held`]
//! reads that off the result's faces and refuses by name ([`BlendWhy::Cut`]) where not:
//!
//! - a cylinder made again must cover the run along its axis that it covered, with no gap: a cut
//!   that takes a whole contact line leaves no edge there to round, and the flat beside it would
//!   be left sharp. **A torus is not measured so**: only the next check is made of it;
//! - a wall that cut it borders it still, or the cylinder has moved clear of it and the wall opens
//!   on the round's faces, a mouth whose rims are convex all along. A wall that ends under one of
//!   them instead was covered by it: the move would fill the cut. Of a wall the move split, every
//!   piece must do so by itself.
//!
//! The pin takes such a round off with the faces round it extended, and refuses every one of
//! these moves that a cut along the round takes part in.

use std::collections::{BTreeMap, BTreeSet};

use scx_bodyq::{ConvexAlong, convex_along};
use scx_brep::op::Cx;
use scx_brep::{Brep, Changes, EdgeId, EdgeShape, Entity, Face, FaceId, Located, Locus};
use scx_curve::Curve;
use scx_local::TANGENT_ANGLE;
use scx_num::interval::Ivl;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;

use super::{Carried, at_an_angle, rail_normal, rules, unsupported};
use crate::error::{BlendWhy, OffsetError};

/// The two faces the cylinder or torus `f` of `radius` rolls on where cuts run along it too, one
/// of them asked and meeting at an angle. A face across a ruling is one of three things:
///
/// - proved tangent: a face the round rolls on;
/// - else proved more than `zone / radius` from tangent somewhere: read as a cut's wall (a relief in
///   the end of a sheet's bend, a slot along it). A convention: the balls touching two faces that
///   meet at an angle `a` have their centres `2 radius sin(a / 2)` apart, at most the resolution
///   within that angle. A larger one only fails this test of the angle: it proves no distance
///   between the faces, and nothing of what was meant. The pin's `identify_fillet` too reads a
///   blend by its section and its two contact lines, whatever cuts it. The tangency above, to
///   [`TANGENT_ANGLE`], goes first, so it decides for a radius over 1000 mm at the default zone;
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
    asked: &BTreeMap<FaceId, Length>,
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

/// The refusal `e` of the rounds `carried` made again, named after the one it is of where that one is
/// cut: the blend's own names a size that fits short of the cut, which no one asked for. `owners`
/// has the rounds each asked edge is the edge of. The round is the one whose edge `e` names, or the
/// only one asked; where that is not one round, or no wall cuts it, `e` stands as it is.
pub(super) fn renamed(
    body: &Brep,
    carried: &[Carried],
    owners: &BTreeMap<EdgeId, Vec<FaceId>>,
    e: OffsetError,
) -> OffsetError {
    use scx_num::error::ErrorKind;
    if !matches!(e.kind(), ErrorKind::Refused | ErrorKind::Unsupported) {
        return e;
    }
    let mut of: BTreeSet<FaceId> = e
        .loci()
        .iter()
        .filter_map(|l| match l {
            Locus::Entity(Entity::Edge(e)) => owners.get(e),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    if of.is_empty() {
        of = owners.values().flatten().copied().collect();
    }
    let mut of = of.into_iter();
    let (Some(face), None) = (of.next(), of.next()) else {
        return e;
    };
    let cut = carried
        .iter()
        .find(|c| c.face == face)
        .map_or_else(BTreeSet::new, |c| walls(body, c));
    if cut.is_empty() {
        return e;
    }
    unsupported(face, BlendWhy::Cut { by: only(&cut) })
}

/// The wall of a round only one wall cuts; of several, which one is in the way is not told.
fn only(cut: &BTreeSet<FaceId>) -> Option<FaceId> {
    cut.first().copied().filter(|_| cut.len() == 1)
}

/// The height of `p` over `o` along `axis`, with its rounding. From a point nearby, so that it is
/// the same wherever the part stands.
fn height(p: Point3, o: Point3, axis: Vec3) -> Ivl {
    Ivl::difference(p.x, o.x) * Ivl::from(axis.x)
        + Ivl::difference(p.y, o.y) * Ivl::from(axis.y)
        + Ivl::difference(p.z, o.z) * Ivl::from(axis.z)
}

/// How far `face` reaches along `axis` from `o` at least: between the ends of its edges.
fn reaches(face: Face<'_>, o: Point3, axis: Vec3) -> [f64; 2] {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    for e in face.uses().map(scx_brep::Use::edge) {
        for p in [e.start().point(), e.end().point()] {
            let h = height(p, o, axis);
            out = [out[0].min(h.hi), out[1].max(h.lo)];
        }
    }
    out
}

/// How far `face` reaches along `axis` from `o` at most: the ends of its edges, with an arc's rise
/// over them ([`rise`]), and the box of any other curve.
fn within(face: Face<'_>, o: Point3, axis: Vec3) -> [f64; 2] {
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    let mut take = |p: Point3, over: f64| {
        let h = height(p, o, axis) + Ivl::new(-over, over);
        out = [out[0].min(h.lo), out[1].max(h.hi)];
    };
    for e in face.uses().map(scx_brep::Use::edge) {
        let over = match e.shape() {
            EdgeShape::Curve {
                curve: Curve::Line(_),
                ..
            }
            | EdgeShape::Collapsed => Some(0.0),
            EdgeShape::Curve {
                curve: Curve::Circle(c),
                ..
            } => rise(c.frame().z().as_vec(), axis, c.radius().mm()),
            EdgeShape::Curve { .. } => None,
        };
        for p in [e.start().point(), e.end().point()] {
            take(p, over.unwrap_or(0.0));
        }
        if over.is_none() {
            for p in e.bounding_box().into_iter().flat_map(|b| b.corners()) {
                take(p, 0.0);
            }
        }
    }
    out
}

/// The most two points of a circle of `radius` about `normal` can differ along `axis`: its diameter
/// by the sine between the two. `None` for a circle that is not square to the axis, whose box is
/// the better bound.
fn rise(normal: Vec3, axis: Vec3, radius: f64) -> Option<f64> {
    let tilt = normal.cross(axis).length();
    // (two unit vectors' cross is off by a few units in the last place of 1)
    (tilt <= TANGENT_ANGLE)
        .then(|| (Ivl::from(2.0 * radius) * (Ivl::from(tilt) + Ivl::from(1e-15))).hi)
}

/// Whether the runs `made` cover the run `was` with no gap over `tol`, its ends included. A face is
/// connected, so each covers all between its ends. Not told with the rounding is no.
fn covers(was: [f64; 2], mut made: Vec<[f64; 2]>, tol: f64) -> bool {
    let near = |a: f64, b: f64| Ivl::difference(a, b).hi <= tol;
    made.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut to = was[0];
    for [lo, hi] in made {
        if !near(lo, to) {
            break;
        }
        to = to.max(hi);
    }
    near(was[1], to)
}

/// Whether every one of `pieces`, what is left of one wall, is one of those `beside` the round made
/// again, or `opens` by itself. One piece never answers for another.
fn each_stands(
    pieces: &BTreeSet<FaceId>,
    beside: &BTreeSet<FaceId>,
    mut opens: impl FnMut(FaceId) -> Result<bool, OffsetError>,
) -> Result<bool, OffsetError> {
    for g in pieces {
        if !beside.contains(g) && !opens(*g)? {
            return Ok(false);
        }
    }
    Ok(!pieces.is_empty())
}

/// Whether the cuts of each round of `carried` cut it in the result as they did (module docs).
/// `new` holds the faces made again, each with the rounds it stands for.
///
/// # Errors
///
/// [`BlendWhy::Cut`], naming the round, and the wall where it is one wall's check that fails or
/// only one cuts the round. Stopped or exhausted by the proofs of the rims.
///
/// **Cost.** A round no face cuts costs a walk of its edges. A wall the round has moved clear of
/// costs a convexity proof for each of its rims.
pub(super) fn held(
    body: &Brep,
    carried: &[Carried],
    new: &[(FaceId, Vec<FaceId>)],
    (out, changes): (&Brep, &Changes),
    cx: &Cx<'_>,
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
        let Some(old) = body.face(c.face).filter(|_| !cut.is_empty()) else {
            continue;
        };
        let refuse = |by: Option<FaceId>| Err(unsupported(c.face, BlendWhy::Cut { by }));
        let made: Vec<FaceId> = new
            .iter()
            .filter(|(_, of)| of.contains(&c.face))
            .map(|n| n.0)
            .collect();
        // a cylinder: over all the run along its axis that it had
        let clear = if let Surface::Cylinder(s) = old.surface() {
            let axis = s.frame().z().as_vec();
            let Some(o) = old.uses().next().map(|u| u.edge().start().point()) else {
                return refuse(only(&cut));
            };
            let is = made
                .iter()
                .filter_map(|f| out.face(*f))
                .map(|f| reaches(f, o, axis))
                .collect();
            if !covers(within(old, o, axis), is, body.resolution().zone().mm()) {
                return refuse(only(&cut));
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
            if !is.is_disjoint(&on)
                || !each_stands(&is, &beside, |g| Ok(clear && opens(out, g, &on, cx)?))?
            {
                return refuse(Some(w));
            }
        }
    }
    Ok(())
}

/// Whether the wall `of` meets the faces `on`, and only in edges proved convex along all of them.
fn opens(b: &Brep, of: FaceId, on: &BTreeSet<FaceId>, cx: &Cx<'_>) -> Result<bool, OffsetError> {
    let rims: BTreeSet<EdgeId> = b
        .face(of)
        .into_iter()
        .flat_map(|f| f.uses().map(scx_brep::Use::edge).collect::<Vec<_>>())
        .filter(|e| e.fins().any(|n| on.contains(&n.face)))
        .map(scx_brep::Edge::id)
        .collect();
    for e in &rims {
        match convex_along(b, *e, TANGENT_ANGLE, &mut cx.budget(), cx.stop) {
            Ok(ConvexAlong::Convex) => {}
            Err(scx_bodyq::BodyqError::Cancelled) => return Err(OffsetError::Stopped),
            Err(scx_bodyq::BodyqError::Exhausted { .. }) => return Err(OffsetError::Exhausted),
            _ => return Ok(false),
        }
    }
    Ok(!rims.is_empty())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use scx_boolean::{BooleanOp, boolean};
    use scx_brep::Document;
    use scx_brep::op::PlainCx;
    use scx_num::frame::Frame;

    use super::*;

    const ZONE: f64 = 1e-5;

    fn block(at: [f64; 3], size: [f64; 3], cx: &mut Cx<'_>) -> Brep {
        let f = Frame::new(Point3::new(at[0], at[1], at[2]), Vec3::Z, Vec3::X).unwrap();
        scx_make::block(&f, size.map(Length::from_mm), cx)
            .unwrap()
            .body
    }

    /// The face of `b` whose edges' ends all satisfy `on`.
    fn face(b: &Brep, on: impl Fn(Point3) -> bool) -> FaceId {
        let mut it = b
            .faces()
            .filter(|f| f.uses().all(|u| on(u.edge().start().point())));
        let (Some(f), None) = (it.next(), it.next()) else {
            panic!("not one face");
        };
        f.id()
    }

    /// A round's low end taken in by 3 or 2 steps of 2^-18: over the resolution and under it, and
    /// decided the same at the origin and 2^34 out, where both ends are still exact.
    #[test]
    fn a_round_that_falls_short_is_told_the_same_far_from_the_origin() {
        let step = 1.0 / 262_144.0;
        let far = 17_179_869_184.0;
        for h in [0.0, far, -far] {
            let at = |x: f64| Point3::new(h + x, 0.0, 0.0);
            let run = |a: f64, b: f64| {
                let of = |x: f64| height(at(x), at(0.0), Vec3::X);
                [of(a).lo, of(b).hi]
            };
            let was = run(0.0, 16.0);
            for (steps, held) in [(0.0, true), (2.0, true), (3.0, false)] {
                let short = steps * step;
                assert_eq!(covers(was, vec![run(short, 16.0)], ZONE), held, "{h} low");
                let made = vec![run(0.0, 16.0 - short)];
                assert_eq!(covers(was, made, ZONE), held, "{h} high");
            }
        }
    }

    /// Half a turn of a circle of 10 000 leaning by 5e-9 rises 5e-5 over its two level ends: the
    /// bound holds it. One across the axis has none.
    #[test]
    fn a_leaning_arc_rises_over_its_level_ends() {
        let (tilt, radius) = (5e-9, 1e4);
        let (sin, cos) = (scx_num::fmath::sin(tilt), scx_num::fmath::cos(tilt));
        let normal = Vec3::new(sin, 0.0, cos);
        // the point of the circle farthest along z
        let top = Vec3::new(-cos, 0.0, sin) * radius;
        assert!(top.z > 4.9 * ZONE);
        let over = rise(normal, Vec3::Z, radius).unwrap();
        assert!(over >= top.z && over < 3.0 * top.z, "{over}");
        assert!(rise(Vec3::Z, Vec3::Z, radius).unwrap() < 1e-10);
        assert_eq!(rise(Vec3::X, Vec3::Z, radius), None);
    }

    /// Two patches with a gap between them reach both ends of a run and do not cover it.
    #[test]
    fn two_patches_with_a_gap_do_not_cover_a_run() {
        let was = [0.0, 10.0];
        assert!(!covers(was, vec![[0.0, 4.0], [6.0, 10.0]], ZONE));
        assert!(!covers(was, vec![[6.0, 10.0], [0.0, 4.0]], ZONE));
        assert!(covers(was, vec![[4.0, 10.0], [0.0, 4.0]], ZONE));
        assert!(covers(was, vec![[0.0, 9.0], [2.0, 3.0], [8.0, 10.0]], ZONE));
        assert!(!covers(was, Vec::new(), ZONE));
    }

    /// A slot's walls open on the top by convex rims, a boss's stand on it by concave ones, and an
    /// end wall of the plate does not meet the slot's floor. Of two pieces of a wall, one that is
    /// beside the round or opens does not answer for one that does neither.
    #[test]
    fn each_piece_of_a_split_wall_answers_for_itself() {
        let doc = Document::default();
        let mut plain = PlainCx::new();
        let cx = &mut plain.cx(&doc);
        let plate = block([0.0; 3], [40.0, 20.0, 5.0], cx);
        let slot = block([10.0, -1.0, 2.0], [5.0, 30.0, 9.0], cx);
        let boss = block([25.0, 5.0, 4.0], [5.0, 5.0, 9.0], cx);
        let b = boolean(&plate, &slot, BooleanOp::Subtract, cx)
            .unwrap()
            .body;
        let b = boolean(&b, &boss, BooleanOp::Union, cx).unwrap().body;
        let is = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // the two tops the slot leaves
        let on: BTreeSet<FaceId> = b
            .faces()
            .filter(|f| f.uses().all(|u| is(u.edge().start().point().z, 5.0)))
            .map(Face::id)
            .collect();
        assert_eq!(on.len(), 2);
        let wall = face(&b, |p| is(p.x, 10.0));
        let foot = face(&b, |p| is(p.x, 25.0));
        let floor = face(&b, |p| is(p.z, 2.0));
        assert!(opens(&b, wall, &on, cx).unwrap());
        assert!(!opens(&b, foot, &on, cx).unwrap());
        assert!(!opens(&b, floor, &on, cx).unwrap());
        let stands = |pieces: &[FaceId], beside: &[FaceId]| {
            each_stands(
                &pieces.iter().copied().collect(),
                &beside.iter().copied().collect(),
                |g| opens(&b, g, &on, cx),
            )
            .unwrap()
        };
        assert!(stands(&[wall], &[]));
        assert!(stands(&[wall, floor], &[floor]));
        assert!(!stands(&[wall, floor], &[wall]));
        assert!(!stands(&[wall, floor], &[]));
        assert!(!stands(&[wall, foot], &[]));
        assert!(!stands(&[], &[wall]));
    }
}

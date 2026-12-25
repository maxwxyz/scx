// Written for solidcorex. Apache-2.0.
//! How deep a pin is sunk in the wall of its own bore (issue 521).
//!
//! No plane parts a pin from the plate round its bore, so a push that parts their ranges along a direction moves the
//! pin all the way out of the plate, where a little one across the axes frees it in the bore. This finds such a push
//! and proves it.
//!
//! - *Above.* `b` moved by a vector `w` is searched against `a` again ([`contact`]). Where their interiors are proved
//!   disjoint and their boundaries at least `g > 0` apart, any push that differs from `w` by less than `g` leaves them
//!   so too: along the straight way between the two no point of `b`'s boundary moves by `g`, so the boundaries never
//!   meet. So a push of `|w| - g` along `w` frees `b`, and the depth is no more.
//! - *Below.* Let `p` be a point of the boundary of `a`'s material and a depth `c` inside `b`'s. A push shorter than
//!   `c` leaves `p` inside `b`, with a ball about it, and that ball holds points inside `a`: the interiors still
//!   overlap, so the depth is at least `c`; and the same with the bodies changed over. The points are the nearest ones
//!   the search at the last push found, `b`'s taken back by it: where the bodies come free is where they were deepest.
//!
//! The first push lays the pin's axis on the bore's at the middle of the stretch they share. The next are along the same
//! way, each to where the one before proved it free, a hair further out so that the search can prove a gap there. A pin
//! that leans too far to fit its bore is free at none of them, and nothing is proved.
//!
//! The two ends meet where the pin comes free of one place, along the push. One that comes free of two at once (off to
//! one side and leaning across it) is deeper than either place shows, and the lower end stays below by that.

use scx_bodyq::{ContactError, Interiors, contact, face_range_along};
use scx_brep::{Brep, Document, Edge, Entity, Face, FaceId, FaceSide};
use scx_num::budget::{Budget, Stop};
use scx_num::extent3d::Extent3d;
use scx_num::interval::Ivl;
use scx_num::math::Affine;
use scx_num::vector3d::Vec3;
use scx_surface::{Aim, Bracket, Cylinder, Short, Surface};

use super::{clearance, query, solid_at};
use crate::error::BooleanError;
use crate::geom::Operands;

/// The most bores a push is tried from, the nearest axes first.
const BORES: usize = 4;

/// The most pushes tried from one bore. A pin off along the way it leans, or not leaning, is free at the second; one
/// that leans across the way it is off comes nearer to it with each.
const PUSHES: usize = 6;

/// How far from along each other a pin's axis and a bore's may run: the cosine between them.
const ALONG: f64 = 0.9;

/// The share of the coordinates a moved body's may be off by, rounded.
const ROUND: f64 = 16.0 * f64::EPSILON;

/// `depth`'s bracket for operands whose interiors overlap, narrowed where one is a pin in a bore of the other's
/// (module docs), to about `width` where that is reached. Where the budget's rest does not do, what is proved stands:
/// the depth was bracketed without it.
pub(super) fn narrowed(
    ops: Operands<'_>,
    doc: Document,
    ix: Extent3d,
    depth: Bracket,
    [coin, width]: [f64; 2],
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Bracket, BooleanError> {
    let mut depth = depth;
    let mut rest = Budget::new(budget.remaining());
    let found = (|| {
        for way in ways(ops, ix, depth.upper(), coin, &mut rest)? {
            if depth.width() <= width {
                break;
            }
            push_along(ops, doc, way, &mut depth, [coin, width], &mut rest, stop)?;
        }
        Ok(())
    })();
    budget.record(rest.used().min(rest.limit()));
    match found {
        Ok(()) | Err(BooleanError::Exhausted { .. }) => Ok(depth),
        Err(e) => Err(e),
    }
}

/// The pushes of `b`, shorter than `under`, that each lay the axis of a pin on that of the bore of the other body it
/// is in, at the middle of the stretch they share: the shortest first, no two within `coin` of each other.
fn ways(
    ops: Operands<'_>,
    ix: Extent3d,
    under: f64,
    coin: f64,
    budget: &mut Budget,
) -> Result<Vec<Vec3>, BooleanError> {
    let round = |body: &'_ Brep| -> Vec<(FaceId, Cylinder, bool)> {
        let of = |f: Face<'_>| match f.surface() {
            Surface::Cylinder(c) => bore(f, c).map(|bore| (f.id(), *c, bore)),
            _ => None,
        };
        body.faces_meeting(ix).filter_map(of).collect()
    };
    let (of_a, of_b) = (round(ops.a), round(ops.b));
    let mut out: Vec<(f64, Vec3)> = Vec::new();
    for (fa, ca, bore_a) in &of_a {
        for (fb, cb, bore_b) in &of_b {
            budget.charge(1)?;
            let (wide, thin) = if *bore_a { (ca, cb) } else { (cb, ca) };
            if bore_a == bore_b || wide.radius() <= thin.radius() {
                continue;
            }
            let (oa, da) = (ca.frame().origin(), ca.frame().z().as_vec());
            let (ob, db) = (cb.frame().origin(), cb.frame().z().as_vec());
            let cos = da.dot(db);
            let (Some(fa), Some(fb)) = (ops.a.face(*fa), ops.b.face(*fb)) else {
                continue;
            };
            if cos.abs() < ALONG {
                continue;
            }
            budget.charge(2)?;
            let ra = face_range_along(fa, da).map_err(query)?;
            let rb = face_range_along(fb, da).map_err(query)?;
            let shared = Ivl::new(ra.lo.max(rb.lo), ra.hi.min(rb.hi));
            if shared.lo >= shared.hi {
                continue;
            }
            // the two axes' points at the middle height
            let pa = oa + da * (shared.mid() - oa.to_vec().dot(da));
            let pb = ob + db * ((pa - ob).dot(da) / cos);
            let way = pa - pb;
            let long = way.length();
            if long > coin && long < under && long < wide.radius().mm() {
                out.push((long, way));
            }
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut kept: Vec<Vec3> = Vec::new();
    for (_, way) in out {
        if kept.len() < BORES && kept.iter().all(|k| (*k - way).length() > coin) {
            kept.push(way);
        }
    }
    Ok(kept)
}

/// Whether the cylinder face `f` is a bore, its material outside: `None` where it does not part material from none.
fn bore(f: Face<'_>, c: &Cylinder) -> Option<bool> {
    let solid = |side| f.shell(side).region().is_solid();
    let (front, back) = (solid(FaceSide::Front), solid(FaceSide::Back));
    // the normal, on the front, runs away from the axis for a forward sense
    (front != back).then(|| front == (c.sense().sign() > 0.0))
}

/// Pushes `b` along `way`, first by all of it, and narrows `depth` by what each push proves (module docs).
fn push_along(
    ops: Operands<'_>,
    doc: Document,
    way: Vec3,
    depth: &mut Bracket,
    [coin, width]: [f64; 2],
    budget: &mut Budget,
    stop: &Stop,
) -> Result<(), BooleanError> {
    let Some((mut by, u)) = way.length_and_unit() else {
        return Ok(());
    };
    let u = u.as_vec();
    let size = |b: &Brep| {
        b.bounding_box().map_or(0.0, |x| {
            x.min().to_vec().length().max(x.max().to_vec().length())
        })
    };
    let off = ROUND * (size(ops.a) + size(ops.b) + by);
    for _ in 0..PUSHES {
        let push = u * by;
        let Some(moved) = moved(ops.b, push, doc, budget)? else {
            return Ok(());
        };
        let near = match contact(ops.a, &moved, Aim::Width(0.5 * coin), budget, stop) {
            Ok(c) => c,
            Err(ContactError::Short { why, .. }) => {
                return match why {
                    Short::Exhausted(e) => Err(BooleanError::of_budget(e)),
                    Short::Stopped => Err(BooleanError::Cancelled),
                    _ => Ok(()),
                };
            }
            Err(ContactError::Query(e)) => return Err(query(e)),
        };
        let clear = near.closest.gap.lower() - off;
        if near.interiors != Interiors::Disjoint || clear.is_nan() || clear <= 0.0 {
            return Ok(());
        }
        let freed = (Ivl::from(by) - Ivl::from(clear)).hi.max(0.0);
        let upper = freed.min(depth.upper());
        let mut lower = depth.lower();
        if let Some(w) = near.closest.witness {
            for (body, foot, other, p) in [
                (ops.a, w.a.entity, ops.b, w.a.point),
                (ops.b, w.b.entity, ops.a, w.b.point - push),
            ] {
                if bounds_material(body, foot) && solid_at(other, p, budget, stop)? {
                    // rounded down as `inscribed`'s clearances are
                    lower = lower.max(clearance(other, p, budget, stop)? - 2.0 * coin);
                }
            }
        }
        if let Some(met) = Bracket::new(lower.min(upper), upper) {
            *depth = met;
        }
        // a hair out of where this one is proved free: nearer than that no gap is proved
        let next = freed + 0.5 * coin;
        if depth.width() <= width || next >= by {
            return Ok(());
        }
        by = next;
    }
    Ok(())
}

/// `body` moved by `by`, a unit a face; `None` where a record of it cannot be moved.
fn moved(
    body: &Brep,
    by: Vec3,
    doc: Document,
    budget: &mut Budget,
) -> Result<Option<Brep>, BooleanError> {
    budget.charge(u64::try_from(body.faces().len()).unwrap_or(u64::MAX))?;
    let mut draft = body.edit();
    if draft.transform(&Affine::translation(by), &doc).is_err() {
        return Ok(None);
    }
    Ok(draft.finish(&doc).ok().map(|(b, _)| b))
}

/// Whether a boundary point on `at` is one of `body`'s material: a face beside a solid region, an edge of such a face or
/// a corner of one.
fn bounds_material(body: &Brep, at: Entity) -> bool {
    let face = |id: FaceId| {
        body.face(id).is_some_and(|f| {
            FaceSide::BOTH
                .into_iter()
                .any(|s| f.shell(s).region().is_solid())
        })
    };
    let edge = |e: Edge<'_>| e.fins().any(|f| face(f.face));
    match at {
        Entity::Face(f) => face(f),
        Entity::Edge(e) => body.edge(e).is_some_and(edge),
        Entity::Vertex(v) => body.vertex(v).is_some_and(|v| v.edges().any(edge)),
        _ => false,
    }
}

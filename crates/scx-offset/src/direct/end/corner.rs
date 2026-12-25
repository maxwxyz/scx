// Written for solidcorex. Apache-2.0.
//! Flats of a round bar that meet in an edge, where an edit takes that edge
//! out of the wall. The local edit keeps the faces it is given: it runs the
//! two flats on to their common line outside the bar, and nothing in the
//! body says that the wall should be there again. One of the two is taken
//! off instead, which gives the wall and the other flat their own ground
//! back, the rest of the edit is made, and the flat is cut again.
//!
//! A round is a bar where its wall goes more than half way about its axis.
//! The round of an edge and the bulged end of a plate never do: the corners
//! of those stand where their planes meet, whatever the radius.

use super::flat::support::Wall;
use super::{BTreeSet, Brep, Cx, Done, FaceId, Moved, OffsetError, Surface};
use super::{edge_top, flat, scan, section, without};
use crate::direct::{Request, construct, stage, topology};
use crate::thin::outward_plane;
use scx_brep::op::Report;
use scx_brep::{EdgeShape, FaceSide};
use scx_curve::Curve;
use scx_local::Motion;
use scx_num::frame::Frame;
use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};

use std::f64::consts::{PI, TAU};

type Side = (Point3, Vec3);

const EPS: f64 = 64. * f64::EPSILON;

/// The outer round wall that `rim`, an edge of the plane face `end`, bounds.
struct Round {
    at: Frame,
    r: f64,
    patches: Vec<FaceId>,
}

/// What to do about an edge that leaves the wall.
struct Plan {
    /// The flats that can be taken off and cut again, those picked first: a flat
    /// that goes altogether is then not moved past the wall on its own.
    lift: Vec<FaceId>,
    /// The two that meet.
    pair: [FaceId; 2],
    at: Frame,
    r: f64,
}

/// The plane each picked face goes to, with its outward side.
fn targets(
    b: &Brep,
    faces: &[FaceId],
    request: Request<'_>,
) -> Option<Vec<(FaceId, Surface, Side)>> {
    let mut out = Vec::new();
    for &id in faces {
        let face = b.face(id)?;
        let (_, n) = outward_plane(face)?;
        let target = match request {
            Request::Supports(with) => with.iter().find(|w| w.0 == id)?.1.clone(),
            Request::Motion(by) => {
                let by = match by {
                    Motion::Offset(d) => Affine::translation(n * d.mm()),
                    by => by.rigid()?,
                };
                face.surface().transformed(&by).ok()?.0
            }
        };
        let Surface::Plane(t) = &target else {
            return None;
        };
        let z = t.frame().z().as_vec();
        let side = (t.frame().origin(), if z.dot(n) > 0. { z } else { -z });
        out.push((id, target, side));
    }
    Some(out)
}

/// The bar `flat` is cut from: a round wall beside it that goes more than
/// half way about its axis, read off the arcs it has on plane ends.
fn bar(b: &Brep, flat: FaceId, tick: &mut dyn FnMut() -> Option<()>) -> Option<Round> {
    // A net has no axis of its own, its circular rim does.
    let mut found: Option<(Frame, f64)> = None;
    for u in b.face(flat)?.uses() {
        tick()?;
        for fin in u.edge().fins().filter(|f| f.face != flat) {
            let w = b.face(fin.face)?;
            match w.surface() {
                Surface::Cylinder(c) => found = Some((*c.frame(), c.radius().mm())),
                Surface::Nurbs(_) => {
                    for u in w.uses() {
                        tick()?;
                        if let EdgeShape::Curve {
                            curve: Curve::Circle(c),
                            ..
                        } = u.edge().shape()
                        {
                            found = Some((*c.frame(), c.radius().mm()));
                        }
                    }
                }
                _ => {}
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (at, r) = found?;
    let (o, z) = (at.origin(), at.z().as_vec());
    let zone = b.resolution().zone().mm();
    let on = |p: Point3| (z.cross(p - o).length() - r).abs() <= zone;
    let mut patches = Vec::new();
    // The turns about the axis the rims cover, each from its start.
    let mut arcs: Vec<[f64; 2]> = Vec::new();
    for w in b.faces() {
        tick()?;
        match w.surface() {
            Surface::Cylinder(c)
                if (c.radius().mm() - r).abs() <= zone
                    && c.frame().z().as_vec().cross(z).length() <= scx_local::TANGENT_ANGLE
                    && z.cross(c.frame().origin() - o).length() <= zone
                    && w.shell(FaceSide::Front).region().is_solid() != (c.sense().sign() > 0.) => {}
            Surface::Nurbs(_) => {
                let mut rims = false;
                for u in w.uses() {
                    tick()?;
                    let e = u.edge();
                    if !on(e.start().point()) || !on(e.end().point()) {
                        rims = false;
                        break;
                    }
                    rims |= matches!(e.shape(), EdgeShape::Curve { curve: Curve::Circle(c), .. }
                        if (c.radius().mm() - r).abs() <= zone);
                }
                if !rims {
                    continue;
                }
            }
            _ => continue,
        }
        patches.push(w.id());
        for u in w.uses() {
            tick()?;
            let e = u.edge();
            let EdgeShape::Curve { curve, interval } = e.shape() else {
                continue;
            };
            if !matches!(curve, Curve::Circle(_) | Curve::Ellipse(_)) {
                continue;
            }
            let angle = |p: Point3| {
                let v = p - o;
                scx_num::fmath::atan2(v.dot(at.y().as_vec()), v.dot(at.x().as_vec()))
            };
            let [from, mid, to] =
                [0., 0.5, 1.].map(|s| angle(curve.point(interval.min() + s * interval.length())));
            let on = |a: f64| (a - from).rem_euclid(TAU);
            arcs.push(if interval.length() >= TAU - EPS {
                [from, TAU]
            } else if on(mid) < on(to) {
                [from, on(to)]
            } else {
                [to, TAU - on(to)]
            });
        }
    }
    (covered(&mut arcs) > PI).then_some(Round { at, r, patches })
}

/// How much of a turn arcs cover, each a start and a length.
fn covered(arcs: &mut [[f64; 2]]) -> f64 {
    for a in arcs.iter_mut() {
        a[0] = a[0].rem_euclid(TAU);
    }
    arcs.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // What the arcs that run over the start of the turn cover there.
    let mut end = arcs.iter().fold(0., |e: f64, a| e.max(a[0] + a[1] - TAU));
    let mut sum = end;
    for &[from, long] in arcs.iter() {
        let to = (from + long).min(TAU);
        sum += (to - from.max(end)).max(0.);
        end = end.max(to);
    }
    sum
}

/// Whether a plane of normal `n` is a side of a bar along `z`, not an end.
fn beside(n: Vec3, z: Vec3) -> bool {
    n.dot(z).abs() < n.cross(z).length()
}

fn plan(
    b: &Brep,
    to: &[(FaceId, Surface, Side)],
    tick: &mut dyn FnMut() -> Option<()>,
) -> Option<Plan> {
    if b.lumps().take(2).count() != 1 {
        return None;
    }
    // A body of planes and cones has no bar.
    if !b
        .faces()
        .any(|f| matches!(f.surface(), Surface::Cylinder(_) | Surface::Nurbs(_)))
    {
        return None;
    }
    let zone = b.resolution().zone().mm();
    let target = |id: FaceId| to.iter().find(|t| t.0 == id).map(|t| t.2);
    let mut read: Vec<(FaceId, Option<Round>)> = Vec::new();
    for edge in b.edges() {
        tick()?;
        let pair: Vec<FaceId> = edge.fins().map(|f| f.face).collect();
        let &[i, j] = pair.as_slice() else {
            continue;
        };
        let pair = [i, j];
        let [Some(old), Some(next)] = pair.map(|id| b.face(id).and_then(outward_plane)) else {
            continue;
        };
        if old.1.cross(next.1).length() <= scx_local::TANGENT_ANGLE {
            continue;
        }
        // The faces it ends on, and whether the edit moves any of the four.
        let mut ends = Vec::new();
        let mut asked = pair.iter().any(|&f| target(f).is_some());
        for v in [edge.start(), edge.end()] {
            let mut on = BTreeSet::new();
            for e in v.edges() {
                on.extend(e.fins().map(|f| f.face).filter(|f| !pair.contains(f)));
            }
            asked |= on.iter().any(|&f| target(f).is_some());
            ends.push((v.point(), on));
        }
        if !asked {
            continue;
        }
        let mut round = None;
        for id in pair {
            if !read.iter().any(|r| r.0 == id) {
                let found = bar(b, id, tick);
                tick()?;
                read.push((id, found));
            }
            round = round.or_else(|| read.iter().position(|r| r.0 == id && r.1.is_some()));
        }
        let Some(Some(round)) = round.and_then(|i| read.get(i)).map(|r| &r.1) else {
            continue;
        };
        let (o, z) = (round.at.origin(), round.at.z().as_vec());
        // Of two sides, an edge of the bar. An end that passes a flat's
        // chord is read by `flat::event`.
        let [(p, n), (q, m)] = [target(i).unwrap_or(old), target(j).unwrap_or(next)];
        if !beside(n, z) || !beside(m, z) {
            continue;
        }
        // Both ends of the edge are ends of the wall. A square column in
        // a round collar has edges inside the collar's circle that are none.
        let bounds = |f: &FaceId| {
            b.face(*f).is_some_and(|f| {
                f.uses()
                    .any(|u| u.edge().fins().any(|f| round.patches.contains(&f.face)))
            })
        };
        if !ends.iter().all(|(_, on)| on.iter().any(bounds)) {
            continue;
        }
        let off = |p: Point3| z.cross(p - o).length() - round.r;
        let mut leaves = false;
        for (at, on) in &ends {
            // An end on the wall itself slides along it.
            if on.iter().any(|f| round.patches.contains(f)) {
                continue;
            }
            // On a plane end the corner goes along with it, on any other it
            // is read at the station where it stands.
            let mut cap = (*at, z);
            if let [f] = on.iter().copied().collect::<Vec<_>>()[..]
                && let Some(plane) = target(f).or_else(|| b.face(f).and_then(outward_plane))
            {
                cap = plane;
            }
            let (s, w) = cap;
            let (nm, mw, wn) = (n.cross(m), m.cross(w), w.cross(n));
            let det = n.dot(mw);
            if det.abs() <= scx_local::TANGENT_ANGLE {
                continue;
            }
            let [a, c, d] = [(p, n), (q, m), (s, w)].map(|(p, n)| flat::travel(p, *at, n));
            let to = *at + (mw * a + wn * c + nm * d) * (1. / det);
            if !to.to_vec().is_finite() {
                return None;
            }
            // Half the resolution: nearer the wall the corner stands on it.
            leaves |= off(*at) <= zone && off(to) > 0.5 * zone;
        }
        if leaves {
            let mut lift = Vec::new();
            for id in pair {
                if ready(b, id, target(id), &round.patches, tick)? {
                    lift.push(id);
                }
            }
            lift.sort_by_key(|&id| (target(id).is_none(), id));
            return Some(Plan {
                lift,
                pair,
                at: round.at,
                r: round.r,
            });
        }
    }
    None
}

/// Whether `id` can be taken off, so that the wall closes over it, and cut
/// again at its plane without reaching anything else of the body.
fn ready(
    b: &Brep,
    id: FaceId,
    to: Option<Side>,
    patches: &[FaceId],
    tick: &mut dyn FnMut() -> Option<()>,
) -> Option<bool> {
    let face = b.face(id)?;
    let (p, n) = outward_plane(face)?;
    let zone = b.resolution().zone().mm();
    let mut wall = false;
    for u in face.uses() {
        tick()?;
        wall |= u.edge().fins().any(|f| {
            patches.contains(&f.face)
                && b.face(f.face)
                    .is_some_and(|w| matches!(w.surface(), Surface::Cylinder(_)))
        });
    }
    if !wall || face.loops().len() != 1 {
        return Some(false);
    }
    for e in b.edges() {
        tick()?;
        // Nothing stands in front of the flat, nor of where it goes.
        for (p, n) in [Some((p, n)), to].into_iter().flatten() {
            if edge_top(e, p, n).is_none_or(|h| h > zone) {
                return Some(false);
            }
        }
    }
    Some(true)
}

/// Make the edit where it takes the common edge of two flats out of the wall
/// of the bar they are cut from; None for any other. Where neither of the two
/// can be taken off, the edit is refused and names them.
pub(in crate::direct) fn leaves(
    b: &Brep,
    faces: &[FaceId],
    request: Request<'_>,
    cx: &mut Cx<'_>,
) -> Result<Option<Done<Moved>>, OffsetError> {
    let Some(to) = targets(b, faces, request) else {
        return Ok(None);
    };
    let mut budget = cx.budget();
    let Some(plan) = scan(cx, &mut budget, |tick| plan(b, &to, tick))? else {
        return Ok(None);
    };
    let refused = || topology(&plan.pair);
    let &lift = plan.lift.first().ok_or_else(refused)?;
    let mut made = stage(
        cx,
        &mut budget,
        |cx| {
            scx_local::delete_faces(b, &[lift], cx)
                .map(Done::kind)
                .map_err(|e| match e {
                    scx_local::LocalError::Stopped => OffsetError::Stopped,
                    other => OffsetError::Local(other),
                })
        },
        |v| Some(&v.report),
    )?;
    // The rest of the edit, on the stock without that flat.
    let mut rest = Vec::new();
    let mut with = Vec::new();
    for (id, target, _) in to.iter().filter(|t| t.0 != lift) {
        let kept = made.changes.faces.kept(*id);
        let [now] = kept.as_slice() else {
            return Err(refused());
        };
        rest.push(*now);
        with.push((*now, target.clone()));
    }
    if !rest.is_empty() {
        let ask = match request {
            Request::Supports(_) => Request::Supports(&with),
            motion @ Request::Motion(_) => motion,
        };
        let moved = cx.metered(&mut budget, |cx| {
            construct(&made.body, &rest, ask, None, cx)
        })?;
        made = made.then(moved);
    }
    let face = b.face(lift).ok_or_else(refused)?;
    let own = to.iter().find(|t| t.0 == lift);
    let target = own.map_or_else(|| face.surface(), |t| &t.1);
    let side = own
        .map(|t| t.2)
        .or_else(|| outward_plane(face))
        .ok_or_else(refused)?;
    let Surface::Plane(plane) = target else {
        return Err(refused());
    };
    // How far the stock reaches past that plane.
    let high = scan(cx, &mut budget, |tick| {
        let mut high = f64::NEG_INFINITY;
        for e in made.body.edges() {
            tick()?;
            high = high.max(edge_top(e, side.0, side.1)?);
        }
        Some(high)
    })?
    .ok_or_else(refused)?;
    if high <= b.resolution().zone().mm() {
        if high > 0. {
            let left = segment(&made.body, &plan, high, side.1).ok_or_else(refused)?;
            made = without(made, lift, left, cx)?;
        }
        cx.metered(&mut budget, |cx| crate::join::gate_moved(&made.body, cx))?;
        made.report = Report {
            work: budget.used(),
            ..made.report
        };
        return Ok(Some(made));
    }
    let chart = [(lift, target.clone())];
    section(
        made,
        lift,
        target,
        plane.frame().z().as_vec().dot(side.1) > 0.,
        Some((Request::Supports(&chart), None)),
        cx,
        budget,
    )
}

/// The record of a segment of the wall no higher than `high`.
fn segment(b: &Brep, plan: &Plan, high: f64, n: Vec3) -> Option<scx_brep::op::Removed> {
    let z = plan.at.z().as_vec();
    // The outermost end each way holds the whole wall behind it.
    let mut caps: [Option<Side>; 2] = [None; 2];
    for f in b.faces() {
        let Some((q, m)) = outward_plane(f) else {
            continue;
        };
        if m.cross(z).length() > scx_local::TANGENT_ANGLE {
            continue;
        }
        let cap = caps.get_mut(usize::from(m.dot(z) > 0.))?;
        if cap.is_none_or(|(p, _)| (q - p).dot(m) > 0.) {
            *cap = Some((q, m));
        }
    }
    let [low, top] = caps;
    let left = scx_num::interval::Ivl::new(0., high);
    let wall = Wall::new(&plan.at, plan.r);
    flat::ring::removed(left, wall.segment(left, n, [low?, top?]))?
}

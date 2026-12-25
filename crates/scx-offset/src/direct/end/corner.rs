// Written for solidcorex. Apache-2.0.
//! Flats of a round bar that meet in an edge, where an edit takes that edge
//! out of the wall. The local edit keeps the faces it is given: it runs the
//! two flats on to their common line outside the bar, and nothing in the
//! body says that the wall should be there again. One of the two is taken
//! off instead, which gives the wall and the other flat their own ground
//! back, the rest of the edit is made, and the flat is cut again.
//!
//! The wall comes back only where it goes more than half way about its axis
//! at the height of that edge. That is a convention: nothing in a body says
//! whether it was cut from a bar or is a plate with a bulged end. A plate's
//! bulge goes half way round at most, and its corners stay square, so up to
//! half a turn, and where the turn is not known to be more, they do here.

use super::flat::support::Wall;
use super::{BTreeSet, Brep, Cx, Done, FaceId, Moved, OffsetError, Surface};
use super::{edge_top, flat, scan, section, without};
use crate::direct::{Request, construct, stage, topology};
use crate::thin::outward_plane;
use scx_brep::op::Report;
use scx_brep::{Edge, EdgeId, EdgeShape, FaceSide, UvSide};
use scx_curve::Curve;
use scx_local::Motion;
use scx_num::frame::Frame;
use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};

use std::f64::consts::{PI, TAU};

type Side = (Point3, Vec3);

/// An outer round wall: the cylinder, and its patches all over the body.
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

/// The outer cylinders the flats of `pair` bound. A wall written as a net is
/// left out: its rims prove neither what lies between them nor on which side
/// the material is, so its body keeps the local edit.
fn rounds(b: &Brep, pair: [FaceId; 2], tick: &mut dyn FnMut() -> Option<()>) -> Option<Vec<Round>> {
    let zone = b.resolution().zone().mm();
    let outer = |id: FaceId| {
        let w = b.face(id)?;
        let Surface::Cylinder(c) = w.surface() else {
            return None;
        };
        (w.shell(FaceSide::Front).region().is_solid() != (c.sense().sign() > 0.))
            .then(|| (*c.frame(), c.radius().mm()))
    };
    let same = |(at, r): (Frame, f64), (to, s): (Frame, f64)| {
        let z = at.z().as_vec();
        (r - s).abs() <= zone
            && to.z().as_vec().cross(z).length() <= scx_local::TANGENT_ANGLE
            && z.cross(to.origin() - at.origin()).length() <= zone
    };
    let mut out: Vec<Round> = Vec::new();
    for id in pair {
        for u in b.face(id)?.uses() {
            tick()?;
            for fin in u.edge().fins().filter(|f| f.face != id) {
                if let Some((at, r)) = outer(fin.face)
                    && !out.iter().any(|o| same((o.at, o.r), (at, r)))
                {
                    let patches = Vec::new();
                    out.push(Round { at, r, patches });
                }
            }
        }
    }
    if !out.is_empty() {
        for f in b.faces() {
            tick()?;
            if let Some(wall) = outer(f.id()) {
                for o in &mut out {
                    if same((o.at, o.r), wall) {
                        o.patches.push(f.id());
                    }
                }
            }
        }
    }
    Some(out)
}

/// Where an edge of a patch passes the station: the angle, how far off it can
/// be, and the edge.
type Pass = (f64, f64, EdgeId);

/// A lower bound of how far `round` goes about its axis in the section square
/// to it through `s`; None where the section is not read.
///
/// A stored edge is within the resolution of the wall's own, so each end of a
/// covered stretch may be off by that. Where two patches share the edge
/// nothing is lost between them.
fn turn(b: &Brep, round: &Round, s: Point3, tick: &mut dyn FnMut() -> Option<()>) -> Option<f64> {
    let zone = b.resolution().zone().mm();
    let (o, r) = (round.at.origin(), round.r);
    let [x, y, z] = [round.at.x(), round.at.y(), round.at.z()].map(scx_num::math::UnitVec3::as_vec);
    let centre = o + z * (s - o).dot(z);
    let angle = |p: Point3| {
        let v = p - o;
        scx_num::fmath::atan2(v.dot(y), v.dot(x)).rem_euclid(TAU)
    };
    let mut stretches: Vec<(f64, [Pass; 2])> = Vec::new();
    for &id in &round.patches {
        let f = b.face(id)?;
        let Surface::Cylinder(c) = f.surface() else {
            return None;
        };
        let covers = |a: f64| {
            let (sin, cos) = (scx_num::fmath::sin(a), scx_num::fmath::cos(a));
            let q = centre + x * (r * cos) + y * (r * sin);
            f.contains_uv(c.invert(q, None).foot().at)
        };
        // Between two passes all is in the patch or nothing is. A point can
        // stand on the patch's own seam, where it does not say.
        let within = |from: f64, long: f64| {
            [0.5, 0.29, 0.73]
                .into_iter()
                .find_map(|k| match covers(from + k * long) {
                    Some(UvSide::Inside) => Some(true),
                    Some(UvSide::Outside) => Some(false),
                    _ => None,
                })
                == Some(true)
        };
        let mut passes: Vec<Pass> = Vec::new();
        for u in f.uses() {
            tick()?;
            let e = u.edge();
            // A seam bounds the chart, not the wall.
            if e.fins().all(|fin| fin.face == id) {
                continue;
            }
            for (p, off) in passes_of(e, centre, z, r, zone)? {
                passes.push((angle(p), off, e.id()));
            }
        }
        passes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&first) = passes.first() else {
            if within(0., TAU) {
                return Some(TAU);
            }
            continue;
        };
        let next = passes.iter().skip(1).copied();
        let next = next.chain([(first.0 + TAU, first.1, first.2)]);
        for (from, to) in passes.iter().copied().zip(next) {
            tick()?;
            let long = to.0 - from.0;
            if long > from.1 + to.1 && within(from.0, long) {
                stretches.push((long, [from, to]));
            }
        }
    }
    let mut sum = 0.;
    for (i, (long, ends)) in stretches.iter().enumerate() {
        sum += long;
        for (_, off, edge) in ends {
            tick()?;
            let shared = stretches
                .iter()
                .enumerate()
                .any(|(j, s)| j != i && s.1.iter().any(|e| e.2 == *edge));
            if !shared {
                sum -= off;
            }
        }
    }
    Some(sum)
}

/// Where the edge `e` of a round wall of radius `r` passes the plane through
/// `s` square to `z`, and how far about the axis each place can be off. None
/// where it runs along that plane, or is no ruling and no plane cut and comes
/// near it.
fn passes_of(e: Edge<'_>, s: Point3, z: Vec3, r: f64, zone: f64) -> Option<Vec<(Point3, f64)>> {
    let EdgeShape::Curve { curve, interval } = e.shape() else {
        return None;
    };
    let up = |p: Point3| (p - s).dot(z);
    match curve {
        Curve::Line(_) => {
            let [a, b] = [e.start().point(), e.end().point()];
            let (h, k) = (up(a), up(b));
            if h.min(k) > zone || h.max(k) < -zone {
                return Some(Vec::new());
            }
            let t = if (k - h).abs() <= zone {
                0.5
            } else {
                (-h / (k - h)).clamp(0., 1.)
            };
            Some(vec![(a + (b - a) * t, zone / r)])
        }
        Curve::Circle(_) | Curve::Ellipse(_) => {
            // Both are a centre and two axes under the cosine and the sine.
            let [p, q, w] = [0., 0.5 * PI, PI].map(|t| curve.point(t));
            let o = p + (w - p) * 0.5;
            let (a, b, h) = ((p - o).dot(z), (q - o).dot(z), up(o));
            let high = scx_num::vector3d::sqrt(a * a + b * b);
            if h.abs() > high + zone {
                return Some(Vec::new());
            }
            if h.abs() >= high - zone {
                // It touches the plane or lies in it: read whether this part does.
                let (lo, hi) = scx_curve::circle_gap::distance_range(curve, *interval, s, z)?;
                return (lo > zone || hi < -zone).then(Vec::new);
            }
            let (mid, half) = (scx_num::fmath::atan2(b, a), scx_num::fmath::acos(-h / high));
            // An error in height goes about the axis by one over the slope.
            let steep = scx_num::vector3d::sqrt((high - h) * (high + h));
            let off = zone / r + zone / steep;
            let mut out = Vec::new();
            for t in [mid - half, mid + half] {
                let past = (t - interval.min()).rem_euclid(TAU);
                if past <= interval.length() + off || past >= TAU - off {
                    out.push((curve.point(t), off));
                }
            }
            Some(out)
        }
        _ => {
            let [lo, hi] = e.curve_box()?.span_along(s, z);
            (lo > zone || hi < -zone).then(Vec::new)
        }
    }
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
    if !b
        .faces()
        .any(|f| matches!(f.surface(), Surface::Cylinder(_)))
    {
        return None;
    }
    let zone = b.resolution().zone().mm();
    let target = |id: FaceId| to.iter().find(|t| t.0 == id).map(|t| t.2);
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
        for round in rounds(b, pair, tick)? {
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
            // The wall at the height of the edge, and no foot or collar beside it.
            let mid = edge.start().point() + (edge.end().point() - edge.start().point()) * 0.5;
            if leaves && turn(b, &round, mid, tick).is_some_and(|t| t > PI) {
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use scx_boolean::{BooleanOp, boolean};
    use scx_brep::Document;
    use scx_brep::op::PlainCx;
    use scx_num::units::Length;

    fn post(z: f64, long: f64, cx: &mut Cx<'_>) -> Brep {
        let at = Frame::new(Point3::new(0., 0., z), Vec3::Z, Vec3::X).unwrap();
        let [r, long] = [11., long].map(Length::from_mm);
        scx_make::cylinder(&at, r, long, cx).unwrap().body
    }

    /// `b` less what lies past `h` at `degrees` from X, over `z`.
    fn flat(b: &Brep, degrees: f64, h: f64, z: f64, cx: &mut Cx<'_>) -> Brep {
        let a = degrees.to_radians();
        let n = Vec3::new(scx_num::fmath::cos(a), scx_num::fmath::sin(a), 0.);
        let y = Vec3::Z.cross(n);
        let at = Frame::new(Point3::new(0., 0., z) + n * h - y * 40., Vec3::Z, n).unwrap();
        let tool = scx_make::block(&at, [80.; 3].map(Length::from_mm), cx)
            .unwrap()
            .body;
        boolean(b, &tool, BooleanOp::Subtract, cx).unwrap().body
    }

    /// The turn read at the edge between the two flats.
    fn read(b: &Brep) -> Option<f64> {
        let mut found = None;
        for e in b.edges() {
            let fins: Vec<_> = e.fins().map(|f| f.face).collect();
            let &[i, j] = fins.as_slice() else { continue };
            let side =
                |id| outward_plane(b.face(id).unwrap()).is_some_and(|(_, n)| n.z.abs() < 0.5);
            if !side(i) || !side(j) {
                continue;
            }
            assert!(found.is_none());
            let tick = &mut || Some(());
            let rounds = rounds(b, [i, j], tick).unwrap();
            let [round] = rounds.as_slice() else {
                return None;
            };
            let mid = e.start().point() + (e.end().point() - e.start().point()) * 0.5;
            found = turn(b, round, mid, tick);
        }
        found
    }

    /// Two flats at half the radius, 60 degrees apart, leave exactly half a turn. The bound
    /// stands under it and within its own allowance of it wherever the flats face.
    #[test]
    fn exactly_half_a_turn_is_never_read_as_more() {
        let doc = Document::default();
        let mut pc = PlainCx::new();
        let cx = &mut pc.cx(&doc);
        for k in [0., 17., 90., 180., 249., 300., 333.] {
            for (h, over) in [(5.5, None), (5.6, Some(true)), (5.4, Some(false))] {
                let mut b = post(-8.5, 17., cx);
                for a in [k, k + 60.] {
                    b = flat(&b, a, h, -20., cx);
                }
                let got = read(&b).unwrap();
                let true_turn = TAU - PI / 3. - 2. * scx_num::fmath::acos(h / 11.);
                assert!(got < true_turn && got > true_turn - 1e-5, "{k} {h}: {got}");
                assert_eq!(got > PI, over == Some(true), "{k} {h}: {got}");
            }
        }
    }

    /// A wall in two patches reads as the whole one: the line between them costs nothing.
    #[test]
    fn a_line_across_the_wall_does_not_change_the_turn() {
        let doc = Document::default();
        let mut pc = PlainCx::new();
        let cx = &mut pc.cx(&doc);
        for h in [5.4, 5.5, 5.6] {
            let mut b = post(-8.5, 17., cx);
            for a in [0., 60.] {
                b = flat(&b, a, h, -20., cx);
            }
            let whole = read(&b).unwrap();
            let foot = Point3::new(
                11. * scx_num::fmath::cos(4.),
                11. * scx_num::fmath::sin(4.),
                0.,
            );
            let wall = b
                .faces()
                .find(|f| {
                    matches!(f.surface(), Surface::Cylinder(c)
                        if f.contains_uv(c.invert(foot, None).foot().at) == Some(UvSide::Inside))
                })
                .unwrap()
                .id();
            let line = scx_curve::Line::new(foot, Vec3::Z).unwrap();
            let ivl = scx_num::extent1d::Extent1d::new(-9., 9.).unwrap();
            let cut = scx_boolean::Cut::over(Curve::Line(line), ivl);
            let split = scx_boolean::imprint_curves(&b, wall, &[cut], cx).unwrap();
            let split = split.done.body;
            assert!(split.faces().count() > b.faces().count());
            assert!((read(&split).unwrap() - whole).abs() < 1e-12, "{h}");
        }
    }

    /// A full foot of the same radius under the flats is one face with the wall over it. Only
    /// the wall at the height of the flats' edge counts.
    #[test]
    fn a_full_foot_below_the_flats_lends_no_turn() {
        let doc = Document::default();
        let mut pc = PlainCx::new();
        let cx = &mut pc.cx(&doc);
        for (h, bar) in [(5., false), (6., true)] {
            let mut b = post(-28.5, 37., cx);
            for a in [0., 60.] {
                b = flat(&b, a, h, -8.5, cx);
            }
            assert_eq!(read(&b).unwrap() > PI, bar, "{h}");
        }
    }

    /// The rims of a wall written as nets are the circles they were. Nothing here proves what
    /// lies between them, so no bar is read.
    #[test]
    fn a_wall_of_nets_is_no_bar() {
        let doc = Document::default();
        let mut pc = PlainCx::new();
        let cx = &mut pc.cx(&doc);
        let mut b = post(-8.5, 17., cx);
        for a in [0., 40.] {
            b = flat(&b, a, 10., -20., cx);
        }
        assert!(read(&b).unwrap() > PI);
        let mut draft = b.edit();
        for f in b.faces() {
            if matches!(f.surface(), Surface::Cylinder(_)) {
                let net = f.surface().to_nurbs(&f.uv_box().unwrap()).unwrap();
                let net = std::sync::Arc::new(net).with_smooth_periods();
                draft.face_mut(f.id()).unwrap().surface = Surface::Nurbs(net);
                draft
                    .write_pcurves_fitting(
                        f.id(),
                        &doc,
                        scx_brep::op::Proofs::Prove,
                        &mut scx_num::budget::Budget::unlimited(),
                        &scx_num::budget::Stop::new(),
                    )
                    .unwrap();
            }
        }
        assert_eq!(read(&draft.finish(&doc).unwrap().0), None);
    }
}

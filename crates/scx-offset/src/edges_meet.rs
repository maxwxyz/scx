// Written for solidcorex. Apache-2.0.
//! Edges that come to lie on one another as faces are offset (row `PF9027`): two inside corners of
//! a notch, or a neck between two rooms, whose sides move until they meet exactly along a line.
//!
//! The material (or the space) is pinched to nothing there and still holds together elsewhere, or by the
//! line alone. The topology does not change, so the join carries both edges to one place; a body may
//! not hold one line twice. Both routes name it alike, by the two edges of the input:
//! [`apart`] reads the joined body, [`of_faces`] what the winding rule built.
//! An edge that the offset first makes, between faces that share none there, has no name in the input: the
//! cause then has the other edge alone, or none, with the faces round the line.
//! Two edges that share a stretch but no end, on one shell, are two edges: a pocket's floor that comes level
//! with a tunnel beside it. The body is sound and stays ([`held_twice`]).
//! A Boolean opens such a line only where both its ends are free (`PF8542`), and these end inside a
//! wall (`PF9030`).

use scx_brep::need::reach as recorded_reach;
use scx_brep::op::Done;
use scx_brep::{Brep, Edge, EdgeId, EdgeShape, Face, FaceId, FaceSide, Fin, Origin, ShellId};
use scx_curve::{Curve, CurveError};
use scx_num::budget::{Budget, Stop};
use scx_num::tol::zone_reach_3d;
use scx_num::units::Length;
use scx_num::vector3d::Point3;

use crate::error::{OffsetError, OffsetUnsupported, TopologyCause};
use crate::planar::spend;

/// A straight edge of the result.
struct Straight {
    id: EdgeId,
    ends: [Point3; 2],
    /// The farthest its curve stands off the line between them: none for a line.
    off: f64,
}

/// How far apart `s` and `r` may run and still touch, on two shells that share nothing: as the check of a body
/// held to `zone` reads it, the zone and the rounding of coordinates as large as theirs, and what their curves
/// may stand off their lines: two that are not shown apart are one.
fn reach(s: &Straight, r: &Straight, zone: f64) -> f64 {
    zone_reach_3d(Length::from_mm(zone), s.size().max(r.size())).mm() + s.off + r.off
}

/// How far apart the lines of `s` and `r` may run where their curves are shown to touch: [`reach`]'s allowances
/// taken from the zone, not added to it. Below nothing where the curves are not known well enough.
fn sure(s: &Straight, r: &Straight, zone: f64) -> f64 {
    2. * zone - reach(s, r, zone)
}

impl Straight {
    /// The largest coordinate of its ends.
    fn size(&self) -> f64 {
        let of = |p: Point3| p.x.abs().max(p.y.abs()).max(p.z.abs());
        self.ends.iter().fold(0., |m, &p| of(p).max(m))
    }
}

/// How far `p` stands from the line of `s`, and how far along it from its start.
fn on(s: &Straight, p: Point3) -> (f64, f64) {
    let [a, b] = s.ends;
    let along = (b - a) * (1. / a.distance(b));
    let t = (p - a).dot(along);
    ((p - (a + along * t)).length(), t)
}

/// Whether `s` and `r` have the same two ends, within `reach`: one edge, however short it is.
fn same_ends(s: &Straight, r: &Straight, reach: f64) -> bool {
    let [[a, b], [p, q]] = [s.ends, r.ends];
    let near = |x: Point3, y: Point3| x.distance(y) <= reach;
    (near(a, p) && near(b, q)) || (near(a, q) && near(b, p))
}

/// The stretch `s` shares with `r`: from where to where along `s`, less than nothing where they share none.
fn share(s: &Straight, r: &Straight) -> [f64; 2] {
    let [a, b] = r.ends.map(|x| on(s, x).1);
    let long = s.ends[0].distance(s.ends[1]);
    [a.min(b).max(0.), a.max(b).min(long)]
}

/// Whether `s` and `r` run within `reach` of each other over more than a zone.
fn together(s: &Straight, r: &Straight, zone: f64, reach: f64) -> bool {
    let [a, b] = r.ends.map(|x| on(s, x).1);
    let [lo, hi] = share(s, r);
    if hi - lo <= zone {
        return false;
    }
    // between the two ends `r` leaves `s` evenly: its distance is the largest at an end of what they share
    let [u, w] = r.ends;
    let at = |t: f64| on(s, u + (w - u) * ((t - a) / (b - a))).0;
    at(lo) <= reach && at(hi) <= reach
}

/// A straight edge of `b` longer than `zone`: a line, or another curve that its hull keeps within `zone` of
/// the line between its ends (the edge of two spline walls is a spline, `PF9302`).
fn straight(b: &Brep, id: EdgeId, zone: f64) -> Option<Straight> {
    let EdgeShape::Curve { curve, interval } = b.edge(id)?.shape() else {
        return None;
    };
    let ends = [interval.min(), interval.max()].map(|t| curve.point(t));
    if ends[0].distance(ends[1]) <= zone {
        return None;
    }
    let mut s = Straight { id, ends, off: 0. };
    if matches!(curve, Curve::Line(_)) {
        return Some(s);
    }
    let (hull, rounding) = curve.hull_points(interval.min(), interval.max())?;
    let far = hull.iter().map(|&p| on(&s, p).0);
    s.off = far.fold(0., f64::max) + 2. * rounding;
    (s.off <= zone).then_some(s)
}

/// The refusal naming the input's `edges` that meet, and the faces they bound with those of `round`.
pub(crate) fn meet(body: &Brep, edges: [Option<EdgeId>; 2], round: Vec<FaceId>) -> OffsetError {
    let mut faces = round;
    let of = edges.iter().filter_map(|&e| body.edge(e?));
    faces.extend(of.flat_map(|e| e.fins().map(|f| f.face)));
    faces.sort_unstable();
    faces.dedup();
    OffsetError::Unsupported(OffsetUnsupported::TopologyChanges {
        faces,
        cause: Some(TopologyCause::EdgesMeet { edges }),
    })
}

/// Whether `e` is [`meet`]'s refusal.
pub(crate) const fn is(e: &OffsetError) -> bool {
    matches!(
        e,
        OffsetError::Unsupported(OffsetUnsupported::TopologyChanges {
            cause: Some(TopologyCause::EdgesMeet { .. }),
            ..
        })
    )
}

/// Whether `b` holds its edges `s` and `r`, or a stretch they share, twice, as its check reads it. On two shells that
/// share nothing: they have the same two ends or run along one another, within `far`. On one shell: they have the
/// same two ends, or they run along one another and two of their ends are two vertices within `zone` of each other;
/// the zone as it is, or `far` where that is less, since what joins them there has a length the check decides exactly
/// (a riser one zone tall stands). With [`reach`] for `far` a pair that may touch is found, with [`sure`] one that does.
fn held_twice(b: &Brep, s: &Straight, r: &Straight, zone: f64, far: f64) -> bool {
    if !same_ends(s, r, far) && !together(s, r, zone, far) {
        return false;
    }
    let (Some(e), Some(f)) = (b.edge(s.id), b.edge(r.id)) else {
        return false;
    };
    let shells = |e: Edge| -> Vec<ShellId> {
        let faces = e.fins().filter_map(|f| b.face(f.face));
        let both = |f: Face| [FaceSide::Front, FaceSide::Back].map(|side| f.shell(side).id());
        faces.flat_map(both).collect()
    };
    let within = zone.min(far);
    let [p, q] = [e, f].map(|e| [e.start(), e.end()]);
    let of_r = shells(f);
    if !shells(e).iter().any(|x| of_r.contains(x)) {
        return true;
    }
    let near = p
        .iter()
        .any(|a| (q.iter()).any(|b| a.id() != b.id() && a.point().distance(b.point()) <= within));
    same_ends(s, r, within) || (near && together(s, r, zone, within))
}

/// Whether the edges `s` and `r` of `b` are shown to stand clear of one another: their curves, from hulls with their
/// rounding ([`Curve::proved_apart`]), and their ends, by more than the check's reach at the widest accuracy recorded on any
/// of them. The allowance of [`reach`] has no side; this has, so a curve that bows away is clear.
fn clear(
    b: &Brep,
    s: &Straight,
    r: &Straight,
    zone: f64,
    stop: &Stop,
) -> Result<bool, OffsetError> {
    let (Some(e), Some(f)) = (b.edge(s.id), b.edge(r.id)) else {
        return Ok(false);
    };
    let (
        EdgeShape::Curve {
            curve: c,
            interval: x,
        },
        EdgeShape::Curve {
            curve: d,
            interval: y,
        },
    ) = (e.shape(), f.shape())
    else {
        return Ok(false);
    };
    let [p, q] = [e, f].map(|e| [e.start(), e.end()]);
    let held = p.iter().chain(&q).map(|v| v.accuracy());
    let held = held.chain([e.accuracy(), f.accuracy()]);
    let held = held.map(|a| recorded_reach(a, b.resolution()));
    let held = held.fold(zone, f64::max);
    let far = zone_reach_3d(Length::from_mm(held), s.size().max(r.size()) + zone);
    let far = far.mm().next_up();
    let mut ends = p
        .iter()
        .flat_map(|a| q.iter().map(|b| a.point().distance(b.point())));
    if !ends.all(|d| d > far) {
        return Ok(false);
    }
    match c.proved_apart(*x, d, *y, Length::from_mm(far), stop) {
        Ok(apart) => Ok(apart),
        Err(CurveError::Stopped) => Err(OffsetError::Stopped),
        Err(_) => Ok(false),
    }
}

/// Whether what `made` holds twice, its edges `now`, is what `body` held there, its edges `was`: the two run on the
/// curves they ran on, or the two of `body` are shown to touch; and the stretch the two of `made` share is no longer than
/// the one the two of `body` shared. Two that only may have touched, on other curves now, excuse nothing.
fn was_there(
    body: &Brep,
    was: [&Straight; 2],
    made: &Brep,
    now: [&Straight; 2],
    zone: f64,
) -> bool {
    let [[p, q], [s, r]] = [was, now];
    if p.id == q.id || !held_twice(body, p, q, zone, reach(p, q, zone)) {
        return false;
    }
    // the same curve, on whatever stretch of it
    let same = |was: &Straight, now: &Straight| {
        let shapes = [body.edge(was.id), made.edge(now.id)].map(|e| e.map(Edge::shape));
        matches!(shapes, [Some(EdgeShape::Curve { curve: a, .. }), Some(EdgeShape::Curve { curve: b, .. })] if a == b)
    };
    let stay = same(p, s) && same(q, r);
    if !stay && !held_twice(body, p, q, zone, sure(p, q, zone)) {
        return false;
    }
    let [lo, hi] = share(p, q);
    let [a, b] = s.ends;
    let along = (b - a) * (1. / a.distance(b));
    let new = share(s, r).map(|t| on(p, a + along * t).1);
    new.iter().all(|&t| lo - zone <= t && t <= hi + zone)
}

/// That no two straight edges of the join `done` of `body` are [`held_twice`]. Two that `body`
/// held twice are its own ([`was_there`]); two that only shared a stretch there are not. Asked only of two that are not
/// shown [`clear`] in the result. The work is charged to `budget` and added
/// to the report.
///
/// # Errors
///
/// [`meet`]'s refusal, for the first two in id order; [`OffsetError::Exhausted`] and
/// [`OffsetError::Stopped`].
// perf: one sweep over the straight edges, along the axis they reach furthest on, after every join that
// passes its gate.
pub(crate) fn apart<K>(
    body: &Brep,
    mut done: Done<K>,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Done<K>, OffsetError> {
    let before = budget.used();
    let made = &done.body;
    let zone = made.resolution().zone().mm();
    let edges: Vec<Straight> = made
        .edges()
        .filter_map(|e| straight(made, e.id(), zone))
        .collect();
    let axes: [fn(Point3) -> f64; 3] = [|p| p.x, |p| p.y, |p| p.z];
    let spread = |axis: fn(Point3) -> f64| {
        let on = edges.iter().flat_map(|s| s.ends).map(axis);
        let (lo, hi) = on.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(x), hi.max(x))
        });
        hi - lo
    };
    let Some((_, axis)) =
        (axes.map(|a| (spread(a), a)).into_iter()).max_by(|a, b| a.0.total_cmp(&b.0))
    else {
        return Ok(done);
    };
    // each with the least and largest place it has along that axis, its curve's stand off the line
    // in it; the sweep below reaches as far as any pair does (`together`)
    let mut all: Vec<([f64; 2], &Straight)> = (edges.iter())
        .map(|s| {
            let [a, b] = s.ends.map(axis);
            ([a.min(b) - s.off, a.max(b) + s.off], s)
        })
        .collect();
    all.sort_by(|(a, s), (b, r)| a[0].total_cmp(&b[0]).then(s.id.cmp(&r.id)));
    let size = edges.iter().map(Straight::size).fold(0., f64::max);
    let far = zone_reach_3d(Length::from_mm(zone), size).mm();
    // the input's edge that `id` was
    let from = |id: EdgeId| {
        body.edge(id).map(Edge::id).or_else(|| {
            let was = done.changes.edges.origins(id)?;
            was.iter().find_map(|o| match o {
                Origin::Edge(e) => Some(*e),
                _ => None,
            })
        })
    };
    let mut first: Option<[EdgeId; 2]> = None;
    for (i, (over, s)) in all.iter().enumerate() {
        let near = all.iter().skip(i + 1);
        let mut asked = 1;
        for (_, r) in near.take_while(|(at, _)| at[0] <= over[1] + far) {
            asked += 1;
            let mut pair = [s.id, r.id];
            pair.sort_unstable();
            if first.is_none_or(|f| pair < f)
                && held_twice(made, s, r, zone, reach(s, r, zone))
                && !clear(made, s, r, zone, stop)?
            {
                let had = [s.id, r.id].map(|e| straight(body, from(e)?, zone));
                if !matches!(&had, [Some(p), Some(q)] if was_there(body, [p, q], made, [s, r], zone))
                {
                    first = Some(pair);
                }
            }
        }
        spend(budget, stop, asked)?;
    }
    let Some([a, b]) = first else {
        done.report = done.report.plus_work(budget.used() - before);
        return Ok(done);
    };
    Err(meet(body, [from(a), from(b)], Vec::new()))
}

/// The edges of `body` between faces of `faces` that run along `line` past its middle, where the winding
/// rule's result has those faces round that line; none where they are more than two.
pub(crate) fn of_faces(body: &Brep, faces: &[FaceId], line: [Point3; 2]) -> [Option<EdgeId>; 2] {
    let zone = body.resolution().zone().mm();
    let along = (line[1] - line[0]) * (1. / line[0].distance(line[1]));
    let middle = line[0] + (line[1] - line[0]) * 0.5;
    let mut found = body.edges().filter(|e| {
        let fins: Vec<Fin> = e.fins().collect();
        let round = matches!(&fins[..], [f, g] if f.face != g.face
            && faces.contains(&f.face)
            && faces.contains(&g.face));
        round
            && straight(body, e.id(), zone).is_some_and(|s| {
                let [t, u] = s.ends.map(|p| (p - middle).dot(along));
                let long = s.ends[0].distance(s.ends[1]);
                ((t - u).abs() - long).abs() <= zone && t.min(u) < 0. && t.max(u) > 0.
            })
    });
    let pair = [found.next(), found.next()].map(|e| e.map(Edge::id));
    if found.next().is_some() {
        return [None; 2];
    }
    pair
}

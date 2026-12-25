// Written for solidcorex. Apache-2.0.
//! A blend wider than the bevel its edge ends on, asked with a corner the crease trim does not
//! cut (row `PF8811`): a corner of three blends, a setback, or a concave edge at the same vertex.
//!
//! The blend stops at the bevel's foot ([`crate::narrow_end`], rules 1 and 2). The crease trim
//! makes that cap for convex chains whose corners are turns of two or ends; the build with
//! every other corner cuts an edge's end on its end face's plane. So here the end face is
//! moved out to the cap: what the bevel took off the part between itself and the cap is filled
//! in ([`filling`]), all the asks are blended on that part as they would be on any other, and the
//! fill is cut away again. The section the blend ends with then lies on
//! the cap, and beside the bevel it takes what its section takes of the part there.
//!
//! **Decided from the geometry**, before anything is built ([`carried`]):
//! - an end of a convex chain is capped past an end face narrower than its blend
//!   ([`crate::crease::narrow_ends`]);
//! - the plan holds a corner the trim does not cut: one of three blended edges or more, one that
//!   is set back or bridges to the round of a smaller edge built before it, or any of a concave chain;
//! - the blend there is of one size along a line, between faces that are planes as they stand,
//!   and the end face is bounded by lines, with no other asked edge at its corners.
//!
//! **Other solids.** One the fill can reach (by their boxes) is set aside before the fill and put
//! back after the cut as it was, told as itself ([`apart`]): in the fill it would be blended and cut
//! away with it. Not asked where it touches the blended solid or shares a cavity with it; refused
//! where a concave chain's fill runs into it.
//!
//! Every end so capped gets its fill before the one blend. Once the route is chosen, a step that
//! gives nothing is the blend's refusal ([`RollWhy::NarrowEnd`]), as it is where one of the
//! ends is not such a one, and, read before the blend, where something of the blended solid (an
//! arm, a rib) stands in the fill or against a side of it ([`sides_clear`]): the blend would run
//! into it. Corners taken apart into passes (Mixed ones) are not asked here: each pass is
//! read on its own.
//!
//! The end face goes with the fill and comes back with the cut: the new face is told as made
//! of the old one. Nothing here is sampled.

use scx_boolean::BooleanOp;
use scx_brep::op::{Cx, Done, Report, settle};
use scx_brep::{
    Brep, Changes, EdgeId, EdgeShape, Entity, EntityChanges, FaceId, Operand, Origin, Origins,
    PartError, RegionId, VertexId,
};
use scx_num::budget::Budget;
use scx_num::error::ErrorKind;
use scx_num::extent3d::Extent3d;
use scx_num::frame::Frame;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::Segment;
use scx_surface::{Plane, Surface};

use super::{
    Meter, OUTSIDE, Step, beside, edge_middle, faces_at, frame_square_to, join_run_on,
    splits_merged, then,
};
use crate::carry_on::{own, stops};
use crate::corner::{CornerEvent, CornerRoute};
use crate::crease::{NarrowEnd, Reach, narrow_ends};
use crate::insert::{Blended, InsertError};
use crate::overflow::RollWhy;
use crate::plan::Plan;
use crate::{Bend, BlendAsk, BlendOptions, CornerKind, JoinKind};

/// What [`carried`] answers.
pub(crate) enum Past {
    /// No end is capped past a narrow face, or the crease trim is for the plan.
    Not,
    /// The faces of `edge` at its end on `face` are written as nets: the blend is asked again with
    /// them on their planes ([`crate::flat::run_out_flats`]).
    Nets {
        /// The edge.
        edge: EdgeId,
        /// Its end face.
        face: FaceId,
    },
    /// The blend.
    Made(Box<Blended>),
}

/// `asks` blended past the narrow ends of `plan` (module docs).
///
/// # Errors
///
/// [`InsertError::Unrolled`] with [`RollWhy::NarrowEnd`] where a step gives nothing; the
/// budget's, a stop's and a defect of the blend on the filled part.
pub(crate) fn carried(
    body: &Brep,
    plan: &Plan,
    asks: &[BlendAsk],
    routes: &[(VertexId, CornerRoute)],
    opts: &BlendOptions,
    cx: &mut Cx<'_>,
    budget: &mut Budget,
) -> Result<Past, InsertError> {
    if !past_trim(plan, routes) {
        return Ok(Past::Not);
    }
    let ends = narrow_ends(body, plan, asks, Reach::Every, budget, cx)?;
    let Some(first) = ends.first() else {
        return Ok(Past::Not);
    };
    let net = |f: FaceId| {
        body.face(f)
            .is_some_and(|f| matches!(f.surface(), Surface::Nurbs(_)))
    };
    if cx.promotes()
        && let Some(end) = ends
            .iter()
            .find(|end| net(end.face) && end.sides.into_iter().any(net))
    {
        return Ok(Past::Nets {
            edge: end.edge,
            face: end.face,
        });
    }
    let asked = |e: EdgeId| asks.iter().any(|a| a.edges.contains(&e));
    if !ends.iter().all(|end| stands(body, end, &asked, cx)) {
        return Ok(Past::Not);
    }
    let mark = cx.scratch.owed_mark();
    let mut meter = Meter::new(cx, budget.used(), false, None)?;
    let done = on_fills(body, plan, asks, &ends, opts, &mut meter, cx);
    budget.record(meter.used().saturating_sub(budget.used()));
    let mut done = match done? {
        Some(Some(done)) => done,
        Some(None) => return Ok(Past::Not),
        None => {
            return Err(InsertError::Unrolled {
                overflow: Box::new(first.overflow()),
                why: RollWhy::NarrowEnd { face: first.face },
            });
        }
    };
    let work = meter.used();
    let warnings = settle(&mut done.done.body, cx.scratch, mark);
    let Blended { done, made, fills } = done;
    let report = Report::new(warnings, Vec::new(), Vec::new(), work);
    Ok(Past::Made(Box::new(Blended::new(
        Done::new(done.body, done.changes, report),
        made,
        fills,
    ))))
}

/// Whether `plan`, built in one pass, holds a corner the crease trim does not cut
/// (`crate::crease`'s end cut takes turns of two, ends and a chain's own joins).
fn past_trim(plan: &Plan, routes: &[(VertexId, CornerRoute)]) -> bool {
    let one_pass = !routes.iter().any(|(_, r)| {
        matches!(
            r,
            CornerRoute::Built(CornerEvent::Mixed) | CornerRoute::Unsupported { .. }
        )
    });
    one_pass
        && (plan.chains().iter().any(|c| c.bend() == Bend::Concave)
            || plan.corners().iter().any(|c| {
                c.blended().len() > 2
                    || !matches!(
                        c.kind(),
                        CornerKind::Turn | CornerKind::End(_) | CornerKind::Join(JoinKind::Plain)
                    )
            })
            || routes
                .iter()
                .any(|(_, r)| !matches!(r, CornerRoute::Built(_))))
}

/// Whether the fill is for `end` (module docs).
fn stands(body: &Brep, end: &NarrowEnd, asked: &impl Fn(EdgeId) -> bool, cx: &Cx<'_>) -> bool {
    let flat = |f: FaceId| {
        body.face(f)
            .is_some_and(|f| matches!(f.surface(), Surface::Plane(_)))
    };
    let Some(face) = body.face(end.face) else {
        return false;
    };
    end.even
        && end.sides.into_iter().all(flat)
        // the end face is made again as a plane
        && (cx.promotes() || flat(end.face))
        && face.loops().flat_map(scx_brep::Loop::uses).all(|u| {
            u.edge().ends().into_iter().all(|v| {
                body.vertex(v)
                    .is_some_and(|x| x.edges().all(|e| e.id() == end.edge || !asked(e.id())))
            })
        })
}

/// The asks blended past `ends`, the solids the fills reach set aside meanwhile; `Some(None)`
/// where a solid in reach cannot be set aside, and `None` where the part stands in a fill or
/// against its side (module docs), read before anything is blended, or a step gives nothing.
fn on_fills(
    body: &Brep,
    plan: &Plan,
    asks: &[BlendAsk],
    ends: &[NarrowEnd],
    opts: &BlendOptions,
    m: &mut Meter,
    cx: &mut Cx<'_>,
) -> Step<Option<Blended>> {
    let mut fills = Vec::with_capacity(ends.len());
    for end in ends {
        let Some(fill) = filling(body, end, m, cx)? else {
            return Ok(None);
        };
        fills.push(fill);
    }
    let set_aside = match apart(body, asks, &fills, cx) {
        Apart::Whole => None,
        Apart::Aside(parts) => Some(parts),
        Apart::Not => return Ok(Some(None)),
    };
    let part = set_aside.as_ref().map_or(body, |parts| &parts.0);
    for fill in &fills {
        let Some(within) = m.op(part, fill, BooleanOp::Intersect, cx)? else {
            return Ok(None);
        };
        if within.body.faces().next().is_some() {
            return Ok(None);
        }
    }
    let Some(done) = built(part, asks, ends, &fills, opts, m, cx)? else {
        return Ok(None);
    };
    match set_aside {
        None => Ok(Some(Some(done))),
        Some(parts) => {
            // a concave chain's fill may run into it: nothing else is added to the part
            let rest = &parts.1;
            if plan.chains().iter().any(|c| c.bend() != Bend::Convex) {
                let Some(met) = m.op(&done.done.body, rest, BooleanOp::Intersect, cx)? else {
                    return Ok(None);
                };
                if met.body.faces().next().is_some() {
                    return Ok(None);
                }
            }
            put_back(done, rest, cx).map(|done| Some(Some(done)))
        }
    }
}

/// What [`apart`] answers.
enum Apart {
    /// No other solid is in reach of a fill.
    Whole,
    /// The body without the solids in reach, and those.
    Aside(Box<(Brep, Brep)>),
    /// One in reach cannot be set aside (module docs).
    Not,
}

/// `body` without the solids no ask is on whose box meets that of one of `fills`, and those.
fn apart(body: &Brep, asks: &[BlendAsk], fills: &[Brep], cx: &Cx<'_>) -> Apart {
    let tol = cx.doc.resolution().zone().mm();
    let on = |lump: RegionId| {
        body.region(lump)
            .into_iter()
            .flat_map(scx_brep::Region::shells)
            .flat_map(scx_brep::Shell::faces)
            .map(|(f, _)| f)
    };
    let asked = |e: EdgeId| asks.iter().any(|a| a.edges.contains(&e));
    let near = |r: RegionId| {
        let mut all: Option<Extent3d> = None;
        for f in on(r) {
            // a face with no box may be anywhere
            let Some(b) = f.bounding_box() else {
                return true;
            };
            all = Some(all.map_or(b, |a| a.union(b)));
        }
        fills.iter().any(|fill| match (all, fill.bounding_box()) {
            (Some(a), Some(b)) => !a.are_disjoint(&b, tol),
            _ => true,
        })
    };
    let reached: Vec<RegionId> = body
        .lumps()
        .filter(|&r| !on(r).any(|f| f.uses().any(|u| asked(u.edge().id()))) && near(r))
        .collect();
    if reached.is_empty() {
        return Apart::Whole;
    }
    let is = |r: RegionId| reached.contains(&r);
    let touching = body
        .region_contacts()
        .iter()
        .any(|c| is(c.regions[0]) != is(c.regions[1]));
    // a cavity one of each stands on: neither is outside the other
    let nested = body
        .regions()
        .filter(|r| !r.is_solid() && !r.is_outside())
        .any(|r| {
            let mut walls = r
                .shells()
                .flat_map(scx_brep::Shell::faces)
                .map(|(f, side)| is(f.shell(side.other()).region().id()));
            walls
                .next()
                .is_some_and(|first| walls.any(|other| other != first))
        });
    // what an import left out is listed on the body: each part would list it again
    if touching || nested || !body.removed().is_empty() {
        return Apart::Not;
    }
    let kept: Vec<RegionId> = body.lumps().filter(|&r| !is(r)).collect();
    match (body.part(&kept, cx.doc), body.part(&reached, cx.doc)) {
        (Ok((part, _)), Ok((rest, _))) => Apart::Aside(Box::new((part, rest))),
        _ => Apart::Not,
    }
}

/// `done` with the solids `rest` that [`apart`] took off beside it again, as they were: each of
/// their faces, edges and vertices told as the one it was.
fn put_back(done: Blended, rest: &Brep, cx: &Cx<'_>) -> Result<Blended, InsertError> {
    /// `now` is `was` under a new id.
    fn moved<I: Copy + Ord>(c: &mut EntityChanges<I>, was: I, now: I, origin: Origin) {
        c.removed.push(was);
        c.created.push((now, Origins::new(vec![origin])));
    }
    let Blended { done, made, fills } = done;
    let (body, maps) = scx_brep::compound(&[&done.body, rest], cx.doc).map_err(|e| match e {
        PartError::Unfinished(u) => crate::pole_fault::unfinished(cx.doc.resolution())(u),
        // a table run out: it takes no region and removes none
        _ => InsertError::Full,
    })?;
    let mut changes = done.changes;
    if let Some(map) = maps.get(1) {
        for f in rest.faces().map(scx_brep::Face::id) {
            if let Some(now) = map.face(f) {
                moved(&mut changes.faces, f, now, Origin::Face(f));
            }
        }
        for e in rest.edges().map(scx_brep::Edge::id) {
            if let Some(now) = map.edge(e) {
                moved(&mut changes.edges, e, now, Origin::Edge(e));
            }
        }
        for v in rest.vertices().map(scx_brep::Vertex::id) {
            if let Some(now) = map.vertex(v) {
                moved(&mut changes.vertices, v, now, Origin::Vertex(v));
            }
        }
    }
    changes.faces.removed.sort_unstable();
    changes.faces.created.sort_unstable();
    changes.edges.removed.sort_unstable();
    changes.edges.created.sort_unstable();
    changes.vertices.removed.sort_unstable();
    changes.vertices.created.sort_unstable();
    Ok(Blended::new(
        Done::new(body, changes, done.report),
        made,
        fills,
    ))
}

/// What the end face of `end` leaves empty before its cap: the end face's outline swept along the
/// run-out, beside the end face's outer side, up to the cap.
fn filling(body: &Brep, end: &NarrowEnd, m: &mut Meter, cx: &mut Cx<'_>) -> Step<Brep> {
    let Some(at) = body.vertex(end.vertex).map(scx_brep::Vertex::point) else {
        return Ok(None);
    };
    let Some(frame) = frame_square_to(at, end.out) else {
        return Ok(None);
    };
    let Some(outline) = outline(body, end.face, &frame, cx) else {
        return Ok(None);
    };
    let (o, x, y) = (frame.origin(), Vec3::from(frame.x()), Vec3::from(frame.y()));
    let z: Vec3 = frame.z().into();
    // how far along the run-out the plane through `q` square to `n` is beside each corner
    let reach = |q: Point3, n: Vec3| {
        let run = n.dot(z);
        outline
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], p| {
                let t = (q - (o + x * p.x + y * p.y)).dot(n) / run;
                [a.min(t), b.max(t)]
            })
    };
    let [low, high] = reach(at, end.normal);
    let deep = (end.cap.at - at).dot(z);
    // room past the two planes for the cuts by them, as deep as the end face
    let room = (high - low).max(deep);
    let top = match end.cap.on {
        None => deep,
        Some(_) => reach(end.cap.at, end.cap.normal)[1] + room,
    };
    if !(low.is_finite() && top.is_finite() && top > low - room) {
        return Ok(None);
    }
    let sides = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(a, b)| Segment::line(*a, *b))
        .collect();
    let Some(column) = m.prism(&frame, sides, Vec::new(), [low - room, top], cx)? else {
        return Ok(None);
    };
    let plane = |q: Point3, n: Vec3| frame_square_to(q, n).map(|f| Surface::Plane(Plane::new(f)));
    let Some(face) = plane(at, end.normal) else {
        return Ok(None);
    };
    let Some(past) = beside(&column, &face, true, m, cx)? else {
        return Ok(None);
    };
    if end.cap.on.is_none() {
        return Ok(Some(past));
    }
    let Some(cap) = plane(end.cap.at, end.cap.normal) else {
        return Ok(None);
    };
    beside(&past, &cap, true, m, cx)
}

/// The outer outline of the flat `face`, its corners seen along `frame`'s z, counterclockwise;
/// `None` where an edge of it is no line.
fn outline(body: &Brep, face: FaceId, frame: &Frame, cx: &Cx<'_>) -> Option<Vec<Point2>> {
    let tol = cx.doc.resolution().approx().mm();
    let (o, x, y) = (frame.origin(), Vec3::from(frame.x()), Vec3::from(frame.y()));
    let area = |c: &[Point2]| {
        c.iter()
            .zip(c.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum::<f64>()
    };
    let mut best: Option<(f64, Vec<Point2>, bool)> = None;
    for l in body.face(face)?.loops() {
        let mut corners = Vec::new();
        let mut lines = true;
        for u in l.uses() {
            let EdgeShape::Curve { curve, interval } = u.edge().shape() else {
                lines = false;
                continue;
            };
            lines &= crate::flat::line_of(curve, *interval, tol).is_some();
            let p = u.start().point() - o;
            corners.push(Point2::new(p.dot(x), p.dot(y)));
        }
        let a = area(&corners);
        if best.as_ref().is_none_or(|(b, ..)| a.abs() > b.abs()) {
            best = Some((a, corners, lines));
        }
    }
    let (a, mut corners, lines) = best?;
    if !lines || corners.len() < 3 {
        return None;
    }
    if a < 0.0 {
        corners.reverse();
    }
    Some(corners)
}

/// The asks blended on the part with `fills` at `ends`, which stand clear of it, the fills cut
/// away again; `None` where a step gives nothing.
fn built(
    body: &Brep,
    asks: &[BlendAsk],
    ends: &[NarrowEnd],
    fills: &[Brep],
    opts: &BlendOptions,
    m: &mut Meter,
    cx: &mut Cx<'_>,
) -> Step<Blended> {
    let point = |end: &NarrowEnd| body.vertex(end.vertex).map(scx_brep::Vertex::point);
    let mut filled = body.clone();
    let mut before: Option<Changes> = None;
    for (fill, end) in fills.iter().zip(ends) {
        let Some(joined) = m.op(&filled, fill, BooleanOp::Union, cx)? else {
            return Ok(None);
        };
        let Some(at) = point(end) else {
            return Ok(None);
        };
        if sides_clear(fill, at, end, &joined.body, m, cx)? != Some(true) {
            return Ok(None);
        }
        before = Some(then(before, joined.changes, &joined.body));
        filled = joined.body;
    }
    // the asked edge and its faces run on into the fill as one
    let Some((merged, merges)) = splits_merged(filled, fills, m, cx)? else {
        return Ok(None);
    };
    let before = then(before, merges, &merged);
    let mut on_fill = Vec::new();
    for (v, q) in merged
        .vertices()
        .map(|v| (v.id(), v.point()))
        .collect::<Vec<_>>()
    {
        for fill in fills {
            if m.class(fill, q, cx)?.is_some_and(|c| c != OUTSIDE) {
                on_fill.push(v);
                break;
            }
        }
    }
    let Some((filled, joins)) = join_run_on(merged, &on_fill, cx) else {
        return Ok(None);
    };
    let before = before.then(joins, &filled, |o| o);
    if !run_on(body, &filled, asks, ends) {
        return Ok(None);
    }
    let blended = m.run(
        cx,
        |cx| crate::insert::blend_once(&filled, asks, opts, cx),
        |r| r.as_ref().map_or(0, |b| b.done.report.work),
    )?;
    let Blended {
        done,
        mut made,
        fills: mut corners,
    } = match blended {
        Ok(done) => done,
        // a stop, the budget's end or a defect is the answer
        Err(e) if stops(e.kind()) || e.kind() == ErrorKind::Defect => return Err(e),
        Err(_) => return Ok(None),
    };
    let mut changes = before.then(done.changes, &done.body, |o| o);
    let mut out = done.body;
    // each end face that comes back, with the face it was
    let mut back: Vec<(FaceId, FaceId)> = Vec::new();
    for (tool, end) in fills.iter().zip(ends) {
        let Some(cut) = m.op(&out, tool, BooleanOp::Subtract, cx)? else {
            return Ok(None);
        };
        crate::keep_features::carry_made(&mut made, &mut corners, &cut.changes, &cut.body);
        let old: Vec<FaceId> = tool
            .faces()
            .filter(|f| point(end).is_some_and(|at| lies_on(tool, f.id(), at, end.normal)))
            .map(scx_brep::Face::id)
            .collect();
        for (f, os) in &cut.changes.faces.created {
            let of_end = |o: &Origin| matches!(*o, Origin::Operand(k, Entity::Face(g)) if k == Operand::from_raw(1) && old.contains(&g));
            if os.iter().any(of_end) {
                back.push((*f, end.face));
            }
        }
        changes = changes.then(cut.changes, &cut.body, |o| o);
        out = cut.body;
    }
    if made.is_empty() {
        return Ok(None);
    }
    let mut changes = own(changes, &made);
    for (f, os) in &mut changes.faces.created {
        if let Some((_, was)) = back.iter().find(|(b, _)| b == f) {
            *os = Origins::new(vec![Origin::Face(*was)]);
        }
    }
    let report = Report::new(Vec::new(), Vec::new(), Vec::new(), m.used());
    Ok(Some(Blended::new(
        Done::new(out, changes, report),
        made,
        corners,
    )))
}

/// Whether nothing of the part stands against a side of `fill` in `joined`, the part with it: off
/// the plane of `end`'s face, through `at`, the corners in or on the fill are its own, all of them.
/// What stands against a side has a corner there, or parts or covers an edge of the fill.
fn sides_clear(
    fill: &Brep,
    at: Point3,
    end: &NarrowEnd,
    joined: &Brep,
    m: &mut Meter,
    cx: &mut Cx<'_>,
) -> Step<bool> {
    let tol = fill.resolution().approx().mm();
    let off = |b: &Brep| -> Vec<Point3> {
        b.vertices()
            .map(scx_brep::Vertex::point)
            .filter(|p| (*p - at).dot(end.normal).abs() > tol)
            .collect()
    };
    let held = |p: Point3, among: &[Point3]| among.iter().any(|q| p.distance(*q) <= tol);
    let (own, now) = (off(fill), off(joined));
    if !own.iter().all(|&p| held(p, &now)) {
        return Ok(Some(false));
    }
    for p in now {
        if !held(p, &own) && m.class(fill, p, cx)?.is_none_or(|c| c != OUTSIDE) {
            return Ok(Some(false));
        }
    }
    Ok(Some(true))
}

/// Whether every asked edge is still itself on `filled`, and each of `ends`' runs on past where
/// it ended: to the cap's plane, and not cut before it.
fn run_on(body: &Brep, filled: &Brep, asks: &[BlendAsk], ends: &[NarrowEnd]) -> bool {
    let kept = asks
        .iter()
        .flat_map(|a| &a.edges)
        .all(|&e| filled.edge(e).is_some());
    kept && ends.iter().all(|end| {
        let (Some(at), Some(e)) = (body.vertex(end.vertex), filled.edge(end.edge)) else {
            return false;
        };
        let along = |p: Point3| (p - at.point()).dot(end.out);
        let [a, b] = [e.start().point(), e.end().point()];
        let last = if along(a) > along(b) { a } else { b };
        let tol = filled.resolution().approx().mm();
        along(last) > tol
            && (last - end.cap.at).dot(end.cap.normal).abs() <= tol
            && edge_middle(filled, end.edge).is_some()
            && faces_at(filled, e.start().id()).len() >= 3
            && faces_at(filled, e.end().id()).len() >= 3
    })
}

/// Whether `face` of `tool` lies on the plane through `at` square to `n`.
fn lies_on(tool: &Brep, face: FaceId, at: Point3, n: Vec3) -> bool {
    let tol = tool.resolution().approx().mm();
    corners(tool, face)
        .iter()
        .all(|p| (*p - at).dot(n).abs() <= tol)
}

/// The corners of `face` of `body`.
fn corners(body: &Brep, face: FaceId) -> Vec<Point3> {
    body.face(face)
        .into_iter()
        .flat_map(scx_brep::Face::uses)
        .map(|u| u.start().point())
        .collect()
}

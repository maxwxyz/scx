// Written for solidcorex. Apache-2.0.
//! A blend wider than the bevel its edge ends on, asked with a corner the crease trim does not
//! cut (row `PF8811`): a corner of three blends, a setback, or a concave edge at the same vertex.
//!
//! The blend stops at the bevel's foot ([`crate::narrow_end`], rules 1 and 2). The crease trim
//! makes that cap for convex chains whose corners are turns of two or ends; the build with
//! every other corner cuts an edge's end on its end face's plane. So here the end face is
//! moved out to the cap: what the bevel took off the part between itself and the cap is filled
//! in ([`filling`]), all the asks are blended on that part as they would be on any other, and the
//! fill is cut away again, all but what stood in it before. The section the blend ends with then lies on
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
//! Every end so capped gets its fill before the one blend. Once the route is chosen, a step that
//! gives nothing is the blend's refusal ([`RollWhy::NarrowEnd`]), as it is where one of the
//! ends is not such a one. Corners taken apart into passes (Mixed ones) are not asked here: each pass is
//! read on its own.
//!
//! The end face goes with the fill and comes back with the cut: the new face is told as made
//! of the old one. Nothing here is sampled.

use scx_boolean::BooleanOp;
use scx_brep::op::{Cx, Done, Report, settle};
use scx_brep::{
    Brep, Changes, EdgeId, EdgeShape, Entity, FaceId, Operand, Origin, Origins, VertexId,
};
use scx_num::budget::Budget;
use scx_num::error::ErrorKind;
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
    let done = built(body, asks, &ends, opts, &mut meter, cx);
    budget.record(meter.used().saturating_sub(budget.used()));
    let (mut done, work) = match done? {
        Some(done) => (done, meter.used()),
        None => {
            return Err(InsertError::Unrolled {
                overflow: Box::new(first.overflow()),
                why: RollWhy::NarrowEnd { face: first.face },
            });
        }
    };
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

/// The asks blended on the part filled at `ends`, the fills cut away again; `None` where a step
/// gives nothing.
fn built(
    body: &Brep,
    asks: &[BlendAsk],
    ends: &[NarrowEnd],
    opts: &BlendOptions,
    m: &mut Meter,
    cx: &mut Cx<'_>,
) -> Step<Blended> {
    let mut filled = body.clone();
    let mut before: Option<Changes> = None;
    let mut fills = Vec::with_capacity(ends.len());
    let mut tools = Vec::with_capacity(ends.len());
    for end in ends {
        let Some(fill) = filling(body, end, m, cx)? else {
            return Ok(None);
        };
        let Some(joined) = m.op(&filled, &fill, BooleanOp::Union, cx)? else {
            return Ok(None);
        };
        // the fill less what stands in it already, to be cut away again
        let Some(tool) = m.op(&fill, body, BooleanOp::Subtract, cx)? else {
            return Ok(None);
        };
        before = Some(then(before, joined.changes, &joined.body));
        filled = joined.body;
        fills.push(fill);
        tools.push(tool.body);
    }
    // the asked edge and its faces run on into the fill as one
    let Some((merged, merges)) = splits_merged(filled, &fills, m, cx)? else {
        return Ok(None);
    };
    let before = then(before, merges, &merged);
    let mut on_fill = Vec::new();
    for (v, q) in merged
        .vertices()
        .map(|v| (v.id(), v.point()))
        .collect::<Vec<_>>()
    {
        for fill in &fills {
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
    for (tool, end) in tools.iter().zip(ends) {
        let Some(cut) = m.op(&out, tool, BooleanOp::Subtract, cx)? else {
            return Ok(None);
        };
        crate::keep_features::carry_made(&mut made, &mut corners, &cut.changes, &cut.body);
        let old: Vec<FaceId> = tool
            .faces()
            .filter(|f| lies_on(tool, f.id(), body, end))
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

/// Whether every asked edge is still itself on `filled`, and each of `ends`' runs on past where
/// it ended: no longer at the end's vertex, and not cut there.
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
        let deep = along(end.cap.at);
        let far = along(e.start().point()).max(along(e.end().point()));
        // it ends at the cap, on the cap's plane
        let tol = filled.resolution().approx().mm();
        deep > tol
            && far > tol
            && edge_middle(filled, end.edge).is_some()
            && faces_at(filled, e.start().id()).len() >= 3
            && faces_at(filled, e.end().id()).len() >= 3
    })
}

/// Whether `face` of `tool` lies on the plane of `end`'s face, facing into the part.
fn lies_on(tool: &Brep, face: FaceId, body: &Brep, end: &NarrowEnd) -> bool {
    let Some(at) = body.vertex(end.vertex).map(scx_brep::Vertex::point) else {
        return false;
    };
    let tol = tool.resolution().approx().mm();
    crate::runout::outward(tool, face).is_some_and(|n| n.dot(end.normal) < 0.0)
        && tool.face(face).is_some_and(|f| {
            f.loops()
                .flat_map(scx_brep::Loop::uses)
                .flat_map(|u| u.edge().ends())
                .filter_map(|v| tool.vertex(v))
                .all(|v| (v.point() - at).dot(end.normal).abs() <= tol)
        })
}

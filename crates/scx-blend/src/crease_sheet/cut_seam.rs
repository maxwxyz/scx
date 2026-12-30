// Written for solidcorex. Apache-2.0.
//! A blend whose end face cuts the section where its foot changes support (#2724).
//!
//! A foot that crosses a smooth edge changes support there: over the flat beside a round it is held
//! to the flat, over the round to the round. Where the chain ends on an end face, the section at
//! that change has a foot on either side of the end face's plane as soon as the edge between the two
//! faces is crossed beside the end: inside the body past the rim's own last section, or off the
//! body, on the edge's line run on, before it. The blend's two pieces then both reach the end face,
//! and the end face cuts their shared section between its feet. A blend that ends on one piece only
//! has the wrong support in the corner there.
//!
//! [`ends`] tells the case from the sections alone: the chain's end run is marched on past its
//! end face, its supports changed over each smooth seam and over the seam's line run on
//! ([`crate::trace::pieces`]), and a change whose feet the end face parts is one. The blend is then the
//! sheet of those pieces ([`sheet_of`]), run on past the end faces, cut by them and by the body's walls,
//! and sewn in. A concave chain's sheet stands outside the material: its end face grows by the flat
//! piece between the sheet's cut and the edges it had there ([`grown`]). Where the sheet is refused the blend is, by name: it is never built on one piece.

use std::sync::Arc;

use scx_brep::op::Cx;
use scx_brep::{Brep, Document, EdgeId, EdgeShape, FaceId, VertexId};
use scx_num::budget::Budget;
use scx_num::frame::Sense;
use scx_num::vector3d::Point3;

use super::{Inside, Lies, START, sheet_of, trimmed_in};
use crate::chain::Link;
use crate::crease_trim::{Creased, Cut, end_face_plane};
use crate::region_writer::{RegionEdge, RegionFace, RegionUse, open_face};
use crate::trace::{Chord, Run};
use crate::{BlendAsk, InsertError, Plan, Trace, TraceError};

/// How many times an end run is marched farther before its sections are taken not to pass the end
/// face.
const FARTHER: usize = 24;

/// How far, in sizes of the blend, a smooth edge's end on the end face may stand from the chain's end
/// for its line to be crossed there.
const NEAR: f64 = 8.0;

/// One end of a chain on a flat end face.
struct End<'a> {
    link: &'a Link,
    run: &'a Run,
    /// Whether the chain's end is the top end of the run's parameters.
    top: bool,
    vertex: VertexId,
    face: FaceId,
    cut: Cut,
}

/// The two ends of `planned`'s open chain, each on one flat end face; `None` for one that is not.
fn ends<'a>(
    body: &Brep,
    planned: &'a crate::plan::Planned,
    trace: &'a Trace,
) -> [Option<End<'a>>; 2] {
    let links = planned.chain().links();
    let mut faces: Vec<FaceId> = Vec::new();
    for r in trace.runs() {
        faces.extend(r.pieces().faces(body));
        faces.extend(r.faces());
    }
    [true, false].map(|start| {
        if planned.chain().is_closed() {
            return None;
        }
        let link = if start { links.first() } else { links.last() }?;
        let run = trace
            .runs()
            .iter()
            .find(|r| link.pieces().same(r.pieces()))?;
        let edge = body.edge(link.lead())?;
        let EdgeShape::Curve { curve, interval } = edge.shape() else {
            return None;
        };
        let [a, b] = edge.ends();
        let first = start == link.is_forward();
        let vertex = if first { a } else { b };
        let keep = curve.point(interval.mid());
        let (face, cut) = end_face_plane(body, vertex, &faces, keep)?;
        Some(End {
            link,
            run,
            top: !first,
            vertex,
            face,
            cut,
        })
    })
}

/// Whether a smooth edge of a face the end's run lies on ends on the end face near the chain's end,
/// where the foot could cross its line.
// perf: the end is marched only beside such an edge
fn beside_a_seam(
    body: &Brep,
    end: &End<'_>,
    planned: &crate::plan::Planned,
    budget: &mut Budget,
    cx: &Cx<'_>,
) -> Result<bool, InsertError> {
    let size = end.run.blend().size().length().mm();
    let Some(at) = body.vertex(end.vertex).map(scx_brep::Vertex::point) else {
        return Ok(false);
    };
    let on_end = |e: EdgeId| {
        body.edge(e).is_some_and(|x| {
            x.ends().into_iter().any(|v| {
                body.vertex(v).is_some_and(|v| {
                    v.point().distance(at) <= NEAR * size
                        && v.edges().any(|y| y.fins().any(|f| f.face == end.face))
                })
            })
        })
    };
    let faces: Vec<FaceId> = (end.run.pieces().faces(body))
        .chain(end.run.faces())
        .chain(planned.rolled().iter().flat_map(Run::faces))
        .collect();
    let mut read: Vec<EdgeId> = Vec::new();
    for f in faces {
        for lp in body.face(f).into_iter().flat_map(scx_brep::Face::loops) {
            for u in lp.uses() {
                let e = u.record().edge;
                if read.contains(&e) || end.run.covers(e) || !on_end(e) {
                    continue;
                }
                read.push(e);
                match crate::sides(body, e, size, budget, cx.stop) {
                    Err(TraceError::Smooth { .. }) => return Ok(true),
                    Err(TraceError::Exhausted(x)) => return Err(InsertError::Exhausted(x)),
                    Err(TraceError::Stopped) => return Err(InsertError::Stopped),
                    _ => {}
                }
            }
        }
    }
    Ok(false)
}

/// An end run marched on past its end face.
struct Past {
    /// The parameter it is marched to, where its whole section is past the end face.
    to: f64,
    /// Whether the end face parts the feet of a section where the support changes.
    parted: bool,
}

/// `end`'s run marched on until its section is past the end face; `None` where a station does not
/// solve or the section does not pass it.
fn past(
    body: &Brep,
    end: &End<'_>,
    budget: &mut Budget,
    cx: &Cx<'_>,
) -> Result<Option<Past>, InsertError> {
    let tol = cx.doc.resolution().approx().mm();
    let zone = cx.doc.resolution().zone().mm();
    let told = |e: TraceError| match e {
        TraceError::Exhausted(x) => Err(InsertError::Exhausted(x)),
        TraceError::Stopped => Err(InsertError::Stopped),
        _ => Ok(None),
    };
    let mut over = match crate::trace::station_reach(body, end.run) {
        Ok(o) => o,
        Err(e) => return told(e),
    };
    // how far inside the end face each foot is
    let inside = |c: &Chord| c.feet.map(|q| (q - end.cut.at).dot(end.cut.normal));
    let most = |c: &Chord| {
        let [a, b] = inside(c);
        a.max(b)
    };
    let step = (over[1] - over[0]) / START as f64;
    let beyond = 0.05 * end.run.blend().size().length().mm();
    // the march before, once its section was past the end face: how far past, and what it told
    let mut held: Option<(f64, Past)> = None;
    for _ in 0..FARTHER {
        cx.stop.check()?;
        let [lo, hi] = over;
        let ts: Vec<f64> = (0..=START)
            .map(|i| lo + (hi - lo) * (i as f64) / (START as f64))
            .collect();
        let (at, seams) =
            match crate::trace::chords_and_seams(body, end.run, &ts, tol, budget, cx.stop) {
                Ok(x) => x,
                Err(e) => return told(e),
            };
        let (last, before) = if end.top {
            (at.last(), at.len().checked_sub(2).and_then(|i| at.get(i)))
        } else {
            (at.first(), at.get(1))
        };
        let (Some(last), Some(before)) = (last, before) else {
            return Ok(None);
        };
        let by = most(last);
        // the edge turns back to the end face: no section stands farther past it than the last one
        if let Some((was, out)) = held.take()
            && was <= by
        {
            return Ok(Some(out));
        }
        let left = by + beyond;

        if by < 0.0 {
            let parted = seams.iter().any(|(_, c)| {
                let [a, b] = inside(c);
                a.min(b) <= zone && a.max(b) > zone
            });
            let to = if end.top { hi } else { lo };
            let out = Past { to, parted };
            if left <= 0.0 {
                return Ok(Some(out));
            }
            held = Some((by, out));
        }
        let rate = (most(before) - most(last)) / ((hi - lo) / START as f64);
        let on = if rate > 0.0 {
            (1.2 * left / rate).clamp(0.05 * step, 2.0 * step)
        } else {
            step
        };
        if end.top {
            over[1] += on;
        } else {
            over[0] -= on;
        }
    }
    Ok(None)
}

/// One edge of a flat piece: the edge as the piece writes it, and its two ends.
type Side = (RegionEdge, [Point3; 2]);

/// The flat pieces the end faces `ends` grow by beside a concave chain's sheet, each with its end
/// face: between the sheet's cut on the end face's plane (`inside`'s edges past it) and the edges of
/// the end face that `open`, the body less what the sheet stands on, leaves free. `None` where they
/// do not close to loops of one end face each.
pub(super) fn grown(
    inside: &Inside,
    open: &Brep,
    ends: &[FaceId],
    doc: Document,
) -> Option<Vec<(Brep, FaceId)>> {
    let side = |e: scx_brep::Edge<'_>| -> Option<Side> {
        let EdgeShape::Curve { curve, interval } = e.shape() else {
            return None;
        };
        let at = [interval.min(), interval.max()].map(|t| curve.point(t));
        let edge = RegionEdge {
            curve: curve.clone(),
            over: *interval,
            ends: [0, 1],
            accuracy: e.accuracy().map(|r| Arc::new(*r)),
        };
        Some((edge, at))
    };
    let mut left: Vec<(Side, Option<FaceId>)> = Vec::new();
    for (e, lies) in inside.on() {
        if matches!(lies, Lies::Past(_)) {
            left.push((side(inside.body().edge(*e)?)?, None));
        }
    }
    for e in open.edges() {
        let mut fins = e.fins();
        if let (Some(fin), None) = (fins.next(), fins.next())
            && ends.contains(&fin.face)
        {
            left.push((side(e)?, Some(fin.face)));
        }
    }
    let near = doc.resolution().zone().mm();
    let mut out = Vec::new();
    while let Some(((first, [from, mut to]), mut face)) = left.pop() {
        // round the loop, each side from the last one's end
        let mut points = vec![from, to];
        let mut edges = vec![first];
        let mut uses = vec![forward(0)];
        while to.distance(from) > near {
            let next = left
                .iter()
                .position(|((_, at), _)| at.iter().any(|p| p.distance(to) <= near))?;
            let ((mut edge, [a, b]), of) = left.swap_remove(next);
            let turned = a.distance(to) > near;
            to = if turned { a } else { b };
            let here = points.len() - 1;
            let there = if to.distance(from) <= near {
                0
            } else {
                points.push(to);
                here + 1
            };
            edge.ends = if turned { [there, here] } else { [here, there] };
            uses.push(RegionUse {
                sense: if turned {
                    Sense::Reversed
                } else {
                    Sense::Forward
                },
                ..forward(edges.len())
            });
            edges.push(edge);
            if of.is_some() && face.is_some() && of != face {
                return None;
            }
            face = face.or(of);
        }
        let g = face?;
        let surface = open.face(g)?.surface().clone();
        let (piece, _) = open_face(&points, edges, RegionFace { surface, uses }, doc).ok()?;
        out.push((piece, g));
    }
    Some(out)
}

/// A use of the edge `edge` as it runs, its pcurve left to the writer.
const fn forward(edge: usize) -> RegionUse {
    RegionUse {
        edge,
        sense: Sense::Forward,
        pcurve: None,
        bound: None,
    }
}

/// `body` with `plan`'s one chain built as the sheet of its pieces, where an end face cuts the
/// section its foot changes support at; `None` where none does.
///
/// # Errors
///
/// [`InsertError::Unrolled`] where the sheet is refused; a spent budget or a stop.
pub(crate) fn cut_seam(
    body: &Brep,
    plan: &Plan,
    asks: &[BlendAsk],
    budget: &mut Budget,
    cx: &mut Cx<'_>,
) -> Result<Option<Creased>, InsertError> {
    let mut parted = None;
    for planned in plan.chains() {
        let Some(trace) = planned.trace() else {
            continue;
        };
        for end in ends(body, planned, trace).iter().flatten() {
            let near = beside_a_seam(body, end, planned, budget, cx)?;

            if near && past(body, end, budget, cx)?.is_some_and(|p| p.parted) {
                parted = Some((end.run.lead(), end.face));
            }
        }
    }
    let Some((edge, face)) = parted else {
        return Ok(None);
    };
    let refused = InsertError::Unrolled {
        overflow: Box::new(crate::Overflow::Off {
            chain: 0,
            edge,
            face,
        }),
        why: crate::RollWhy::RunsOff {
            face,
            at: None,
            onto: None,
        },
    };
    let tolerance = cx.doc.resolution().approx();
    let reads = plan.reads(cx.settings.proofs);
    let Some(rolled) = super::planned_past(body, asks, reads, tolerance, budget, cx)? else {
        return Err(refused);
    };
    let [planned] = rolled.chains() else {
        return Err(refused);
    };
    let Some(trace) = planned.trace() else {
        return Err(refused);
    };
    let mut to = [None; 2];
    for (slot, end) in to.iter_mut().zip(ends(body, planned, trace)) {
        let Some(end) = end else { continue };
        *slot = past(body, &end, budget, cx)?.map(|p| p.to);
    }

    let Some(sheet) = sheet_of(body, &rolled, to, budget, cx)? else {
        return Err(refused);
    };
    trimmed_in(body, &sheet, cx)?.map(Some).ok_or(refused)
}

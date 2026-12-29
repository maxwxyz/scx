// Written for solidcorex. Apache-2.0.
//! An open round whose rail leaves across the next edge of its face (#2399). The
//! end plane and the wall beyond the corner cut the sheet together. Neither rail
//! need reach the last section that still has some of its arc in the body.

use scx_brep::{Brep, Edge, EdgeId, EdgeShape, FaceId};
use scx_curve::Curve;
use scx_num::budget::{Budget, Exhausted, Stop};
use scx_surface::Surface;
use scx_surface::blend::{Section, Size};

use crate::trace::room::EndCut;
use crate::{Bend, InsertError, Leave, Overflow, Plan, Run, TraceError};

/// The two faces meeting at the corner the rail passed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Across {
    pub(super) plane: FaceId,
    pub(super) wall: FaceId,
}

impl Across {
    /// The split parts the two cuts at their crossing. Locate each remaining
    /// stretch by its middle, as for a rail. The imprint then checks the curve
    /// against that face and the stitch has to match its entire length.
    pub(super) fn holds(
        self,
        body: &Brep,
        g: FaceId,
        edge: Edge<'_>,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Result<bool, InsertError> {
        if g != self.plane && g != self.wall {
            return Ok(false);
        }
        let Some(mid) = edge.middle() else {
            return Ok(false);
        };
        match scx_bodyq::point_on_face(body, g, mid, body.resolution().zone(), budget, stop) {
            Ok(foot) => Ok(foot.is_some()),
            Err(scx_bodyq::BodyqError::Exhausted { limit }) => Err(Exhausted { limit }.into()),
            Err(scx_bodyq::BodyqError::Cancelled) => Err(InsertError::Stopped),
            Err(_) => Ok(false),
        }
    }
}

/// A rail of the plane/cone intersection crossed the next sharp edge bordering
/// the end plane. The straight generator of a cone has its own trim.
pub(super) fn across(body: &Brep, edge: EdgeId, leave: &Leave) -> Option<Across> {
    let edge = body.edge(edge)?;
    if leave.smooth()
        || leave.contact().is_some()
        || !matches!(
            edge.shape(),
            EdgeShape::Curve {
                curve: Curve::Hyperbola(_),
                ..
            }
        )
    {
        return None;
    }
    let mut fins = edge.fins();
    let faces = [fins.next()?.face, fins.next()?.face];
    let [a, b] = faces;
    if !matches!(
        (body.face(a)?.surface(), body.face(b)?.surface()),
        (Surface::Plane(_), Surface::Cone(_)) | (Surface::Cone(_), Surface::Plane(_))
    ) {
        return None;
    }
    let v = *edge.ends().get(leave.end())?;
    let plane = crate::crease_trim::end_face(body, v, &faces)?;
    let wall = leave.onto();
    if !matches!(body.face(plane)?.surface(), Surface::Plane(_))
        || !matches!(
            body.face(wall)?.surface(),
            Surface::Plane(_) | Surface::Cylinder(_)
        )
    {
        return None;
    }
    let crossed = body.edge(leave.edge())?;
    if crossed.ends().contains(&v) || wall == plane {
        return None;
    }
    // The edge from the picked vertex to the corner is on the end plane and
    // on the support that lost the rail.
    let support = crossed.fins().find(|f| faces.contains(&f.face))?.face;
    body.vertex(v)?
        .edges()
        .any(|e| {
            e.ends().iter().any(|w| crossed.ends().contains(w))
                && e.fins().any(|f| f.face == plane)
                && e.fins().any(|f| f.face == support)
        })
        .then_some(Across { plane, wall })
}

/// One constant-radius round, with its own supports throughout and one leave.
pub(super) fn at_end(body: &Brep, plan: &Plan, run: &Run) -> Option<(Across, usize, EndCut)> {
    let [one] = plan.chains() else { return None };
    let [Overflow::Leaves { leave, .. }] = plan.overflows() else {
        return None;
    };
    if one.bend() != Bend::Convex
        || one.chain().is_closed()
        || one.chain().links().len() != 1
        || run.blend().section() != Section::Circle
        || !matches!(run.blend().size(), Size::Constant(_))
    {
        return None;
    }
    let across = across(body, run.lead(), leave)?;
    let Surface::Plane(p) = body.face(across.plane)?.surface() else {
        return None;
    };
    let cut = EndCut::new(
        core::slice::from_ref(p.frame()),
        body.edge(run.lead())?.middle()?,
    )?;
    Some((across, leave.end(), cut))
}

/// Carry the net on over the trace's own spans, marching on as for an open
/// end if necessary. Stop at the first span whose far arc clears the plane.
/// This sizes the net only. The split still has to cut away its end section.
pub(super) fn run_on(
    body: &Brep,
    run: &Run,
    (end, cut): (usize, &EndCut),
    piece: &mut super::Piece,
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Option<Run>, InsertError> {
    let Some(to) = piece.over.get_mut(end) else {
        return Ok(None);
    };
    let mut reached = |r: &Run, budget: &mut Budget| -> Result<bool, InsertError> {
        let mut spans = r.spans().iter();
        let lower = end == 0;
        while let Some(span) = if lower {
            spans.next_back()
        } else {
            spans.next()
        } {
            stop.check()?;
            let [a, b] = span.t();
            let t = if lower { a } else { b };
            if (lower && t >= *to) || (!lower && t <= *to) {
                continue;
            }
            budget.charge(1)?;
            let seeds = r.blend().supports().each_ref().map(|s| s.rail().point(t));
            let Ok(st) = r.blend().station_from(t, seeds) else {
                continue;
            };
            *to = t;
            if cut.arc_past(st.centre(), st.feet()) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if reached(run, budget)? {
        return Ok(None);
    }
    let on = match crate::trace::past_end(body, [run, run], end, Some(cut), tol, budget, stop) {
        Ok(Some(on)) => on,
        Err(TraceError::Exhausted(x)) => return Err(x.into()),
        Err(TraceError::Stopped) => return Err(InsertError::Stopped),
        Ok(None) | Err(_) => return Ok(None),
    };
    reached(&on, budget)?;
    piece.blend = on.blend().clone();
    Ok(Some(on))
}

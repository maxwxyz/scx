// Written for solidcorex. Apache-2.0.
//! A straight edge on a wall that ends in a round (#3696). Where the edge leans towards
//! that round, a section can have its foot on the wall still below the top and the other
//! one already above it. Find the crossing on the wall itself: the plane of the top must
//! cut *both* pieces of the sheet, even when the sharp edge stops short of the crossing.

use scx_brep::op::Cx;
use scx_brep::{Brep, EdgeShape, FaceId};
use scx_curve::Curve;
use scx_num::budget::Budget;
use scx_num::vector3d::Vec3;
use scx_surface::Surface;
use scx_surface::blend::Section;

use super::{Creased, EndBy, Share, step};
use crate::crease_trim::{Cut, end_face_plane};
use crate::{Bend, BlendAsk, Chamfer, InsertError, Plan, Size, TraceError};

/// A rail that leaves the wall for a cylinder, and the two intervals in spine parameter.
/// Each runs past its end plane so the plane cuts it, as for the marched sheet.
struct Change {
    ends: [(FaceId, Cut); 2],
    first: bool,
    onto: FaceId,
    flat: [f64; 2],
    round: [f64; 2],
}

/// Take only a single convex line between square planes and a cylinder standing
/// square to the end face. Nothing changes when the whole joining section
/// lies inside the body (the usual roll-on).
fn change(
    body: &Brep,
    run: &crate::Run,
    r: f64,
    budget: &mut Budget,
    cx: &Cx<'_>,
) -> Result<Option<Change>, InsertError> {
    let own = run.blend();
    let [s0, s1] = own.supports();
    let (Surface::Plane(p0), Surface::Plane(p1)) = (s0.surface(), s1.surface()) else {
        return Ok(None);
    };
    let n0 = Vec3::from(p0.frame().z()) * s0.side().sign();
    let n1 = Vec3::from(p1.frame().z()) * s1.side().sign();
    let tol = cx.doc.resolution().approx().mm();
    let Some(edge) = body.edge(run.lead()) else {
        return Ok(None);
    };
    let EdgeShape::Curve {
        curve: Curve::Line(_),
        interval,
    } = edge.shape()
    else {
        return Ok(None);
    };
    let (a, b) = (interval.min(), interval.max());
    let mid = own.spine().point(a.midpoint(b));
    let rate = (own.spine().point(b) - own.spine().point(a)) / (b - a);
    let [start, end] = edge.ends();
    let [f0, f1] = run.faces();
    let square = |dot: f64| dot.abs() * r <= tol;
    if !square(n0.dot(n1))
        || run.past() != [false; 2]
        || run
            .faces()
            .iter()
            .any(|f| !edge.fins().any(|fin| fin.face == *f))
    {
        return Ok(None);
    }
    // The middle of a piece on the cylinder can already lie beyond the top.
    // The edge midpoint lies between the two parallel end planes in either order.
    step(budget, cx.stop)?;
    let Some(low) = end_face_plane(body, start, &run.faces(), mid) else {
        return Ok(None);
    };
    step(budget, cx.stop)?;
    let Some(high) = end_face_plane(body, end, &run.faces(), mid) else {
        return Ok(None);
    };
    if (low.1.normal + high.1.normal).length() * r > tol {
        return Ok(None);
    }
    for (last, (top, cut), t) in [(true, high, b), (false, low, a)] {
        let at = own.spine().point(t);
        let up = -cut.normal;
        let rise = rate.dot(up);
        for (first, face, n, v) in [(true, f0, n0, n1), (false, f1, n1, n0)] {
            // n points into the wall, v into the inclined plane. The foot on the wall
            // trails its partner by -r (v . up) in height.
            if !square(n.dot(up)) || -v.dot(up) * r <= tol {
                continue;
            }
            let across = v - up * v.dot(up);
            let Some(wall) = body.face(face) else {
                continue;
            };
            for x in wall
                .loops()
                .flat_map(|lp| lp.uses().map(|u| u.record().edge))
            {
                step(budget, cx.stop)?;
                let Some(e) = body.edge(x) else { continue };
                if !matches!(
                    e.shape(),
                    EdgeShape::Curve {
                        curve: Curve::Line(_),
                        ..
                    }
                ) {
                    continue;
                }
                let Some(onto) = e.fins().map(|f| f.face).find(|g| *g != face) else {
                    continue;
                };
                let Some(Surface::Cylinder(cy)) = body.face(onto).map(scx_brep::Face::surface)
                else {
                    continue;
                };
                let ends = [e.start().point(), e.end().point()];
                if ![e.start(), e.end()]
                    .iter()
                    .any(|v| v.edges().any(|e| e.fins().any(|fin| fin.face == top)))
                {
                    continue;
                }

                if !crate::crease::tangent_along(cy, ends, n, tol) {
                    continue;
                }
                let [z0, z1] = ends.map(|p| (at - p).dot(up));
                if z0.min(z1).abs() > tol || (ends[0] - ends[1]).cross(up).length() > tol {
                    continue;
                }
                // On the flat the contact line is just the edge displaced by r v.
                // Its crossing with the seam lies h below the top. No test against
                // the edge interval here: t + dt may be past the vertex.
                let foot = at + v * r;
                let drift = rate.dot(across);
                if drift == 0.0 || rise == 0.0 {
                    continue;
                }
                let dt = (ends[0] - foot).dot(across) / drift;
                let h = -(v * r + rate * dt).dot(up);
                // Treat the partner as on the plane within the section tolerance.
                // Past it the ordinary uncut section fits and keeps its own route.
                let on = cx.doc.resolution().xsect().mm();
                if !(h > tol && h < z0.max(z1) - tol && dt * rise >= -on) {
                    continue;
                }
                let cross = t + dt;
                // Run the tool clear of the cut by the tangent length for a zone of sag.
                let extra = (2.0 * r * cx.doc.resolution().zone().mm())
                    .sqrt()
                    .min(r / 2.0);
                let past = cross + (h + extra) / rise;
                let (flat, round) = if last {
                    ([a - r / rise, cross], [cross, past])
                } else {
                    ([cross, b - r / rise], [past, cross])
                };
                return Ok(Some(Change {
                    ends: [low, high],
                    first,
                    onto,
                    flat,
                    round,
                }));
            }
        }
    }
    Ok(None)
}

/// Trim both pieces together where the top cuts through their common section. Once
/// the crossing is known, keeping just the flat piece would leave a different solid.
// perf: #3696: the ends of a straight right angle, and one unit per edge of the
// wall at an oblique end. Only a crossing within the cut needs a sheet.
pub(crate) fn at_top(
    body: &Brep,
    plan: &Plan,
    asks: &[BlendAsk],
    budget: &mut Budget,
    cx: &mut Cx<'_>,
) -> Result<Option<Creased>, InsertError> {
    let [planned] = plan.chains() else {
        return Ok(None);
    };
    let Some(ask) = asks.get(planned.ask()) else {
        return Ok(None);
    };
    let (Size::Chamfer(Chamfer::Equal(d)), Section::Chord) = (&ask.size, ask.section) else {
        return Ok(None);
    };
    let [link] = planned.chain().links() else {
        return Ok(None);
    };
    if planned.bend() != Bend::Convex || link.one().is_err() {
        return Ok(None);
    }
    let Some(trace) = planned.trace() else {
        return Ok(None);
    };
    let [run] = trace.runs() else { return Ok(None) };
    let Some(c) = change(body, run, d.mm(), budget, cx)? else {
        return Ok(None);
    };
    let [f0, f1] = run.faces();
    let face = if c.first { f0 } else { f1 };
    let refused = || InsertError::Unrolled {
        overflow: Box::new(crate::Overflow::Off {
            chain: 0,
            edge: run.lead(),
            face,
        }),
        why: crate::RollWhy::RunsOff {
            face,
            at: None,
            onto: Some(c.onto),
        },
    };
    let tol = cx.doc.resolution().approx().mm();
    let pieces = match crate::trace::at_cut(
        body,
        run,
        (c.first, c.onto),
        (c.flat, c.round),
        tol,
        budget,
        cx.stop,
    ) {
        Ok(Some(p)) => p,
        Err(TraceError::Exhausted(e)) => return Err(InsertError::Exhausted(e)),
        Err(TraceError::Stopped) => return Err(InsertError::Stopped),
        Ok(None) | Err(_) => return Err(refused()),
    };
    let mut placed = Vec::with_capacity(2);
    for p in pieces {
        let one = super::place(&p, run, link.is_forward(), tol, budget, cx)?.ok_or_else(refused)?;
        placed.push(one.forward(None, tol));
    }
    if !link.is_forward() {
        placed.reverse();
    }
    let mut sheet =
        super::written(placed, Bend::Convex, false, tol, budget, cx)?.ok_or_else(refused)?;
    for (g, cut) in c.ends {
        sheet.ends.push((EndBy::InFace(g), cut));
    }
    super::trimmed_in(body, &sheet, (Share::One, budget), cx)?
        .map(Some)
        .ok_or_else(refused)
}

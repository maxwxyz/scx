// Written for solidcorex. Apache-2.0.
//! Asked edges that are NURBS curves slowing to a stop at an end, written before the blend as
//! the same curve by an even parameter: a straight one as its line (row `PF1211`), one along a
//! circle as its arc and one run by the square of the way from the end as the curve it runs
//! along (row `PF9133`).
//!
//! **What.** A NURBS edge whose first or last control point is repeated has no first
//! derivative at that end (`C'(t) = 0`): it runs on along its curve, but only its second
//! derivative says where. The blend's spine is the edge by its own parameter, and both the
//! station's plane row `(v - C).C'` and the march's steps in `t` degenerate there: the plane
//! row loses its rank, the box test over a span reaching the end sees `C'` run from zero to
//! its full length and contracts only on spans far shorter than their distance from the end,
//! and past the end the end piece's polynomial turns back along the edge (`C(t0 - h) =
//! C(t0 + h)` for a doubled point), so the blend cannot run on to an end face that leans out,
//! and whether it reaches one square to the edge is the sign of a rounding. The pin's blend
//! reads the limiting direction there (SMLib's `Evaluate` with nonzero tangents) and samples
//! its march.
//!
//! **How.** The spine is reparametrised up front, and its pcurves
//! on its faces are written again exact; nothing else of the body changes, and every id is kept.
//! The decision reads the edge alone.
//! - A straight edge (its first derivative at an end of its interval exactly zero, its control
//!   points on the line through its ends and running along it one way, [`Curve::line_within`]
//!   at no distance, positive weights) is the segment between its ends, point for point. It is
//!   written as the degree 1 NURBS line through them, which [`Curve::as_line`] reads as a line
//!   by that parameter.
//! - An edge that runs along a circle's arc, at whatever pace, is written as that arc
//!   ([`Curve::runs_along_arc`]), by its angle. Beside a face that is a net, whose exact pcurve
//!   must be a NURBS curve, it is `Q` as below, else the arc's NURBS form.
//! - Any other edge `C(t) = Q(u^2)`, `u` the share of the way from an end, is written as `Q`, of half
//!   the degree ([`NurbsCurve::run_by_square`]): the same points in the same order, with a speed
//!   at the end, going on past it as the curve does. The two are proved within the scaled zero
//!   (the pin's measure of two equal curves) of each other, as an arc is, so the roundings of
//!   the control points decide nothing.
//!
//! **When not.** Another curved edge with no speed at an end is blended by its own parameter
//! ([`scx_surface::blend::Lead`], row `PF1246`). So is an edge whose new pcurves the exact writer
//! cannot give on one of its faces. Nothing else falls back.

use std::collections::BTreeSet;
use std::sync::Arc;

use scx_brep::{Brep, Document, EdgeId, EdgeShape, FaceId};
use scx_curve::Curve;
use scx_num::extent1d::Extent1d;
use scx_num::tol::scaled_zero;
use scx_num::vector3d::Vec3;
use scx_nurbs::proportion::CurveEnd;
use scx_nurbs::{Approach, KnotVector, NurbsCurve};
use scx_surface::Surface;

use crate::insert::InsertError;
use crate::plan::BlendAsk;
use crate::pole_fault::unfinished;

/// The curve `edge` runs along with a speed at its ends, with its interval, where the edge is a
/// NURBS curve written with none at one ([module](self)), and its faces; `None` for any other
/// edge.
fn even(body: &Brep, edge: EdgeId) -> Option<(EdgeShape, Vec<FaceId>)> {
    let e = body.edge(edge)?;
    let EdgeShape::Curve { curve, interval } = e.shape() else {
        return None;
    };
    let Curve::Nurbs(n) = curve else {
        return None;
    };
    let faces: Vec<FaceId> = body
        .faces()
        .filter(|f| {
            f.record()
                .loops
                .iter()
                .any(|l| l.uses.iter().any(|u| u.edge == edge))
        })
        .map(scx_brep::Face::id)
        .collect();
    let net = faces
        .iter()
        .filter_map(|&f| body.face(f))
        .any(|f| matches!(f.surface(), Surface::Nurbs(_)));
    let nurbs = |c: NurbsCurve<3>| EdgeShape::Curve {
        curve: Curve::Nurbs(Arc::new(c)),
        interval: *interval,
    };
    let arc = || even_arc(curve, *interval, net);
    let half = || even_curve(n, *interval).map(nurbs);
    // the arc's NURBS form breaks at the circle's quarters, a hair from the end of an edge a hair
    // longer: beside a net the curve of one piece is first
    let even = even_line(curve, *interval).map(nurbs).or_else(|| {
        if net {
            half().or_else(arc)
        } else {
            arc().or_else(half)
        }
    })?;
    Some((even, faces))
}

/// The degree 1 NURBS line `curve` is over `interval`, where it is straight and has no first
/// derivative at an end of it.
fn even_line(curve: &Curve, interval: Extent1d) -> Option<NurbsCurve<3>> {
    let [ta, tb] = [interval.min(), interval.max()];
    let still = |t: f64, side| curve.jet::<1>(t, side).d[0] == Vec3::ZERO;
    if !(still(ta, Approach::Above) || still(tb, Approach::Below)) {
        return None;
    }
    curve.line_within(interval, 0.0)?;
    let ends = [curve.point(ta), curve.point(tb)].map(|p| [p.x, p.y, p.z]);
    let knots = KnotVector::new(1, vec![ta, ta, tb, tb]).ok()?;
    NurbsCurve::new(knots, ends.to_vec(), None).ok()
}

/// The circle's arc `curve` runs along over `interval`, to the scaled zero of its points, where it
/// has no speed at an end of it: none that would take it past the scaled zero over the whole
/// interval. Written as its NURBS form beside a `net`, whose exact pcurve of it is a NURBS curve.
fn even_arc(curve: &Curve, interval: Extent1d, net: bool) -> Option<EdgeShape> {
    let [ta, tb] = [interval.min(), interval.max()];
    let far = [ta, tb].map(|t| {
        let p = curve.point(t);
        p.x.abs().max(p.y.abs()).max(p.z.abs())
    });
    let within = scaled_zero(far);
    let still = |t: f64, side| curve.jet::<1>(t, side).d[0].length() * interval.length() <= within;
    if !(still(ta, Approach::Above) || still(tb, Approach::Below)) {
        return None;
    }
    let (circle, interval, _) = curve.runs_along_arc(interval, within)?;
    let arc = Curve::Circle(circle);
    let curve = if net {
        Curve::Nurbs(Arc::new(arc.nurbs_over(interval).ok()?))
    } else {
        arc
    };
    Some(EdgeShape::Curve { curve, interval })
}

/// The curve `n` runs along over `interval`, where it runs by the square of the way from an end
/// of it, to the scaled zero of its points; halved again where that one does too.
fn even_curve(n: &NurbsCurve<3>, interval: Extent1d) -> Option<NurbsCurve<3>> {
    if n.degree() < 4 {
        return None;
    }
    let own = n.trimmed(interval).ok()?;
    let far = own
        .points()
        .iter()
        .flatten()
        .fold(0.0_f64, |m, x| m.max(x.abs()));
    let within = scaled_zero([far]);
    let halved = |c: &NurbsCurve<3>| {
        [CurveEnd::Start, CurveEnd::End]
            .into_iter()
            .find_map(|end| c.run_by_square(end, within))
            .map(|(even, _)| even)
    };
    let mut out = halved(&own)?;
    while let Some(next) = halved(&out) {
        out = next;
    }
    Some(out)
}

/// `body` with each asked edge that is a NURBS curve with no speed at an end written by an even
/// parameter, and its faces' pcurves of it written again exact ([module](self)). `None` where no
/// asked edge is one, or where an exact pcurve of the new curve is refused on one of its faces
/// (the body is then blended as given).
///
/// # Errors
///
/// [`InsertError::Finish`] where the draft does not finish.
pub(crate) fn straightened(
    body: &Brep,
    asks: &[BlendAsk],
    doc: Document,
) -> Result<Option<Brep>, InsertError> {
    let picks: BTreeSet<EdgeId> = asks.iter().flat_map(|a| a.edges.iter().copied()).collect();
    let lines: Vec<(EdgeId, EdgeShape, Vec<FaceId>)> = picks
        .into_iter()
        .filter_map(|e| even(body, e).map(|(c, f)| (e, c, f)))
        .collect();
    if lines.is_empty() {
        return Ok(None);
    }
    let faces: BTreeSet<FaceId> = lines
        .iter()
        .flat_map(|(_, _, f)| f.iter().copied())
        .collect();
    let mut draft = body.edit();
    // each face's other uses as they are, resolved before the edges change
    let Some(mut kept) = faces
        .iter()
        .map(|&f| draft.kept_uses(f, &doc).map(|k| (f, k)))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    for (e, line, _) in &lines {
        let Some(geom) = draft.edge_mut(*e) else {
            return Ok(None);
        };
        geom.shape = line.clone();
    }
    for (f, k) in &mut kept {
        for (e, _, _) in &lines {
            drop(k.take(*e));
        }
        let Some(view) = draft.face(*f) else {
            return Ok(None);
        };
        let surface = view.surface().clone();
        let loops: Vec<Vec<_>> = view
            .record()
            .loops
            .iter()
            .map(|l| l.uses.iter().map(|u| (u.edge, u.sense)).collect())
            .collect();
        // the exact writer's refusal leaves the body as given (module docs)
        let Ok(written) = draft.exact_loops_kept(&surface, &loops, &doc, k) else {
            return Ok(None);
        };
        let edited = draft.edit_face(*f, |rec| {
            for (l, w) in rec.loops.iter_mut().zip(written) {
                for (u, w) in l.uses.iter_mut().zip(w.uses) {
                    u.geom = w.geom;
                    u.bound = w.bound;
                }
            }
        });
        if edited.is_none() {
            return Ok(None);
        }
    }
    let (straight, _) = draft.finish(&doc).map_err(unfinished(doc.resolution()))?;
    Ok(Some(straight))
}

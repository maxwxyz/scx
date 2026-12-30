// Written for solidcorex. Apache-2.0.
//! The two bands between the circles a cone and a ball centred on its axis cross in (PF4383:
//! the pin's `wall_strips::band_witness` and `rings`, #29896).
//!
//! A ball that stands out of a cone by a hair past the contact tolerance crosses its wall in
//! two circles close together, and between them a band of each surface lies within the
//! intersection tolerance of the other. A section's sides there read nothing (the surfaces
//! agree to the tolerance across it), and a point inside a band lies within the other
//! surface's tolerance, where a point query is sure of no side, or, read exactly, on the side
//! the band's middle happens to fall (with the ball a hair off the axis, the far side, and the
//! cone's band was read out of the ball while the ball's was in the cone: the difference was
//! not a closed solid). So each band takes the class of the material just past it, away from
//! the other band: a point a hundred intersection tolerances inside the ball off the cone's
//! band, outside it off the ball's.
//!
//! **The proof**, as the pin reads it. The ball's centre lies within the intersection
//! tolerance `t` of the cone's axis. The band's piece is bounded by two circles about the axis
//! (each closed, with at most one run of other edges, a seam, from one to the other), and the
//! other operand has a piece bounded by the same two circles, each within half the sagitta of
//! the other's; every circle lies within half the sagitta of both surfaces. The sagitta of the
//! ball's arc between the circles is at most `2t`, and the band's middle lies more than half
//! the ball's radius from its centre. The witness is then off the band by far more than the
//! band is thick, in the material the band separates from the other band.
//!
//! Deviations from the pin, both where scx builds a ball off the axis as the pin reads it
//! (`scx_ssi`'s coaxial pairs, PF4383) and the pin classifies the bands by its radial sectors
//! instead (it finds them coincident and drops one): a circle's distance from the ball's
//! centre is read within half the sagitta plus the centre's distance from the axis (the pin's
//! circles are about the axis, so round each that distance moves by up to as much), and the
//! seam may be split in two by the touch point where the ball's own seam circle meets the
//! cone at the band's middle.

use scx_bodyq::PointClass;
use scx_brep::{EdgeShape, FaceId, VertexId};
use scx_curve::Curve;
use scx_num::budget::{Budget, Stop};
use scx_num::fmath;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;

use crate::classify::{Class, Reading, bodyq, class_of};
use crate::error::BooleanError;
use crate::geom::{Operands, Side};
use crate::imprint::Imprint;

/// The length of the cross product of two unit axes within which they are parallel (the
/// pin's `PARALLEL`).
const PARALLEL: f64 = 1.0e-9;

/// How far off the band the witness lies, in intersection tolerances (the pin's
/// `WITNESS_STEP`).
const WITNESS_STEP: f64 = 100.0;

/// A circle about the cone's axis: its distance from the axis, its height over the ball's
/// centre, and a point of it.
#[derive(Clone, Copy)]
struct Ring {
    radius: f64,
    height: f64,
    point: Point3,
}

/// Where the draft face `f` of `side` and a piece of the other operand are the two bands (the
/// module's proof): the class `f` takes, that of the other operand's material at the witness
/// point; `None` where they are not proved to be, or the point query does not place the
/// witness in a region.
///
/// # Errors
///
/// Those of the point query.
// perf: a surface-kind check per face of the other operand; the rings read only where a cone
// meets a ball centred on its axis.
pub(crate) fn band_class(
    ops: Operands<'_>,
    m: &Imprint,
    side: Side,
    f: FaceId,
    read: Reading<'_, '_>,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Option<Class>, BooleanError> {
    let Some(q) = witness(ops, m, side, f) else {
        return Ok(None);
    };
    let other = ops.of(side.other());
    let pc = read
        .class(other, q, budget, stop)
        .map_err(|e| bodyq(e, side, f))?;
    // a witness on the other operand is no reading: the fallback goes on
    Ok(match pc {
        PointClass::In(r) => Some(class_of(other, r)),
        _ => None,
    })
}

/// The witness point of the module's proof for the draft face `f` of `side`; `None` where
/// the proof does not hold.
fn witness(ops: Operands<'_>, m: &Imprint, side: Side, f: FaceId) -> Option<Point3> {
    // the pin's `xsect_tol_3d` at normal size: twice the zone tolerance
    let reach = 2.0 * ops.a.resolution().zone().mm();
    let &(_, mine) = m
        .pieces
        .iter()
        .find_map(|(k, ps)| (k.0 == side && ps.contains(&f)).then_some(k))?;
    let own = ops.of(side).face(mine)?;
    for (&(s, g), pieces) in &m.pieces {
        if s == side {
            continue;
        }
        let Some(wall) = ops.of(s).face(g) else {
            continue;
        };
        let (cone, ball, towards) = match (own.surface(), wall.surface()) {
            (Surface::Cone(c), Surface::Sphere(b)) => (c, b, -1.0),
            (Surface::Sphere(b), Surface::Cone(c)) => (c, b, 1.0),
            _ => continue,
        };
        let axis = cone.frame().z().as_vec() * cone.sense().sign();
        let centre = ball.frame().origin();
        let radius = ball.radius().mm();
        let over = centre - cone.frame().origin();
        let up = over.dot(axis);
        if (over - axis * up).length() > reach {
            continue;
        }
        let Some([low, high]) = rings(m, f, centre, axis, reach) else {
            continue;
        };
        let half = 0.5 * fmath::hypot(low.radius - high.radius, low.height - high.height);
        let middle = (
            0.5 * (low.radius + high.radius),
            0.5 * (low.height + high.height),
        );
        let length = fmath::hypot(middle.0, middle.1);
        // half² / (R + √(R² − half²)), the sagitta
        let apart = half * half / (radius + (radius * radius - half * half).sqrt());
        // (a NaN sagitta is none)
        if apart.is_nan() || apart > 2.0 * reach || length <= 0.5 * radius {
            continue;
        }
        let same = |a: &Ring, b: &Ring| {
            fmath::hypot(a.radius - b.radius, a.height - b.height) <= 0.5 * apart
        };
        // the ball's centre `off` from the axis moves each circle's distance from it by up
        // to `off` round the circle
        let off = (over - axis * up).length();
        let on_both = |r: &Ring| {
            (fmath::hypot(r.radius, r.height) - radius).abs() <= 0.5 * apart + off
                && (cone.radius().mm() + cone.slope() * (up + r.height) - r.radius).abs()
                    <= 0.5 * apart
        };
        if !(on_both(&low) && on_both(&high)) {
            continue;
        }
        // the same circles bound a piece of the other surface
        let matched = pieces.iter().any(|&p| {
            rings(m, p, centre, axis, reach).is_some_and(|[a, b]| same(&low, &a) && same(&high, &b))
        });
        if !matched {
            continue;
        }
        let from = if towards > 0.0 { radius } else { length };
        let to = from + towards * (WITNESS_STEP * reach).min(0.5 * radius);
        let out = low.point - centre;
        let out = (out - axis * out.dot(axis)) / low.radius;
        return Some(centre + out * (to * middle.0 / length) + axis * (to * middle.1 / length));
    }
    None
}

/// The two circles about `axis` through `centre` that bound the draft face `f`, the lower
/// first, where its edges are those, each closed (one edge, or arcs that meet end to end all
/// round), and at most one run of edges from one to the other, a seam ([`seam_across`]);
/// `None` otherwise (the pin's `rings`).
fn rings(m: &Imprint, f: FaceId, centre: Point3, axis: Vec3, reach: f64) -> Option<[Ring; 2]> {
    let face = m.draft.face(f)?;
    let mut found: Vec<(Ring, Vec<VertexId>)> = Vec::new();
    let mut seams: Vec<[VertexId; 2]> = Vec::new();
    let mut edges = Vec::new();
    for u in face.uses() {
        let e = u.edge()?;
        if edges.contains(&e.id()) {
            continue;
        }
        edges.push(e.id());
        let ends = e.ends();
        let EdgeShape::Curve { curve, interval } = e.shape()? else {
            return None;
        };
        let ring = match curve {
            Curve::Circle(c) => {
                let off = c.frame().origin() - centre;
                let height = off.dot(axis);
                let about = axis.cross(c.frame().z().as_vec()).length() <= PARALLEL
                    && (off - axis * height).length() <= reach;
                about.then_some((c.radius().mm(), height))
            }
            _ => None,
        };
        let Some((radius, height)) = ring else {
            seams.push(ends);
            continue;
        };
        let point = curve.point(0.5 * (interval.min() + interval.max()));
        match found
            .iter_mut()
            .find(|(r, _)| fmath::hypot(r.radius - radius, r.height - height) <= reach)
        {
            Some((_, vs)) => vs.extend(ends),
            None => found.push((
                Ring {
                    radius,
                    height,
                    point,
                },
                ends.to_vec(),
            )),
        }
    }
    found.sort_by(|a, b| a.0.height.total_cmp(&b.0.height));
    let [(low, low_ends), (high, high_ends)] = found.as_slice() else {
        return None;
    };
    let closed = |ends: &[VertexId]| {
        ends.iter()
            .all(|v| ends.iter().filter(|w| *w == v).count() == 2)
    };
    let whole = closed(low_ends)
        && closed(high_ends)
        && seam_across(&seams, low_ends, high_ends)
        && low.radius > 0.0
        && high.radius > 0.0;
    whole.then_some([*low, *high])
}

/// Whether `seams` is no edge, or one run of edges end to end from a vertex of the low circle
/// to one of the high circle through vertices of neither. The pin's seam is one edge; here a
/// curve-surface contact on the seam (the ball's seam circle touching the cone at the band's
/// middle, a tangent point) splits it in two.
fn seam_across(seams: &[[VertexId; 2]], low: &[VertexId], high: &[VertexId]) -> bool {
    if seams.is_empty() {
        return true;
    }
    let count = |v: &VertexId| seams.iter().flatten().filter(|w| *w == v).count();
    let (mut lows, mut highs) = (0, 0);
    for v in seams.iter().flatten() {
        match (count(v), low.contains(v), high.contains(v)) {
            (1, true, false) => lows += 1,
            (1, false, true) => highs += 1,
            (2, false, false) => {}
            _ => return false,
        }
    }
    lows == 1 && highs == 1
}

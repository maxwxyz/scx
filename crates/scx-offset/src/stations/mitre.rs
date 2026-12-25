// Written for solidcorex. Apache-2.0.
//! The mitre of two rounds moved with their body, at a corner where they touch (row
//! `PF9011`).
//!
//! The rounds of a rim meet in mitres. Under the rim's flat both are tangent to it, so at the
//! mitre's end there they touch, and near it they cross at an angle that vanishes with the
//! distance. A round moved in place stands on a fitted net ([`crate::moved_round`]): met on it,
//! the crossing moves by the fit's distance over that angle, 1.2e-5 for 1e-6 on rounds of 0.5,
//! and the edge hooks into its corner.
//!
//! So the mitre is solved on what the net was fitted to: the round's own surface moved along its
//! normals, read from its definition, and the neighbour's own offset (a closed form, or such a
//! round again). Both are the exact offsets of the surfaces the body stores.
//!
//! **Stations.** One at each place `v` across the round's section: the point of its line there
//! that lies on the neighbour, three equations in the round's `u` and the neighbour's two
//! parameters. The section is run from the corner to the round's far side, its rail on the wall:
//! there the round ends, so no station leaves it, wherever the rails moved to. (Planes across the
//! old mitre, [`super::station_meet`]'s, run past that rail where the wall leans.)
//!
//! **The corner** is not solved. It is the image of the source vertex, `V + d n`, one point for
//! the flat and both rounds since their normals agree there to the zone
//! ([`crate::smooth::vertex_images`]).
//!
//! **A round that ends short.** The mitre may move past the end of a round: outward at a corner
//! whose spline stops there. The round's definition has nothing past it, so no face of it
//! reaches the corner, and the offset is refused by name ([`BlendWhy::Short`]), read from the
//! stations before any face is replaced.
//!
//! **What is not exact.** The cubic through the stations is judged at the stations between them
//! and densely beside its ends: `Owed::CreaseStations`. The fit's distance from the moved round
//! stays the round's own debt, `Owed::MovedRound`, and is part of the record.

use scx_brep::{Face, FaceId, UseGeom};
use scx_curve::Curve2;
use scx_num::vector2d::Point2;
use scx_num::vector3d::Vec3;

use super::{
    Approach, Arc, Budget, Curve, Extent1d, Laid, OffsetError, Owed, Point3, Resolution, Stations,
    Stop, Surface, cubic_through, off_offsets, sampled_record,
};
use crate::error::BlendWhy;

/// A mitre to solve ([`mitre`]).
pub(super) struct Ask<'a> {
    /// The moved round's face, and its neighbour's where that is a moved round too.
    pub faces: [Option<FaceId>; 2],
    /// The moved round's exact offset, on the round's own `uv`.
    pub round: &'a Surface,
    /// The neighbour's exact offset.
    pub beside: &'a Surface,
    /// The source mitre on the round, over `interval`.
    pub pcurve: &'a Curve2,
    /// The source edge's interval.
    pub interval: Extent1d,
    /// Whether the corner is at the interval's start.
    pub from_start: bool,
    /// The corner's image.
    pub corner: Point3,
    /// The section's place at the round's far side.
    pub far: f64,
    /// The nets' gap from the exact offsets.
    pub bound: f64,
}

/// The section's place at the far side of the round `face` from `near`: its box's end there.
pub(super) fn far_side(face: Face<'_>, near: f64) -> Option<f64> {
    let b = face.uv_box()?.y_interval();
    Some(if (near - b.min()).abs() > (near - b.max()).abs() {
        b.min()
    } else {
        b.max()
    })
}

/// Whether the source mitre on the face `f` reaches the far side of its section: the round ends
/// at the wall there, and its section carries the whole mitre.
pub(super) fn reaches(face: Face<'_>, geom: &UseGeom, from_start: bool) -> Option<f64> {
    let UseGeom::Pcurve { curve, interval } = geom else {
        return None;
    };
    let (a, b) = if from_start {
        (interval.min(), interval.max())
    } else {
        (interval.max(), interval.min())
    };
    let far = far_side(face, curve.point(a).y)?;
    Some((curve.point(b).y - far).abs())
}

/// The point of `round`'s line at `v` on `beside`, by Newton's method on `[u, s, t]` from
/// `near`: run while its step shrinks, and taken where the two surfaces lie within `within`.
fn at(
    [round, beside]: [&Surface; 2],
    v: f64,
    near: [f64; 3],
    within: f64,
) -> Option<([f64; 3], Point3)> {
    let side = [Approach::Above; 2];
    let mut x = near;
    let mut last = f64::INFINITY;
    // each pass shrinks the step or ends the solve; a double has no more bits to settle
    for _ in 0..f64::MANTISSA_DIGITS {
        let a = round.jet::<1>(Point2::new(x[0], v), side);
        let b = beside.jet::<1>(Point2::new(x[1], x[2]), side);
        let (p, gap) = (a.point(), a.point() - b.point());
        let (du, ds, dt) = (a.get(1, 0)?, b.get(1, 0)?, b.get(0, 1)?);
        let inv = scx_num::small_matrix::inverse_3x3(
            &[du.x, -ds.x, -dt.x],
            &[du.y, -ds.y, -dt.y],
            &[du.z, -ds.z, -dt.z],
        )
        .ok()?;
        let r = [gap.x, gap.y, gap.z];
        let dx = inv.map(|row| row.iter().zip(r).map(|(m, ri)| m * ri).sum::<f64>());
        let step = dx.iter().fold(0.0_f64, |m, d| m.max(d.abs()));
        if step.is_nan() {
            return None;
        }
        if step >= last {
            return (gap.length() <= within).then(|| (x, Point3::new(p.x, p.y, p.z)));
        }
        last = step;
        for (xi, d) in x.iter_mut().zip(dx) {
            *xi -= d;
        }
    }
    None
}

/// How far `u` lies past the domain of the round `s` along it, in length at the section's place
/// `v`; zero within it.
fn past_end(s: &Surface, u: f64, v: f64) -> f64 {
    let scx_num::domain::ParamDomain::Bounded(d) = s.domain().u else {
        return 0.0;
    };
    let (end, side) = if u < d.min() {
        (d.min(), Approach::Above)
    } else if u > d.max() {
        (d.max(), Approach::Below)
    } else {
        return 0.0;
    };
    let speed = s
        .jet::<1>(Point2::new(end, v), [side, Approach::Above])
        .get(1, 0)
        .map_or(f64::INFINITY, Vec3::length);
    (u - end).abs() * speed
}

/// The mitre (module docs) over the source edge's interval, its place across the section affine
/// in the edge's parameter. The stations double until the cubic holds the ones between its own
/// to the approximation tolerance (a refinement by that stated bound, not a retry); `None` where
/// a station does not settle or a doubling no longer brings the cubic nearer.
///
/// # Errors
///
/// [`BlendWhy::Short`] naming a round the mitre runs past the end of;
/// [`OffsetError::Stopped`] and [`OffsetError::Exhausted`], one unit a station;
/// [`sampled_record`]'s where the cubic deviates by no finite distance.
pub(super) fn mitre(
    ask: &Ask<'_>,
    res: Resolution,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Option<Stations>, OffsetError> {
    let (within, zone) = (res.approx().mm(), res.zone().mm());
    let (lo, hi) = (ask.interval.min(), ask.interval.max());
    let (t0, t1) = if ask.from_start { (lo, hi) } else { (hi, lo) };
    let start = ask.pcurve.point(t0);
    let foot = |p: Point3, near: Option<Point2>, budget: &mut Budget| {
        ask.beside
            .invert(p, near, None, budget, stop)
            .ok()
            .map(|i| i.foot().at)
    };
    let Some(on) = foot(ask.corner, None, budget) else {
        return Ok(None);
    };
    // the source mitre's `u` at the place `v` of the section: it crosses the section once, from
    // the corner, by halving; past its end, its end's
    let source = |v: f64| {
        let part = |k: f64| ask.pcurve.point(t0 + (t1 - t0) * k);
        let along = (ask.far - start.y).signum();
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..f64::MANTISSA_DIGITS {
            let m = 0.5 * (a + b);
            if (part(m).y - v) * along < 0.0 {
                a = m;
            } else {
                b = m;
            }
        }
        part(b).x
    };
    let mut n: usize = 4;
    let mut last = f64::INFINITY;
    loop {
        stop.check().map_err(|_| OffsetError::Stopped)?;
        let first: Laid = (t0, ask.corner, Some([start.x, start.y, on.x, on.y]));
        let mut laid = vec![first];
        let (mut shift, mut near) = (0.0, on);
        for k in 1..=2 * n {
            budget.charge(1).map_err(|_| OffsetError::Exhausted)?;
            let f = (k as f64) / ((2 * n) as f64);
            let (t, v) = if k == 2 * n {
                (t1, ask.far)
            } else {
                (t0 + (t1 - t0) * f, start.y + (ask.far - start.y) * f)
            };
            // from the old mitre's place here, moved along the round as at the last station
            let old = source(v);
            let u = old + shift;
            let p = ask.round.point(Point2::new(u, v));
            let Some(q) = foot(p, Some(near), budget) else {
                return Ok(None);
            };
            let Some((x, p)) = at([ask.round, ask.beside], v, [u, q.x, q.y], within) else {
                return Ok(None);
            };
            for (face, s, u) in [
                (ask.faces[0], ask.round, x[0]),
                (ask.faces[1], ask.beside, x[1]),
            ] {
                if let Some(f) = face
                    && past_end(s, u, v) > zone
                {
                    return Err(crate::blends::unsupported(f, BlendWhy::Short));
                }
            }
            shift = x[0] - old;
            near = Point2::new(x[1], x[2]);
            laid.push((t, p, Some([x[0], v, x[1], x[2]])));
        }
        if !ask.from_start {
            laid.reverse();
        }
        let points: Vec<(f64, Point3)> = laid.iter().map(|&(t, p, _)| (t, p)).collect();
        let Some((c, dev)) = cubic_through(&points) else {
            return Ok(None);
        };
        if dev <= within {
            let off = off_offsets([ask.round, ask.beside], &c, &laid, &[lo, hi], budget, stop)?;
            let record = sampled_record(dev.max(off) + ask.bound, Owed::CreaseStations)?;
            return Ok(Some(Stations {
                curve: Curve::Nurbs(Arc::new(c)),
                record,
            }));
        }
        if dev >= last {
            return Ok(None);
        }
        last = dev;
        n *= 2;
    }
}

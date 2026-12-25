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
//! **The rail.** The far end is a rail read from the body ([`reach`]): the source mitre ends
//! at a vertex where a rail of one of the two rounds ends too. A mitre a vertex cuts before
//! any rail has no such end and is refused, as is one that turns back across the section
//! ([`crosses_once`]).
//!
//! **A round that ends short.** The mitre may move past the end of a round: outward at a corner
//! whose spline stops there. The net under a moved round covers the round's box and its margin
//! and nothing past it, so every station is held to that part of either moved round, in that
//! round's own `uv` and both ways of it: one farther in space than the zone from its image
//! clamped to the part is refused by name ([`BlendWhy::Short`], [`short`]), before any face is
//! replaced.
//!
//! **What is not exact.** The cubic through the stations is judged at the stations between them
//! and densely beside its ends: `Owed::CreaseStations`. The fit's distance from the moved round
//! stays the round's own debt, `Owed::MovedRound`, and is part of the record.

use scx_brep::{FaceId, Use, UseGeom, VertexId};
use scx_curve::Curve2;
use scx_num::domain::ParamDomain;
use scx_num::extent2d::Extent2d;
use scx_num::vector2d::Point2;
use scx_num::vector3d::Vec3;
use scx_surface::{Inversion, SurfaceError};

use super::{
    Approach, Arc, Budget, Curve, Extent1d, Laid, OffsetError, Owed, Point3, Resolution, Stations,
    Stop, Surface, cubic_through, inverted, off_offsets, sampled_record,
};
use crate::error::BlendWhy;
use crate::moved_round::rail_row;

/// A mitre to solve ([`mitre`]).
pub(super) struct Ask<'a> {
    /// The moved round's face with the part of it its net covers, and its neighbour's where
    /// that is a moved round too.
    pub fitted: [Option<(FaceId, Extent2d)>; 2],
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
    /// The section's place at the round's far rail ([`reach`]).
    pub far: f64,
    /// The nets' gap from the exact offsets.
    pub bound: f64,
}

/// The section's place at the rail the source mitre `on` runs to on its moved round's face, and
/// whether the rail that ends with it is that round's own. The mitre ends at `far`, where a rail
/// of the round or of `beside` ends too. Where only `beside` has one there, the round goes on to
/// its own rail past the mitre's end (a leaned wall), and its place is that rail's. `None` where
/// no rail ends there (a vertex cuts the mitre before one), or the round has none beyond it.
pub(super) fn reach(
    on: &Use<'_>,
    beside: &Use<'_>,
    from_start: bool,
    far: VertexId,
    zone: f64,
) -> Option<(f64, bool)> {
    let mitre = on.edge().id();
    let UseGeom::Pcurve { curve, interval } = on.geom() else {
        return None;
    };
    let (a, b) = if from_start {
        (interval.min(), interval.max())
    } else {
        (interval.max(), interval.min())
    };
    let (near, end) = (curve.point(a).y, curve.point(b));
    let round = on.face().surface();
    let at_end = |row: f64| {
        round
            .point(end)
            .distance(round.point(Point2::new(end.x, row)))
            <= zone
    };
    let ends_here = |u: &Use<'_>| u.edge().id() != mitre && u.edge().ends().contains(&far);
    let own = on
        .face()
        .uses()
        .filter(ends_here)
        .find_map(|u| rail_row(&u).filter(|&row| at_end(row)));
    if let Some(row) = own {
        return Some((row, true));
    }
    let along = |u: &Use<'_>| match beside.face().surface() {
        // a cylinder's rail is a ruling
        Surface::Cylinder(_) => ruling(u),
        _ => rail_row(u).is_some(),
    };
    if !beside.face().uses().any(|u| ends_here(&u) && along(&u)) {
        return None;
    }
    on.face()
        .uses()
        .filter_map(|u| rail_row(&u))
        .filter(|row| (row - end.y) * (end.y - near) > 0.0)
        .min_by(|a, b| (a - end.y).abs().total_cmp(&(b - end.y).abs()))
        .map(|row| (row, false))
}

/// Whether the use `u` of a cylinder's face runs along a ruling.
fn ruling(u: &Use<'_>) -> bool {
    let UseGeom::Pcurve { curve, interval } = u.geom() else {
        return false;
    };
    let [a, m, b] = [interval.min(), interval.mid(), interval.max()].map(|t| curve.point(t));
    let slack = 1.0e-9 * (b.y - a.y).abs();
    (a.x - m.x).abs() <= slack && (b.x - m.x).abs() <= slack
}

/// Whether the pcurve crosses each place `v` of the section once over `interval`, up to steps
/// back of `slack`: a line does, and a NURBS whose control points run one way in `v` (it
/// crosses a line of the plane no more often than its control polygon). Any other kind, or a
/// polygon that turns back by more, is not told to.
fn crosses_once(pcurve: &Curve2, interval: Extent1d, slack: f64) -> bool {
    let c = match pcurve {
        Curve2::Line(_) => return true,
        Curve2::Nurbs(c) => c,
        _ => return false,
    };
    let (d, mut part) = (c.domain(), c.as_ref().clone());
    if interval.max() < d.max() {
        let Ok((kept, _)) = part.split(interval.max()) else {
            return false;
        };
        part = kept;
    }
    if interval.min() > d.min() {
        let Ok((_, kept)) = part.split(interval.min()) else {
            return false;
        };
        part = kept;
    }
    let v: Vec<f64> = part.points().iter().map(|p| p[1]).collect();
    let (Some(first), Some(last)) = (v.first(), v.last()) else {
        return false;
    };
    let way = (last - first).signum();
    let mut most = f64::NEG_INFINITY;
    v.iter().all(|&y| {
        let y = y * way;
        most = most.max(y);
        most - y <= slack
    })
}

/// A foot's point where the inversion found one, `None` where its search failed.
///
/// # Errors
///
/// [`OffsetError::Stopped`] and [`OffsetError::Exhausted`], the inversion's own.
fn found(r: Result<Inversion<Point2>, SurfaceError>) -> Result<Option<Point2>, OffsetError> {
    Ok(inverted(r)?.map(|i| i.foot().at))
}

/// The moved round whose fitted part the station `p` leaves by more than `zone`, if any: `x` its
/// place on the two surfaces, each round read at its own pair. The distance is in space, from
/// `p` to the round's point at the place clamped to the part.
fn short(
    surfaces: [&Surface; 2],
    fitted: [Option<(FaceId, Extent2d)>; 2],
    x: [f64; 4],
    p: Point3,
    zone: f64,
) -> Option<FaceId> {
    let [a, b, c, d] = x;
    surfaces
        .into_iter()
        .zip(fitted)
        .zip([[a, b], [c, d]])
        .find_map(|((s, fitted), [u, v])| {
            let (face, over) = fitted?;
            let to = s.domain();
            let held = |x: f64, e: Extent1d, d: ParamDomain| {
                // the turn nearest the part, on a round that closes
                let x = match d {
                    ParamDomain::Periodic { period, .. } => {
                        x - period * ((x - e.mid()) / period).round()
                    }
                    _ => x,
                };
                x.clamp(e.min(), e.max())
            };
            let at = Point2::new(
                held(u, over.x_interval(), to.u),
                held(v, over.y_interval(), to.v),
            );
            // a distance that is not a number is no witness
            let off = p.distance(s.point(at));
            (off.is_nan() || off > zone).then_some(face)
        })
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

/// The mitre (module docs) over the source edge's interval, its place across the section affine
/// in the edge's parameter. The stations double until the cubic holds the ones between its own
/// to the approximation tolerance (a refinement by that stated bound, not a retry); `None` where
/// a station does not settle, a doubling no longer brings the cubic nearer, or the source mitre
/// turns back across the section ([`crosses_once`]).
///
/// # Errors
///
/// [`BlendWhy::Short`] naming a round the mitre runs past the fitted part of;
/// [`OffsetError::Stopped`] and [`OffsetError::Exhausted`], one unit a station and the
/// inversions' own;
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
        found(ask.beside.invert(p, near, None, budget, stop))
    };
    // a step back of less than the zone moves only where a station's solve starts
    let speed = ask
        .round
        .jet::<1>(start, [Approach::Above; 2])
        .get(0, 1)
        .map_or(f64::INFINITY, Vec3::length);
    if !crosses_once(ask.pcurve, ask.interval, zone / speed) {
        return Ok(None);
    }
    let Some(on) = foot(ask.corner, None, budget)? else {
        return Ok(None);
    };
    let surfaces = [ask.round, ask.beside];
    let held = |x: [f64; 4], p: Point3| match short(surfaces, ask.fitted, x, p, zone) {
        Some(f) => Err(crate::blends::unsupported(f, BlendWhy::Short)),
        None => Ok(()),
    };
    let first: Laid = (t0, ask.corner, Some([start.x, start.y, on.x, on.y]));
    held([start.x, start.y, on.x, on.y], ask.corner)?;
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
        let mut laid = vec![first];
        let (mut shift, mut near) = (0.0, on);
        for k in 1..=2 * n {
            stop.check().map_err(|_| OffsetError::Stopped)?;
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
            let Some(q) = foot(p, Some(near), budget)? else {
                return Ok(None);
            };
            let Some((x, p)) = at(surfaces, v, [u, q.x, q.y], within) else {
                return Ok(None);
            };
            held([x[0], v, x[1], x[2]], p)?;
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
            let off = off_offsets(surfaces, &c, &laid, &[lo, hi], budget, stop)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use scx_curve::Line2;
    use scx_num::vector2d::Vec2;
    use scx_nurbs::KnotVector;
    use scx_nurbs_surface::{Net, NurbsSurface};

    /// The patch through four corners, bilinear over `[0, 1]` both ways.
    fn patch(p: [[f64; 3]; 4]) -> Surface {
        let k = || KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        let net = Net::new(2, 2, p.to_vec()).unwrap();
        Surface::from(NurbsSurface::new(k(), k(), net, None).unwrap())
    }

    fn whole() -> Extent2d {
        Extent2d::from_bounds(0.0, 0.0, 1.0, 1.0).unwrap()
    }

    /// `S(u, t) = ((1 + 2 t) u, t, 0)` ends at `u = 1`: half a zone of `u` past it is 0.6 zone at
    /// `t = 0.1` and 1.4 zone at `t = 0.9`. Each round is read at its own pair, whichever comes
    /// first, and past its end across the section too.
    #[test]
    fn a_station_is_held_to_each_round_at_its_own_place() {
        let s = patch([
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [3.0, 1.0, 0.0],
        ]);
        let zone = 1.0e-5;
        let at = |u: f64, t: f64| Point3::new((1.0 + 2.0 * t) * u, t, 0.0);
        let u = 1.0 + 0.5 * zone;
        let face = |k: u32| FaceId::from_raw(k);
        let ask = |x: [f64; 4], p: Point3, on: [bool; 2]| {
            let fitted = [0, 1].map(|k| on[k].then(|| (face(k as u32), whole())));
            short([&s, &s], fitted, x, p, zone)
        };
        // the neighbour alone past its end, at its own place 0.9 and not the round's 0.1
        assert_eq!(
            ask([0.5, 0.1, u, 0.9], at(u, 0.9), [false, true]),
            Some(face(1))
        );
        assert_eq!(ask([0.5, 0.9, u, 0.1], at(u, 0.1), [false, true]), None);
        // the pair the other way round
        assert_eq!(
            ask([u, 0.9, 0.5, 0.1], at(u, 0.9), [true, false]),
            Some(face(0))
        );
        assert_eq!(ask([u, 0.1, 0.5, 0.9], at(u, 0.1), [true, false]), None);
        // across the section
        let t = 1.0 + 1.5 * zone;
        assert_eq!(
            ask([0.5, 0.5, 0.0, t], at(0.0, t), [false, true]),
            Some(face(1))
        );
    }

    /// Two patches across each other: the mitre `x = 1/2` of `z = 0` and `x = 1/2`.
    fn crossing<T>(f: impl FnOnce(&Ask<'_>) -> T) -> T {
        let round = patch([
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        let beside = patch([
            [0.5, 0.0, -0.5],
            [0.5, 0.0, 0.5],
            [0.5, 1.0, -0.5],
            [0.5, 1.0, 0.5],
        ]);
        let up = Line2::new(Point2::new(0.5, 0.0), Vec2::new(0.0, 1.0)).unwrap();
        f(&Ask {
            fitted: [Some((FaceId::from_raw(0), whole())), None],
            round: &round,
            beside: &beside,
            pcurve: &Curve2::Line(up),
            interval: Extent1d::new(0.0, 1.0).unwrap(),
            from_start: true,
            corner: Point3::new(0.5, 0.0, 0.0),
            far: 1.0,
            bound: 0.0,
        })
    }

    /// A budget that runs out anywhere, in the first foot, a station's or the reading of the
    /// cubic, is that error and no refusal of the mitre.
    #[test]
    fn a_spent_budget_inside_an_inversion_comes_through() {
        crossing(|ask| {
            let (res, stop) = (Resolution::default(), Stop::new());
            let mut spent = 0;
            loop {
                match mitre(ask, res, &mut Budget::new(spent), &stop) {
                    Err(OffsetError::Exhausted) => spent += 1,
                    Ok(Some(_)) => break,
                    other => panic!("budget {spent}: {:?}", other.map(|m| m.is_some())),
                }
                assert!(spent < 100_000);
            }
            // more than its stations: the inversions spent some
            assert!(spent > 8, "{spent}");
        });
    }

    #[test]
    fn a_cancel_inside_an_inversion_comes_through() {
        crossing(|ask| {
            let stop = Stop::new();
            stop.set();
            // the first foot comes before any check of the mitre's own
            let made = mitre(ask, Resolution::default(), &mut Budget::unlimited(), &stop);
            assert!(matches!(made, Err(OffsetError::Stopped)));
        });
    }

    /// A pcurve that turns back across the section is told, one that wavers under the slack is
    /// not, and only the edge's own stretch of the curve is read.
    #[test]
    fn a_pcurve_that_turns_back_is_told() {
        let c = |v: [f64; 4]| {
            let k = KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap();
            let p = v.iter().enumerate().map(|(i, &v)| [i as f64, v]).collect();
            Curve2::Nurbs(Arc::new(scx_nurbs::NurbsCurve::new(k, p, None).unwrap()))
        };
        let over = |a, b| Extent1d::new(a, b).unwrap();
        assert!(crosses_once(&c([0.0, 0.3, 0.6, 1.0]), over(0.0, 1.0), 0.0));
        assert!(crosses_once(&c([1.0, 0.6, 0.3, 0.0]), over(0.0, 1.0), 0.0));
        assert!(crosses_once(&c([0.0, 0.3, 0.2, 1.0]), over(0.0, 1.0), 0.11));
        let back = c([0.0, 2.0, -1.0, 1.0]);
        assert!(!crosses_once(&back, over(0.0, 1.0), 1.0e-6));
        assert!(crosses_once(&back, over(0.0, 0.1), 0.0));
    }
}

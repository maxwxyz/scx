// Written for solidcorex. Apache-2.0.
//! An unchanged edge that is a line of its kept walls' nets, past the walls' old end (row
//! `PF8816`).
//!
//! The end of a coil moved outwards takes the walls with it: a wall on a net is continued
//! ([`Work::widen`]), and an edge that is a line of it runs on as the continued net's line. A round
//! wire's coil has one wall, closed round the wire, and its seam is the only edge at the corner of
//! its end; a conical spring of a square wire has four, a corner edge between each two. The edge's
//! own curve stops at the old end and meets the new one nowhere, and the section of two continued
//! walls that share the edge ends where both nets end, which its subdivision does not resolve. The
//! pin does the same: `extend_trim_edges` takes an edge that follows a line of its surface as that
//! line of the extended surface.
//!
//! Only an identified line is one: each use's pcurve holds one parameter exactly and runs evenly
//! in the other, so each wall gives its line on the edge's own parameter, and the two lines are
//! proved within the tolerance of each other at every parameter both walls reach, the old edge and
//! the continuations alike. Any other edge keeps its curve, or is met by the section.

use std::sync::Arc;

use scx_brep::{EdgeId, EdgeShape, UseGeom};
use scx_curve::{Curve, Curve2};
use scx_num::extent1d::Extent1d;
use scx_nurbs::{KnotVector, NurbsCurve, deviation};
use scx_nurbs_surface::{NurbsSurface, ParamAxis};
use scx_surface::Surface;

use super::{LocalError, Work, absent};

impl Work<'_, '_> {
    /// Unchanged edge `e` as a line of its walls' continued nets, on the edge's own parameter as
    /// far as both walls reach, with the edge's interval. `None` where a face of the edge is not
    /// continued, a use is no line of its net ([`line_of`]), or the lines are not proved one
    /// ([`one_line`]): the edge keeps its curve.
    ///
    /// perf: only at an edge whose faces are all on continued nets: two iso lines and one bound of
    /// their distance.
    pub(super) fn line_on(&self, e: EdgeId) -> Result<Option<(Curve, Extent1d)>, LocalError> {
        let around = self.around(e)?;
        let &[a, b] = around.as_slice() else {
            return Ok(None);
        };
        if ![a, b].iter().all(|f| self.wide.contains_key(f)) {
            return Ok(None);
        }
        let edge = self.body.edge(e).ok_or_else(|| absent(e.into()))?;
        let EdgeShape::Curve { curve, interval } = edge.shape() else {
            return Ok(None);
        };
        let mut lines = Vec::with_capacity(2);
        for f in if a == b { vec![a] } else { vec![a, b] } {
            let Surface::Nurbs(n) = self.surface_of(f)? else {
                return Ok(None);
            };
            let face = self.body.face(f).ok_or_else(|| absent(f.into()))?;
            for used in face.uses().filter(|u| u.record().edge == e) {
                let UseGeom::Pcurve { curve, .. } = used.geom() else {
                    return Ok(None);
                };
                let Some(line) = line_of(n, curve) else {
                    return Ok(None);
                };
                lines.push(line);
            }
        }
        let [a, b] = lines.as_slice() else {
            return Ok(None);
        };
        let Some((line, run)) = one_line(a, b, *interval, self.tol) else {
            return Ok(None);
        };
        let line = Curve::Nurbs(Arc::new(line));
        let on = [run.min(), run.max()]
            .iter()
            .all(|&t| curve.point(t).distance(line.point(t)) <= self.tol);
        Ok(on.then_some((line, run)))
    }
}

/// The line of net `n` that pcurve `p` is, on `p`'s parameter over all of the net: `p` holds one
/// parameter of the net exactly and the other runs evenly. `None` for any other pcurve.
fn line_of(n: &NurbsSurface<3>, p: &Curve2) -> Option<NurbsCurve<3>> {
    // the uv at parameter `t`, and the rate
    let (t, at, rate) = match p {
        Curve2::Line(l) => (0.0, l.origin().to_array(), l.direction().to_array()),
        Curve2::Nurbs(c) => {
            let (&[a @ [au, av], [bu, bv]], None, 1) = (c.points(), c.weights(), c.degree()) else {
                return None;
            };
            let d = c.domain();
            let rate = [bu - au, bv - av].map(|x| x / (d.max() - d.min()));
            (d.min(), a, rate)
        }
        _ => return None,
    };
    let ([u, v], [du, dv]) = (at, rate);
    let (axis, held, from, rate) = if du == 0.0 {
        (ParamAxis::U, u, v, dv)
    } else if dv == 0.0 {
        (ParamAxis::V, v, u, du)
    } else {
        return None;
    };
    if !(rate.is_finite() && rate != 0.0) {
        return None;
    }
    let iso = n.iso(axis, held).ok()?;
    // `reversed` runs over the negated domain.
    let (iso, from, rate) = if rate < 0.0 {
        (iso.reversed(), -from, -rate)
    } else {
        (iso, from, rate)
    };
    let knots = iso.knots().iter().map(|k| t + (k - from) / rate).collect();
    let knots = KnotVector::new(iso.degree(), knots).ok()?;
    NurbsCurve::new(
        knots,
        iso.points().to_vec(),
        iso.weights().map(<[f64]>::to_vec),
    )
    .ok()
}

/// `a` as far as `b` reaches too, with the part of `old` on it, where the two are within `tol` of
/// each other at every parameter they share: a bound over the whole of it, not a reading at
/// stations. `None` where they part anywhere on it, or do not both hold `old`.
fn one_line(
    a: &NurbsCurve<3>,
    b: &NurbsCurve<3>,
    old: Extent1d,
    tol: f64,
) -> Option<(NurbsCurve<3>, Extent1d)> {
    let (da, db) = (a.domain(), b.domain());
    let (from, to) = (da.min().max(db.min()), da.max().min(db.max()));
    // `old` is held but for the rounding of its map onto the nets' parameters.
    let slack = 1.0e-12 * (old.max() - old.min() + old.min().abs().max(old.max().abs()));
    if from > old.min() + slack || to < old.max() - slack {
        return None;
    }
    let gap = deviation::distance_within(a, b, [from, to]).ok()?;
    if gap > tol {
        return None;
    }
    let run = Extent1d::new(old.min().max(from), old.max().min(to))?;
    let line = a.trimmed(Extent1d::new(from, to)?).ok()?;
    Some((line, run))
}

#[cfg(test)]
mod tests {
    use super::*;
    use scx_nurbs_surface::Net;

    const TOL: f64 = 1.0e-6;

    /// A net of straight rules over `u` in `[-1, 2]` and `v` in `[0, 1]`: from `(u, bow g(u), 0)`,
    /// where `g = 16 s^2 (1 - s)^2`, `s = 2 (u - at)` over `[at, at + 1/2]` and 0 elsewhere, along
    /// `rule`.
    fn net(at: f64, bow: f64, rule: [f64; 3]) -> NurbsSurface<3> {
        let mut knots = vec![-1.0; 5];
        let mut row = vec![];
        // one quartic Bezier piece a stretch: g's own controls are 0, 0, 16/6, 0, 0
        let ends = [-1.0, at, at + 0.5, 2.0];
        for (i, w) in ends.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            for k in usize::from(i > 0)..5 {
                let y = if i == 1 && k == 2 {
                    bow * 16.0 / 6.0
                } else {
                    0.0
                };
                row.push([a + (b - a) * k as f64 / 4.0, y, 0.0]);
            }
            knots.extend([b; 4]);
        }
        knots.push(2.0);
        let count = row.len();
        let points = row
            .into_iter()
            .flat_map(|p| [p, core::array::from_fn(|i| p[i] + rule[i])])
            .collect();
        NurbsSurface::new(
            KnotVector::new(4, knots).unwrap(),
            KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
            Net::new(count, 2, points).unwrap(),
            None,
        )
        .unwrap()
    }

    fn line(from: [f64; 2], to: [f64; 2]) -> Curve2 {
        let knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        Curve2::Nurbs(Arc::new(
            NurbsCurve::new(knots, vec![from, to], None).unwrap(),
        ))
    }

    fn old() -> Extent1d {
        Extent1d::new(0.0, 1.0).unwrap()
    }

    const FLAT: [f64; 3] = [0.0, 1.0, 0.0];
    const UP: [f64; 3] = [0.0, 0.0, 1.0];

    /// The plane `z = 0` and a wall standing on `y = g(u)`, the edge between them. Read at the
    /// start, the middle and the end, the edge is a line of both; it bows 1 mm off the plane's line
    /// at a quarter. Whichever wall comes first it is no one line, by its pcurve on the plane or,
    /// were that taken straight, by the lines.
    #[test]
    fn an_edge_that_bows_between_its_ends_is_no_line_of_both_walls() {
        let (plane, wall) = (net(0.0, 0.0, FLAT), net(0.0, 1.0, UP));
        let q = [
            [0.0, 0.0],
            [0.25, 0.0],
            [0.5, 8.0 / 3.0],
            [0.75, 0.0],
            [1.0, 0.0],
        ];
        let knots = [[0.0; 5], [1.0; 5]].concat();
        let bowed = NurbsCurve::new(KnotVector::new(4, knots).unwrap(), q.to_vec(), None).unwrap();
        assert!(line_of(&plane, &Curve2::Nurbs(Arc::new(bowed))).is_none());
        let straight = line([0.0, 0.0], [1.0, 0.0]);
        let [a, b] = [&plane, &wall].map(|n| line_of(n, &straight).unwrap());
        let at = |c: &NurbsCurve<3>| c.point(0.25, scx_nurbs::Approach::Above).unwrap()[1];
        assert!((at(&b) - at(&a) - 1.0).abs() < 1e-12);
        assert!(one_line(&a, &b, old(), TOL).is_none());
        assert!(one_line(&b, &a, old(), TOL).is_none());
    }

    /// The same two walls, the bow only past the old end: the old edge is a line of both, the
    /// continuations part and meet again.
    #[test]
    fn walls_that_part_past_the_old_end_have_no_one_line() {
        let straight = line([0.0, 0.0], [1.0, 0.0]);
        for at in [1.25, -0.75] {
            let [a, b] =
                [net(at, 0.0, FLAT), net(at, 1.0, UP)].map(|n| line_of(&n, &straight).unwrap());
            assert!(deviation::distance_within(&a, &b, [0.0, 1.0]).unwrap() < 1e-12);
            assert!(one_line(&a, &b, old(), TOL).is_none());
            assert!(one_line(&b, &a, old(), TOL).is_none());
        }
    }

    /// Two walls that stay together have their line, on the edge's own parameter, whichever way
    /// the edge runs on them and wherever it starts, as far as the shorter one reaches.
    #[test]
    fn walls_that_stay_together_run_on_as_far_as_both_reach() {
        let (plane, wall) = (net(0.0, 0.0, FLAT), net(0.25, 0.0, UP));
        let cut = |n: NurbsSurface<3>, at| n.split(ParamAxis::U, at).unwrap();
        let short = cut(cut(net(0.0, 0.0, UP), 1.5).0, -0.5).1;
        for (from, to) in [(0.0, 1.0), (1.0, 0.0), (0.25, 0.75)] {
            let p = line([from, 0.0], [to, 0.0]);
            for (other, reach) in [(&wall, [-1.0, 2.0]), (&short, [-0.5, 1.5])] {
                let [a, b] = [&plane, other].map(|n| line_of(n, &p).unwrap());
                let (c, run) = one_line(&a, &b, old(), TOL).unwrap();
                assert_eq!(run, old());
                let d = c.domain();
                for (t, u) in [(0.0, from), (1.0, to)] {
                    let q = c.point(t, scx_nurbs::Approach::Above).unwrap();
                    assert!((q[0] - u).abs() < 1e-12);
                }
                let mut ends = [d.min(), d.max()].map(|t| from + (to - from) * t);
                ends.sort_by(f64::total_cmp);
                assert!((ends[0] - reach[0]).abs() + (ends[1] - reach[1]).abs() < 1e-12);
            }
        }
    }
}

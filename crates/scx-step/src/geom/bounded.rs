// Written for solidcorex. Apache-2.0.
//! A curve entity as the bounded pieces it is: what a file draws by itself, not as an edge. An
//! edge is bounded by its vertices and [`super::curve`] leaves its curve's trims out; here a
//! `TRIMMED_CURVE` is its trimmed piece (ISO 10303-42, `trimmed_curve`), a circle its whole
//! turn, a B-spline or a polyline its domain. A line, a parabola or a hyperbola with no ends is
//! no curve a file can draw, and is refused.

use core::f64::consts::TAU;

use scx_curve::{Curve, CurveError};
use scx_num::budget::{Budget, Stop};
use scx_num::extent1d::Extent1d;
use scx_num::vector3d::Point3;
use scx_p21::part42::geom::{self, Trim, TrimPreference};

use super::swept::{vector_mm, wound};
use super::{NotMade, curve, curve_err, edge_curve, point};
use crate::import::GeomCause;

/// A piece of a curve, run from the start of its range to the end.
#[derive(Clone, Debug, PartialEq)]
pub struct CurvePiece {
    /// The curve.
    pub curve: Curve,
    /// Its parameters.
    pub range: Extent1d,
}

impl CurvePiece {
    /// Its first and last point.
    #[must_use]
    pub fn ends(&self) -> [Point3; 2] {
        [self.range.min(), self.range.max()].map(|t| self.curve.point(t))
    }

    /// The piece run the other way.
    pub(crate) fn turned(&self) -> Self {
        // `Curve::reversed` is `C(-t)` for every kind.
        Self {
            curve: self.curve.reversed(),
            range: self.range.negated(),
        }
    }
}

type Made = Result<Vec<CurvePiece>, NotMade>;

/// What finding a point's parameter on a curve takes.
pub(crate) struct Feet<'a> {
    /// How far (mm) an end may be from the curve it is on.
    pub near: f64,
    pub budget: &'a mut Budget,
    pub stop: &'a Stop,
}

impl Feet<'_> {
    /// The parameter of `g` at `p`, a point of it.
    fn at(&mut self, g: &Curve, p: Point3) -> Result<f64, NotMade> {
        let found = g.invert_within(p, None, self.budget, self.stop);
        let foot = *found.map_err(curve_err)?.foot();
        // `NaN` is not near.
        if (g.point(foot.at) - p).length() <= self.near {
            Ok(foot.at)
        } else {
            Err(NotMade::Bad(GeomCause::OffCurve))
        }
    }
}

/// The pieces of `c`, in its own order and direction.
pub(crate) fn pieces(c: &geom::Curve, feet: &mut Feet<'_>) -> Made {
    match c {
        geom::Curve::SurfaceCurve { curve_3d, .. } => pieces(curve_3d, feet),
        geom::Curve::Trimmed {
            basis,
            trim_1,
            trim_2,
            sense,
            preference,
        } => {
            // The curve under every trim: an outer trim says the ends alone, the inner ones
            // which way it runs, those of a replica's parent too.
            let (mut under, same) = (basis, runs_as_made(basis));
            while let geom::Curve::SurfaceCurve { curve_3d: next, .. }
            | geom::Curve::Trimmed { basis: next, .. } = &**under
            {
                under = next;
            }
            let g = match edge_curve(under)? {
                (g, true) => g,
                // Not at the written curve's parameter, which a trim may give.
                (_, false) => curve(under)?,
            };
            let mut end = |trims: &[Trim]| {
                let named = trims.iter().find_map(|t| match t {
                    Trim::Parameter(t) => Some(*t),
                    Trim::Point(_) => None,
                });
                let at = trims.iter().find_map(|t| match t {
                    Trim::Point(p) => Some(point(*p)),
                    Trim::Parameter(_) => None,
                });
                // On a trimmed curve or a replica a point says it as well, and more simply.
                let own =
                    core::ptr::eq(under, basis) && !matches!(**under, geom::Curve::Replica { .. });
                match (named, at) {
                    (Some(t), None) if !own => {
                        let p = at_parameter(basis, t, feet)?;
                        feet.at(&g, p)
                    }
                    (_, Some(p)) if !own => feet.at(&g, p),
                    (Some(t), at) if at.is_none() || *preference == TrimPreference::Parameter => {
                        parameter(under, &g, t, feet)
                    }
                    (_, Some(p)) => feet.at(&g, p),
                    _ => Err(NotMade::Bad(GeomCause::OffCurve)),
                }
            };
            let ends = [end(trim_1)?, end(trim_2)?];
            between(g, ends, *sense == same, feet.near)
        }
        geom::Curve::Replica {
            parent,
            transformation,
        } => {
            let map = crate::products::operator(transformation);
            let map = map.ok_or(NotMade::Bad(GeomCause::Placement))?;
            let image = |p: CurvePiece| {
                let (curve, shift) = p.curve.transformed(&map).map_err(curve_err)?;
                let ends = [p.range.min(), p.range.max()].map(|t| shift.apply(t));
                let moved = piece(curve, ends[0].min(ends[1]), ends[0].max(ends[1]))?;
                Ok(if shift.stretch() < 0.0 {
                    moved.turned()
                } else {
                    moved
                })
            };
            pieces(parent, feet)?.into_iter().map(image).collect()
        }
        _ => {
            let (g, _) = edge_curve(c)?;
            let (lo, hi) = match c {
                geom::Curve::Circle { .. } | geom::Curve::Ellipse { .. } => (0.0, TAU),
                geom::Curve::BSpline(_) | geom::Curve::Polyline(_) => {
                    // The line a two-point spline is read as runs over the spline's domain.
                    let Curve::Nurbs(n) = curve(c)? else {
                        return Err(NotMade::Bad(GeomCause::Unbounded));
                    };
                    (n.domain().min(), n.domain().max())
                }
                _ => return Err(NotMade::Bad(GeomCause::Unbounded)),
            };
            Ok(vec![piece(g, lo, hi)?])
        }
    }
}

/// The point of `c` at its own parameter `t` (ISO 10303-42): a trimmed curve counts from its
/// first trim on, the way it runs, and a replica as its parent.
fn at_parameter(c: &geom::Curve, t: f64, feet: &mut Feet<'_>) -> Result<Point3, NotMade> {
    match c {
        geom::Curve::SurfaceCurve { curve_3d, .. } => at_parameter(curve_3d, t, feet),
        geom::Curve::Replica {
            parent,
            transformation,
        } => {
            let map = crate::products::operator(transformation);
            let map = map.ok_or(NotMade::Bad(GeomCause::Placement))?;
            Ok(map.apply(at_parameter(parent, t, feet)?))
        }
        geom::Curve::Trimmed {
            basis,
            trim_1,
            sense,
            ..
        } => {
            let named = trim_1.iter().find_map(|t| match t {
                Trim::Parameter(t) => Some(*t),
                Trim::Point(_) => None,
            });
            let start = match (named, trim_1.first()) {
                (Some(t), _) => t,
                (None, Some(Trim::Point(p))) => own_parameter(basis, point(*p), feet)?,
                _ => return Err(NotMade::Bad(GeomCause::OffCurve)),
            };
            at_parameter(basis, if *sense { start + t } else { start - t }, feet)
        }
        _ => {
            let g = curve(c)?;
            Ok(g.point(parameter(c, &g, t, feet)?))
        }
    }
}

/// The parameter the file counts `c` by at `p`, a point of it. Not of a trimmed curve or a
/// replica, on which a point alone starts another trim: that is refused.
fn own_parameter(c: &geom::Curve, p: Point3, feet: &mut Feet<'_>) -> Result<f64, NotMade> {
    match c {
        geom::Curve::SurfaceCurve { curve_3d, .. } => own_parameter(curve_3d, p, feet),
        geom::Curve::Trimmed { .. } | geom::Curve::Replica { .. } => {
            Err(NotMade::Bad(GeomCause::OffCurve))
        }
        _ => {
            let t = feet.at(&curve(c)?, p)?;
            let geom::Curve::Line { origin, vector } = c else {
                return Ok(t);
            };
            let along = vector_mm(vector).ok_or(NotMade::Bad(GeomCause::Placement))?;
            Ok((p - point(*origin)).dot(along) / along.dot(along))
        }
    }
}

/// The parameter of `g`, read from `under`, where the file names its parameter `t` (ISO
/// 10303-42): along a line's written vector, a conic's or a spline's own.
fn parameter(under: &geom::Curve, g: &Curve, t: f64, feet: &mut Feet<'_>) -> Result<f64, NotMade> {
    let off = NotMade::Bad(GeomCause::OffCurve);
    match under {
        geom::Curve::Line { origin, vector } => {
            let along = vector_mm(vector).ok_or(NotMade::Bad(GeomCause::Placement))?;
            feet.at(g, point(*origin) + along * t)
        }
        geom::Curve::Circle { .. }
        | geom::Curve::Ellipse { .. }
        | geom::Curve::Parabola { .. }
        | geom::Curve::Hyperbola { .. } => Ok(t),
        geom::Curve::BSpline(_) | geom::Curve::Polyline(_) => {
            let Curve::Nurbs(n) = curve(under)? else {
                return Err(off);
            };
            let over = n.domain();
            // A last digit past the end is the end.
            let slack = 1e-9 * over.length();
            if t >= over.min() - slack && t <= over.max() + slack {
                Ok(over.clamp_value(t))
            } else {
                Err(off)
            }
        }
        _ => Err(off),
    }
}

/// The piece of `g` from the parameter `ends[0]` to `ends[1]`, run up the parameter with `up`,
/// else down. Round a closed curve it may pass the start, a spline's then in two pieces; along
/// an open one the ends alone say the way.
pub(crate) fn between(g: Curve, ends: [f64; 2], up: bool, near: f64) -> Made {
    let [t1, t2] = ends;
    if matches!(g, Curve::Circle(_) | Curve::Ellipse(_)) {
        let t2 = wound(t1, t2, up).ok_or(NotMade::Bad(GeomCause::Trim))?;
        return one_way(g, t1, t2);
    }
    if let Curve::Nurbs(n) = &g {
        let (lo, hi) = (n.domain().min(), n.domain().max());
        let closed = (g.point(lo) - g.point(hi)).length() <= near;
        if closed && (if up { t1 >= t2 } else { t1 <= t2 }) {
            let (first, last) = if up { (hi, lo) } else { (lo, hi) };
            let mut round = Vec::new();
            for (from, to) in [(t1, first), (last, t2)] {
                if from != to {
                    round.extend(one_way(g.clone(), from, to)?);
                }
            }
            if round.is_empty() {
                return one_way(g, last, first);
            }
            return Ok(round);
        }
    }
    one_way(g, t1, t2)
}

/// The piece from `from` to `to`, whichever is greater.
fn one_way(g: Curve, from: f64, to: f64) -> Made {
    let run = piece(g, from.min(to), from.max(to))?;
    Ok(vec![if from <= to { run } else { run.turned() }])
}

fn piece(curve: Curve, lo: f64, hi: f64) -> Result<CurvePiece, NotMade> {
    match Extent1d::new(lo, hi) {
        Some(range) if lo < hi => Ok(CurvePiece { curve, range }),
        _ => Err(NotMade::Bad(GeomCause::Unbounded)),
    }
}

/// Whether `c` runs as the curve [`super::curve`] makes of it, which leaves out the trims: each
/// `TRIMMED_CURVE` against its basis turns it.
fn runs_as_made(mut c: &geom::Curve) -> bool {
    let mut same = true;
    loop {
        c = match c {
            geom::Curve::SurfaceCurve { curve_3d, .. } => curve_3d,
            geom::Curve::Trimmed { basis, sense, .. } => {
                same ^= !sense;
                basis
            }
            geom::Curve::Replica { parent, .. } => parent,
            _ => return same,
        };
    }
}

/// The piece of the edge on `c` between the points of its vertices, `up` its `same_sense`,
/// which is said of `c` as written.
pub(crate) fn edge(c: &geom::Curve, ends: [Point3; 2], up: bool, feet: &mut Feet<'_>) -> Made {
    let (g, _) = edge_curve(c)?;
    let ends = [feet.at(&g, ends[0])?, feet.at(&g, ends[1])?];
    between(g, ends, up == runs_as_made(c), feet.near)
}

/// Whether the search for a foot ended by the caller's stop.
pub(crate) fn stopped(e: &NotMade) -> bool {
    matches!(e, NotMade::Bad(GeomCause::Curve(CurveError::Stopped)))
}

// Written for solidcorex. Apache-2.0.
//! The path of a disc along curves that it is not swept along exactly: a part of an ellipse, or a
//! spline of degree 2 or 3.
//!
//! It is one or more runs, one after another, and each is smooth to its second derivative in the
//! parameter of its own curve. It is evaluated in plain numbers to make a wall, and as a range or a
//! Taylor model to prove things of a whole piece of it. What a number of the file is multiplied by is a
//! range that holds the exact one, so all are of the same curve.

use std::f64::consts::TAU;

use scx_curve::{Curve, Ellipse, Parabola};
use scx_num::fmath;
use scx_num::interval::Ivl;
use scx_num::ring::Ring;
use scx_num::taylor_model::Tm;
use scx_num::trig::Trig;
use scx_num::vector3d::{UnitVec3, Vec3};
use scx_nurbs::NurbsCurve;

use crate::geom::bounded::CurvePiece;

/// What a path is evaluated in.
pub(crate) trait Scalar: Ring {
    /// A number in `x`: all of them, or for a plain number the middle one.
    fn of(x: Ivl) -> Self;
    /// Its sine and cosine.
    fn sin_cos(self) -> (Self, Self);
}

impl Scalar for f64 {
    fn of(x: Ivl) -> Self {
        x.mid()
    }
    fn sin_cos(self) -> (Self, Self) {
        fmath::sin_cos(self)
    }
}

impl Scalar for Ivl {
    fn of(x: Ivl) -> Self {
        x
    }
    fn sin_cos(self) -> (Self, Self) {
        Trig::sin_cos(self)
    }
}

impl Scalar for Tm {
    fn of(x: Ivl) -> Self {
        Self::constant(x)
    }
    /// By the sums for the angle about its middle one `m`: `y` is what it is more than that. The
    /// series of its sine and cosine end at y⁹ and y¹⁰, and the next term bounds what they leave.
    fn sin_cos(self) -> (Self, Self) {
        let m = self.at(0.0).mid();
        let y = self.add_ivl(Ivl::from(-m));
        let far = Ivl::from(y.range().mag());
        let square = y * y;
        let one = Self::lift(1.0);
        let series = |over: &[f64]| {
            let step = |sum, by: &f64| one - square.scale(Ivl::from(1.0) / Ivl::from(*by)) * sum;
            over.iter().fold(one, step)
        };
        // far^n / n!
        let left = |n: u8| {
            let most = (1..=n).fold(Ivl::from(1.0), |p, k| p * far / Ivl::from(f64::from(k)));
            Ivl::new(-most.hi, most.hi)
        };
        let sin = y * series(&[72.0, 42.0, 20.0, 6.0]);
        let cos = series(&[90.0, 56.0, 30.0, 12.0, 2.0]);
        let (sin, cos) = (sin.with_rem(left(11)), cos.with_rem(left(12)));
        let (s, c) = Trig::sin_cos(Ivl::from(m));
        (sin.scale(c) + cos.scale(s), cos.scale(c) - sin.scale(s))
    }
}

/// `centre + x cos t + y sin t`.
struct Turn {
    centre: Vec3<Ivl>,
    x: Vec3<Ivl>,
    y: Vec3<Ivl>,
    /// The two semi-axes.
    axes: [f64; 2],
}

/// A polynomial of the parameter from `from` on, times `rate`: its factors for each power.
struct Powers {
    from: Ivl,
    rate: Ivl,
    factors: Vec<Vec3<Ivl>>,
}

/// What a piece of a path is a part of.
enum Of {
    Turn(Turn),
    Powers(Powers),
}

/// A piece of a run, between two parameters of its curve.
pub(crate) struct Piece {
    of: Of,
    pub(crate) span: [f64; 2],
}

/// Pieces of one curve that follow one another in its parameter, smooth to the second derivative.
pub(crate) struct Run {
    /// The curve (entity id).
    pub(crate) entity: u64,
    /// One at least.
    pub(crate) pieces: Vec<Piece>,
}

/// The path.
pub(crate) struct Way {
    pub(crate) runs: Vec<Run>,
    /// Whether it ends where it starts, and goes on there as it starts.
    pub(crate) closed: bool,
}

/// A piece that takes a disc no farther (mm) than this is left out: a cut next to a knot leaves such.
const TINY: f64 = 1e-8;

impl Way {
    /// The path along `parts`, each a piece of a curve and that curve's entity id, one after another:
    /// of an ellipse, a parabola, or a spline of degree 2 or 3 without weights that matter. Else the
    /// first that is of another kind.
    ///
    /// What takes the disc of `radius` no farther than [`TINY`] is left out, and those beside it go on
    /// over it. How far (mm) the disc is off for that at most is the second result.
    pub(crate) fn along<'a>(
        parts: impl IntoIterator<Item = (&'a CurvePiece, u64)>,
        radius: f64,
    ) -> Result<(Self, f64), u64> {
        let (mut runs, mut lost) = (Vec::new(), 0.0);
        let mut closed = false;
        for (part, entity) in parts {
            let made = Run::of(part, entity).ok_or(entity)?;
            closed = whole(part);
            for mut run in made {
                lost += run.without_tiny(radius);
                if !run.pieces.is_empty() {
                    runs.push(run);
                }
            }
        }
        // Another before it or after it is no way round.
        closed &= runs.len() == 1;
        Ok((Self { runs, closed }, lost))
    }

    /// Where it has a joint: at the start of each run but the first, and where it is closed of that too.
    /// How far (mm) the two ends are apart there, and the two ways.
    pub(crate) fn joints(&self) -> impl Iterator<Item = Joint> + '_ {
        let round = if self.closed { self.runs.last() } else { None };
        let before = round.into_iter().map(|run| (0, run));
        let all = before.chain(self.runs.iter().enumerate().map(|(k, run)| (k + 1, run)));
        all.filter_map(|(at, before)| Joint::between(before, self.runs.get(at)?, at))
    }

    /// The joint of its end with its start.
    pub(crate) fn ends(&self) -> Option<Joint> {
        Joint::between(self.runs.last()?, self.runs.first()?, 0)
    }
}

/// Where a run meets the one before.
pub(crate) struct Joint {
    /// Which run starts there.
    pub(crate) at: usize,
    pub(crate) gap: f64,
    /// The way before and after.
    pub(crate) ways: [UnitVec3; 2],
}

impl Joint {
    /// `None` where either stands still.
    fn between(before: &Run, after: &Run, at: usize) -> Option<Self> {
        let [p, v, _] = before.jet(before.span()[1])?;
        let [q, w, _] = after.jet(after.span()[0])?;
        Some(Self {
            at,
            gap: (q - p).length(),
            ways: [v.normalized()?, w.normalized()?],
        })
    }
}

/// Whether `part` is all of an ellipse.
fn whole(part: &CurvePiece) -> bool {
    matches!(part.curve, Curve::Ellipse(_))
        && (part.range.length() - TAU).abs() <= 4.0 * f64::EPSILON * TAU
}

/// How far (mm) any point of the disc of `radius` that faces along the spline `n` goes at most from
/// where it is at the parameter `at`, over no more than `of` of it either way, where there is so much.
/// `None` where that is not known: where the spline is no path of a [`Way`], or may stand still.
pub(crate) fn reach(n: &NurbsCurve<3>, at: f64, of: f64, radius: f64) -> Option<f64> {
    const PARTS: u32 = 16;
    let over = n.domain();
    let (lo, hi) = (
        (at - of).next_down().max(over.min()),
        (at + of).next_up().min(over.max()),
    );
    let (mut most, mut jumps) = (0.0_f64, 0.0);
    let mut before: Option<Vec3> = None;
    for piece in spans(n, [lo, hi])? {
        let [from, to] = piece.span.map(Ivl::from);
        let part =
            |k: u32| from + (to - from) * (Ivl::from(f64::from(k)) / Ivl::from(f64::from(PARTS)));
        for k in 0..PARTS {
            most = most.max(piece.rate(part(k).hull(part(k + 1)), radius)?);
        }
        let [start, end] = piece
            .span
            .map(|t| piece.jet(t)[1].normalized().map(UnitVec3::as_vec));
        if let Some(before) = before {
            jumps += (start? - before).length() * radius;
        }
        before = end;
    }
    Some((most * of + jumps).next_up())
}

/// The pieces of `n` between two of its parameters, one for each span. `None` where they are of no kind
/// that a [`Way`] is made of.
fn spans(n: &NurbsCurve<3>, [lo, hi]: [f64; 2]) -> Option<Vec<Piece>> {
    if !matches!(n.degree(), 2 | 3) {
        return None;
    }
    let knots = n.knots();
    let mut out = Vec::new();
    for at in n.knot_vector().span_indices() {
        let (Some(&from), Some(&to)) = (knots.get(at), knots.get(at + 1)) else {
            continue;
        };
        let span = [from.max(lo), to.min(hi)];
        if span[0] < span[1] {
            let of = Of::Powers(Powers::of_span(n, at)?);
            out.push(Piece { of, span });
        }
    }
    Some(out)
}

impl Run {
    /// The runs that `part`, a piece of the curve `#entity`, is: one but for a spline, where one ends at
    /// each knot that it is not smooth to its second derivative at.
    fn of(part: &CurvePiece, entity: u64) -> Option<Vec<Self>> {
        let CurvePiece { curve, range } = part;
        let span = [range.min(), range.max()];
        let of = match curve {
            Curve::Ellipse(e) => Of::Turn(Turn::of(e)),
            Curve::Parabola(p) => Of::Powers(Powers::of_parabola(p)),
            Curve::Nurbs(n) => {
                let mut runs: Vec<Self> = Vec::new();
                for piece in spans(n, span)? {
                    let smooth = n.knot_vector().multiplicity(piece.span[0]) + 2 <= n.degree();
                    match runs.last_mut().filter(|_| smooth) {
                        Some(run) => run.pieces.push(piece),
                        None => runs.push(Self {
                            entity,
                            pieces: vec![piece],
                        }),
                    }
                }
                return Some(runs);
            }
            _ => return None,
        };
        let pieces = vec![Piece { of, span }];
        Some(vec![Self { entity, pieces }])
    }

    /// Leaves out each piece that takes the disc of `radius` no farther than [`TINY`], and has the one
    /// before go on over it, or the next one start there. How far (mm) the disc is off for that at most.
    fn without_tiny(&mut self, radius: f64) -> f64 {
        let all = std::mem::take(&mut self.pieces);
        let (mut lost, mut from) = (0.0, None);
        for mut piece in all {
            let [lo, hi] = piece.span.map(Ivl::from);
            let long = piece
                .rate(lo.hull(hi), radius)
                .map(|rate| rate * (hi - lo).hi);
            if let Some(long) = long.filter(|long| *long <= TINY) {
                // As much of the one that goes on over it.
                lost += 2.0 * long;
                match self.pieces.last_mut() {
                    Some(before) => before.span[1] = piece.span[1],
                    None => from = from.or(Some(piece.span[0])),
                }
                continue;
            }
            if let Some(from) = from.take() {
                piece.span[0] = from;
            }
            self.pieces.push(piece);
        }
        lost
    }

    /// Whether two of its pieces meet at `t`, or it starts there.
    pub(crate) fn meets(&self, t: f64) -> bool {
        let at = self.pieces.binary_search_by(|p| p.span[0].total_cmp(&t));
        at.is_ok()
    }

    /// Where it starts and ends in its own parameter.
    pub(crate) fn span(&self) -> [f64; 2] {
        let first = self.pieces.first().map_or(f64::NAN, |p| p.span[0]);
        let last = self.pieces.last().map_or(f64::NAN, |p| p.span[1]);
        [first, last]
    }

    /// The piece that the parameter `t` is on, the later one where two meet.
    pub(crate) fn on(&self, t: f64) -> Option<&Piece> {
        let next = self.pieces.partition_point(|p| p.span[0] <= t);
        self.pieces.get(next.saturating_sub(1))
    }

    /// The point at `t` and the first two derivatives there.
    pub(crate) fn jet(&self, t: f64) -> Option<[Vec3; 3]> {
        Some(self.on(t)?.jet(t))
    }

    /// How much it bends at `t`: one over the radius of curvature.
    pub(crate) fn bend(&self, t: f64) -> f64 {
        let Some([_, v, a]) = self.jet(t) else {
            return f64::NAN;
        };
        let speed = v.length();
        v.cross(a).length() / (speed * speed * speed)
    }
}

impl Piece {
    /// The point at `t` and the first two derivatives there.
    pub(crate) fn jet<T: Scalar>(&self, t: T) -> [Vec3<T>; 3] {
        match &self.of {
            Of::Turn(turn) => turn.jet(t),
            Of::Powers(powers) => powers.jet(t),
        }
    }

    /// How far (mm) any point of the disc of `radius` that faces along it goes at most for one of the
    /// parameter, anywhere in `over`: as far as the path, and as the disc turns. `None` where it may stand
    /// still.
    fn rate(&self, over: Ivl, radius: f64) -> Option<f64> {
        let [_, v, a] = self.jet(over);
        let speed = v.norm();
        let rate = speed + Ivl::from(radius) * a.norm() / speed;
        (speed.lo > 0.0 && rate.is_finite()).then_some(rate.hi)
    }

    /// In how many parts [`Self::slowest`] looks at it.
    pub(crate) const PARTS: u8 = 64;

    /// The least speed on it: 0 where it is not known to be more, as at a cusp.
    pub(crate) fn slowest(&self) -> f64 {
        let [lo, hi] = self.span.map(Ivl::from);
        let all = Ivl::from(f64::from(Self::PARTS));
        let at = |k: u8| lo + (hi - lo) * (Ivl::from(f64::from(k)) / all);
        let speed = |k: u8| {
            let [_, v, _] = self.jet(at(k).hull(at(k + 1)));
            let speed = v.norm();
            if speed.is_finite() {
                speed.lo.max(0.0)
            } else {
                0.0
            }
        };
        (0..Self::PARTS).map(speed).fold(f64::INFINITY, f64::min)
    }

    /// The least radius of curvature on it, where that is known in closed form.
    ///
    /// Between the ends of its two axes that of an ellipse goes one way: it is least at an end of
    /// the long axis, or where the path ends short of one.
    pub(crate) fn tightest(&self) -> Option<f64> {
        let Of::Turn(Turn { axes: [a, b], .. }) = self.of else {
            return None;
        };
        let [lo, hi] = self.span;
        let quarter = std::f64::consts::FRAC_PI_2;
        // The first end of the long axis on the way or past it.
        let phase = if a >= b { 0.0 } else { quarter };
        let turns = ((lo - phase) / (2.0 * quarter)).ceil();
        if phase + turns * 2.0 * quarter <= hi {
            return Some(a.min(b) * a.min(b) / a.max(b));
        }
        let at = |t: f64| {
            let (s, c) = fmath::sin_cos(t);
            let speed = fmath::hypot(a * s, b * c);
            speed * speed * speed / (a * b)
        };
        Some(at(lo).min(at(hi)))
    }
}

impl Powers {
    /// A parabola, which runs evenly along its tangent at the vertex.
    fn of_parabola(p: &Parabola) -> Self {
        let frame = p.frame();
        let focal = Ivl::from(p.focal().mm());
        let across = Ivl::from(2.0) * focal * Ivl::from(p.sense().sign());
        let along = |axis: Vec3, by: Ivl| axis.map(|a| Ivl::from(a) * by);
        Self {
            from: Ivl::from(0.0),
            rate: Ivl::from(1.0),
            factors: vec![
                frame.origin().to_vec().map(Ivl::from),
                along(frame.y().as_vec(), across),
                along(frame.x().as_vec(), focal),
            ],
        }
    }

    /// The span of `n` that the knot `at` starts. `None` where it has weights that are not all the same.
    ///
    /// The points of the span alone are the values of its polar form at so many of its first knot and so
    /// many of its last, and the factors are their differences.
    fn of_span(n: &NurbsCurve<3>, at: usize) -> Option<Self> {
        let uneven = |w: &[f64]| {
            w.windows(2)
                .any(|w| matches!(w, [a, b] if a.total_cmp(b).is_ne()))
        };
        if n.weights().is_some_and(uneven) {
            return None;
        }
        let degree = n.degree();
        let knots = n.knots();
        let knot = |k: usize| knots.get(k).map(|k| Ivl::from(*k));
        let [lo, hi] = [knot(at)?, knot(at + 1)?];
        let first = at.checked_sub(degree)?;
        let near = n.points().get(first..=at)?;
        let near: Vec<Vec3<Ivl>> = near
            .iter()
            .map(|p| Vec3::from_array(p.map(Ivl::from)))
            .collect();
        let polar = |last: usize| {
            let mut d = near.clone();
            for round in 1..=degree {
                let t = if round > degree - last { hi } else { lo };
                let mut next = Vec::with_capacity(d.len());
                for (i, pair) in d.windows(2).enumerate() {
                    let &[p, q] = pair else { return None };
                    let from = knot(first + round + i)?;
                    let to = knot(at + 1 + i)?;
                    let part = (t - from) / (to - from);
                    next.push(p + (q - p) * part);
                }
                d = next;
            }
            d.first().copied()
        };
        let mut row: Vec<Vec3<Ivl>> = (0..=degree).map(polar).collect::<Option<_>>()?;
        // The differences of the points, times how many ways there are to take so many of the degree.
        let (mut factors, mut ways) = (Vec::with_capacity(row.len()), 1.0);
        let mut left = f64::from(u32::try_from(degree).ok()?);
        let mut taken = 1.0;
        while let Some(&first) = row.first() {
            factors.push(first * Ivl::from(ways));
            row = row
                .windows(2)
                .filter_map(|w| Some(*w.get(1)? - *w.first()?))
                .collect();
            ways = ways * left / taken;
            left -= 1.0;
            taken += 1.0;
        }
        Some(Self {
            from: lo,
            rate: Ivl::from(1.0) / (hi - lo),
            factors,
        })
    }

    fn jet<T: Scalar>(&self, t: T) -> [Vec3<T>; 3] {
        let rate = T::of(self.rate);
        let u = (t - T::of(self.from)) * rate;
        let none = Vec3::new(T::lift(0.0), T::lift(0.0), T::lift(0.0));
        // By Horner's rule: the value, its first derivative, and half its second.
        let (mut p, mut v, mut a) = (none, none, none);
        for factor in self.factors.iter().rev() {
            a = a * u + v;
            v = v * u + p;
            p = p * u + factor.map(T::of);
        }
        [p, v * rate, a * (rate * rate * T::lift(2.0))]
    }
}

impl Turn {
    fn jet<T: Scalar>(&self, t: T) -> [Vec3<T>; 3] {
        let Self { centre, x, y, .. } = self;
        let [centre, x, y] = [centre, x, y].map(|v| v.map(T::of));
        let (s, c) = t.sin_cos();
        let out = x * c + y * s;
        [centre + out, y * c - x * s, out * T::lift(-1.0)]
    }

    fn of(e: &Ellipse) -> Self {
        let frame = e.frame();
        let along = |axis: Vec3, by: f64| axis.map(|a| Ivl::from(a) * Ivl::from(by));
        let axes = [e.semi_x().mm(), e.semi_y().mm()];
        Self {
            centre: frame.origin().to_vec().map(Ivl::from),
            x: along(frame.x().as_vec(), axes[0]),
            y: along(frame.y().as_vec(), axes[1] * e.sense().sign()),
            axes,
        }
    }
}

/// The parameters from `lo` to `hi` as a Taylor model.
pub(crate) fn over([lo, hi]: [f64; 2]) -> Tm {
    let [lo, hi] = [lo, hi].map(Ivl::from);
    let half = Ivl::from(0.5);
    Tm::from_poly(&[(lo + hi) * half, (hi - lo) * half], Ivl::from(0.0))
}

/// `v` as long as one, where it is proved to be longer than nothing.
pub(crate) fn unit(v: &Vec3<Tm>) -> Option<Vec3<Tm>> {
    let v = *v;
    let square = v.dot(v);
    square
        .range()
        .is_positive()
        .then(|| v * square.sqrt_tm().recip())
}

/// Whether `f` is proved to be more than nothing everywhere. Its range is bounded term by term, which
/// is too far off where it has a low minimum: there it is bounded on a small part of it at a time, by
/// the terms about the middle of that.
pub(crate) fn is_positive(f: &Tm) -> bool {
    const PARTS: u32 = 32;
    let part = |k: u32| {
        let half = 1.0 / f64::from(PARTS);
        let at = Tm::from_points(&[f64::from(2 * k + 1) * half - 1.0, half]);
        let sum = Tm::constant(Ivl::from(0.0));
        let sum = f.c.iter().rev().fold(sum, |sum, c| (sum * at).add_ivl(*c));
        sum.with_rem(f.rem).range().is_positive()
    };
    f.range().is_positive() || (0..PARTS).all(part)
}

#[cfg(test)]
mod tests {
    use scx_nurbs::KnotVector;

    use super::*;

    /// Each span of a spline is the spline: at its ends and between them, with its derivatives, and in
    /// plain numbers as in ranges.
    #[test]
    fn a_span_is_the_spline_there() {
        let points = [
            [0.0, 1.0, 2.0],
            [3.0, -1.0, 0.5],
            [4.0, 5.0, 1.0],
            [7.0, 2.0, -3.0],
            [9.0, 4.0, 4.0],
            [12.0, 0.0, 1.0],
        ];
        for (degree, knots) in [
            (2, vec![1.0, 1.0, 1.0, 1.5, 3.0, 3.5, 5.0, 5.0, 5.0]),
            (3, vec![1.0, 1.0, 1.0, 1.0, 1.5, 3.0, 5.0, 5.0, 5.0, 5.0]),
            (3, vec![1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 5.0, 5.0, 5.0, 5.0]),
        ] {
            let knots = KnotVector::new(degree, knots).unwrap();
            let n = NurbsCurve::new(knots, points.to_vec(), None).unwrap();
            let curve = Curve::Nurbs(std::sync::Arc::new(n.clone()));
            for at in n.knot_vector().span_indices() {
                let powers = Powers::of_span(&n, at).unwrap();
                let (lo, hi) = (n.knots()[at], n.knots()[at + 1]);
                for k in 0..=8 {
                    let t = lo + (hi - lo) * f64::from(k) / 8.0;
                    let [p, v, _] = powers.jet(t);
                    assert!(p.to_point().distance(curve.point(t)) < 1e-13, "{t}");
                    let h = 1e-5;
                    let [[from, v0, _], [to, v1, _]] = [t - h, t + h].map(|t| powers.jet(t));
                    let [_, _, a] = powers.jet(t);
                    assert!(((to - from) / (2.0 * h) - v).length() < 1e-7, "{t}");
                    assert!(((v1 - v0) / (2.0 * h) - a).length() < 1e-7, "{t}");
                    let [held, _, _] = powers.jet(Ivl::from(t));
                    for (held, p) in held.to_array().into_iter().zip(p.to_array()) {
                        assert!(held.lo <= p && p <= held.hi && held.hi - held.lo < 1e-11);
                    }
                }
            }
        }
    }

    /// A square with a low minimum off its middle is told from one that touches nothing.
    #[test]
    fn a_low_minimum_is_more_than_nothing() {
        let x = Tm::from_points(&[0.3, 1.0]);
        for (more, is) in [(1.0, true), (1e-2, true), (0.0, false), (-1e-9, false)] {
            assert_eq!(is_positive(&(x * x).add_ivl(Ivl::from(more))), is, "{more}");
        }
    }

    /// The sine and the cosine of a range of angles hold those of each of them, and by no more than a few
    /// roundings of the angle where the range is as long as a wall is between two stations.
    #[test]
    fn a_sine_holds_all_of_its_angles() {
        for (lo, hi, wide) in [
            (0.0, 0.05, 1e-15),
            (-7.0, -6.2, 1e-9),
            (100.0, 100.4, 1e-12),
        ] {
            let (sin, cos) = over([lo, hi]).sin_cos();
            for k in 0..=64 {
                let u = f64::from(k) / 32.0 - 1.0;
                let t = f64::midpoint(lo, hi) + u * (hi - lo) / 2.0;
                let (s, c) = fmath::sin_cos(t);
                for (of, at) in [(sin, s), (cos, c)] {
                    let held = of.at(u);
                    assert!(held.lo <= at + 1e-15 && at - 1e-15 <= held.hi, "{t}");
                    assert!(held.hi - held.lo < wide + 1e-14, "{t}: {held:?}");
                }
            }
        }
    }
}

// Written for solidcorex. Apache-2.0.
//! A curve run by the square of its parameter from an end, as the curve it runs along (row
//! `PF9133`): `C(t) = Q(u^2)`, `u` the share of the way from that end, has no speed there, and
//! `Q`, of half the degree, is the same points in the same order at an even pace, with a speed
//! at the end and a continuation past it. `C` itself, continued past the end, comes back along
//! itself.

use scx_num::interval::Ivl;

use crate::bezier::{HomogeneousSpan, bezier_spans, binomial};
use crate::proportion::CurveEnd;
use crate::{KnotVector, NurbsCurve};

impl<const D: usize> NurbsCurve<D> {
    /// The curve `Q` with `C(t) = Q(u^2)`, `u` the share of the domain from `end` to `t`, on
    /// this curve's domain, and a bound on how far the two stand apart at any `t`: where the
    /// bound is at most `within`. `Q` ends at this curve's end points bit for bit. Read for a
    /// clamped curve of one span and degree 4 or more (below that `Q` is a line); `None` for
    /// every other curve, and one that is no such square within `within`.
    ///
    /// `Q`'s points are read from the even powers of `u`. The bound is of the points as
    /// rounded: the composition is written back in this curve's own Bernstein basis in
    /// intervals and set against its control points, so the odd powers and every rounding
    /// count in it.
    #[must_use]
    pub fn run_by_square(&self, end: CurveEnd, within: f64) -> Option<(Self, f64)> {
        let p = self.degree();
        let q = p / 2;
        if q < 2 {
            return None;
        }
        let [span] = <[HomogeneousSpan<D>; 1]>::try_from(bezier_spans(self)?).ok()?;
        let mut from_end = span;
        if end == CurveEnd::End {
            from_end.reverse();
        }
        let mut points = halved(&from_end, q)?;
        let apart = apart(&from_end, &points)?;
        if apart.is_nan() || apart > within {
            return None;
        }
        if end == CurveEnd::End {
            points.reverse();
        }
        let (lo, hi) = (self.domain().min(), self.domain().max());
        let knots = KnotVector::new(q, [vec![lo; q + 1], vec![hi; q + 1]].concat()).ok()?;
        let curve = if self.weights().is_some() {
            let (weighted, weights) = points.into_iter().unzip();
            Self::from_homogeneous(knots, weighted, weights)
        } else {
            Self::new(knots, points.into_iter().map(|x| x.0).collect(), None)
        };
        Some((curve.ok()?, apart))
    }
}

/// `(-1)^k`.
const fn sign(k: usize) -> f64 {
    if k.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// The Bernstein points of degree `q` in `s` whose powers `s^j` are the powers `u^(2j)` of the
/// Bezier points `h` in `u`; the end points are `h`'s own.
fn halved<const D: usize>(h: &HomogeneousSpan<D>, q: usize) -> Option<HomogeneousSpan<D>> {
    let p = h.len().checked_sub(1)?;
    let mut powers: HomogeneousSpan<D> = Vec::with_capacity(q + 1);
    for k in (0..=q).map(|j| 2 * j) {
        let mut sum = ([0.0; D], 0.0);
        for (i, (x, w)) in h.iter().enumerate().take(k + 1) {
            let f = binomial(p, k)? * sign(k - i) * binomial(k, i)?;
            sum.0.iter_mut().zip(x).for_each(|(s, x)| *s += f * x);
            sum.1 += f * w;
        }
        powers.push(sum);
    }
    let mut out: HomogeneousSpan<D> = Vec::with_capacity(q + 1);
    out.push(*h.first()?);
    for i in 1..q {
        let mut sum = ([0.0; D], 0.0);
        for (j, (x, w)) in powers.iter().enumerate().take(i + 1) {
            let f = binomial(i, j)? / binomial(q, j)?;
            sum.0.iter_mut().zip(x).for_each(|(s, x)| *s += f * x);
            sum.1 += f * w;
        }
        out.push(sum);
    }
    out.push(*h.last()?);
    Some(out)
}

/// At most how far `Q(u^2)` stands from the Bezier curve `h` in `u`, `Q` the Bezier curve
/// `points`: with `A / w` and `A' / w'` the two, `A / w - A' / w' = (A - A' - Q (w - w')) / w`,
/// each difference at most its largest Bernstein coefficient. `None` where a weight is not
/// positive.
fn apart<const D: usize>(h: &HomogeneousSpan<D>, points: &HomogeneousSpan<D>) -> Option<f64> {
    let (p, q) = (h.len().checked_sub(1)?, points.len().checked_sub(1)?);
    let least = h.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
    if !(least > 0.0 && points.iter().all(|x| x.1 > 0.0)) {
        return None;
    }
    // the powers of `s`, each `u^(2j)`
    let mut powers = Vec::with_capacity(q + 1);
    for j in 0..=q {
        let mut sum = ([Ivl::from(0.0); D], Ivl::from(0.0));
        for (i, (x, w)) in points.iter().enumerate().take(j + 1) {
            let f = Ivl::from(binomial(q, j)? * sign(j - i) * binomial(j, i)?);
            for (s, &x) in sum.0.iter_mut().zip(x) {
                *s = *s + f * Ivl::from(x);
            }
            sum.1 = sum.1 + f * Ivl::from(*w);
        }
        powers.push(sum);
    }
    let (mut off, mut heavy) = ([0.0_f64; D], 0.0_f64);
    for (i, (x, w)) in h.iter().enumerate() {
        let mut left = (x.map(Ivl::from), Ivl::from(*w));
        for (j, (y, v)) in powers.iter().enumerate().take(i / 2 + 1) {
            let f = Ivl::from(binomial(i, 2 * j)?) / Ivl::from(binomial(p, 2 * j)?);
            for (s, &y) in left.0.iter_mut().zip(y) {
                *s = *s - f * y;
            }
            left.1 = left.1 - f * *v;
        }
        for (o, s) in off.iter_mut().zip(left.0) {
            *o = o.max(s.mag());
        }
        heavy = heavy.max(left.1.mag());
    }
    // each coordinate of `Q` lies among its control points'
    let mut sum = Ivl::from(0.0);
    for (k, &o) in off.iter().enumerate() {
        let mut far = 0.0_f64;
        for (x, w) in points {
            far = far.max((Ivl::from(*x.get(k)?) / Ivl::from(*w)).mag());
        }
        let d = Ivl::from(o) + Ivl::from(far) * Ivl::from(heavy);
        sum = sum + d * d;
    }
    Some((sum.sqrt() / Ivl::from(least)).hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Approach;
    use scx_num::fmath;
    use scx_num::tol::scaled_zero;

    /// The Bezier points in `u` of `Q(u^2) + lift u^3`, `Q` the homogeneous points `h`, over
    /// `[2, 5]`, from its end where `end` is.
    fn squared(h: [[f64; 4]; 3], lift: [f64; 4], end: CurveEnd) -> NurbsCurve<3> {
        let [a, b, c] = h;
        let at = |f: [f64; 4]| -> [f64; 4] {
            core::array::from_fn(|i| {
                let (p1, p2) = (2.0 * (b[i] - a[i]), a[i] - 2.0 * b[i] + c[i]);
                f[0] * a[i] + f[1] * p1 + f[2] * lift[i] + f[3] * p2
            })
        };
        let mut b = [
            at([1.0, 0.0, 0.0, 0.0]),
            at([1.0, 0.0, 0.0, 0.0]),
            at([1.0, 1.0 / 6.0, 0.0, 0.0]),
            at([1.0, 0.5, 0.25, 0.0]),
            at([1.0, 1.0, 1.0, 1.0]),
        ];
        if end == CurveEnd::End {
            b.reverse();
        }
        let knots = KnotVector::new(4, [vec![2.0; 5], vec![5.0; 5]].concat()).unwrap();
        let weighted = b.iter().map(|x| [x[0], x[1], x[2]]).collect();
        NurbsCurve::from_homogeneous(knots, weighted, b.iter().map(|x| x[3]).collect()).unwrap()
    }

    /// A quarter circle of radius 10 about `(100, 0, 7)`, homogeneous.
    fn quarter() -> [[f64; 4]; 3] {
        let w = core::f64::consts::FRAC_1_SQRT_2;
        [
            [110.0, 0.0, 7.0, 1.0],
            [110.0 * w, 10.0 * w, 7.0 * w, w],
            [100.0, 10.0, 7.0, 1.0],
        ]
    }

    #[test]
    fn a_curve_run_by_a_square_is_read_as_the_curve_it_runs_along() {
        for end in [CurveEnd::Start, CurveEnd::End] {
            let c = squared(quarter(), [0.0; 4], end);
            let (even, apart) = c.run_by_square(end, scaled_zero([110.0])).unwrap();
            assert_eq!(even.degree(), 2);
            assert_eq!(even.domain(), c.domain());
            assert_eq!(even.points().first(), c.points().first());
            assert_eq!(even.points().last(), c.points().last());
            for i in 0..=16 {
                let u = f64::from(i) / 16.0;
                let (t, s) = match end {
                    CurveEnd::Start => (2.0 + 3.0 * u, 2.0 + 3.0 * u * u),
                    CurveEnd::End => (5.0 - 3.0 * u, 5.0 - 3.0 * u * u),
                };
                let (x, y) = (
                    c.point(t, Approach::Above).unwrap(),
                    even.point(s, Approach::Above).unwrap(),
                );
                let d: f64 = x.iter().zip(&y).map(|(a, b)| (a - b) * (a - b)).sum();
                // the two readings' own roundings beside the bound
                assert!(d.sqrt() <= apart + 1e-13, "{end:?} {i}: {}", d.sqrt());
                let r = fmath::hypot(x[0] - 100.0, x[1]);
                assert!((r - 10.0).abs() < 1e-12);
            }
            // from its other end it is no square
            let other = match end {
                CurveEnd::Start => CurveEnd::End,
                CurveEnd::End => CurveEnd::Start,
            };
            assert!(c.run_by_square(other, 1e-6).is_none());
        }
    }

    #[test]
    fn an_odd_power_counts_in_the_bound() {
        let c = squared(quarter(), [0.0, 0.0, 1e-9, 0.0], CurveEnd::Start);
        assert!(c.run_by_square(CurveEnd::Start, 1e-10).is_none());
        let (_, apart) = c.run_by_square(CurveEnd::Start, 1e-8).unwrap();
        assert!((1e-10..1e-8).contains(&apart), "{apart}");
    }
}

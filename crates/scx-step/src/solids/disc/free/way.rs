// Written for solidcorex. Apache-2.0.
//! The path of a disc, in the parameter of the curve that it is a part of.
//!
//! It is evaluated in plain numbers to make a wall, and as a range or a Taylor model to prove things
//! of a whole piece of it. What a number of the file is multiplied by is a range that holds the exact
//! one, so all are of the same curve.

use scx_curve::{Curve, Ellipse};
use scx_num::fmath;
use scx_num::interval::Ivl;
use scx_num::ring::Ring;
use scx_num::taylor_model::Tm;
use scx_num::trig::Trig;
use scx_num::vector3d::Vec3;

use crate::geom::bounded::CurvePiece;

/// What a path is evaluated in.
pub(super) trait Scalar: Ring {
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

/// The path, between two parameters of its curve.
pub(in super::super) struct Way {
    of: Turn,
    pub(super) span: [f64; 2],
}

impl Way {
    /// The path that `piece` is, where it is a part of an ellipse.
    pub(in super::super) fn of(piece: &CurvePiece) -> Option<Self> {
        let Curve::Ellipse(e) = &piece.curve else {
            return None;
        };
        Some(Self {
            of: Turn::of(e),
            span: [piece.range.min(), piece.range.max()],
        })
    }

    /// The point at `t` and the first two derivatives there.
    pub(super) fn jet<T: Scalar>(&self, t: T) -> [Vec3<T>; 3] {
        let Turn { centre, x, y, .. } = &self.of;
        let [centre, x, y] = [centre, x, y].map(|v| v.map(T::of));
        let (s, c) = t.sin_cos();
        let out = x * c + y * s;
        [centre + out, y * c - x * s, out * T::lift(-1.0)]
    }

    /// The least radius of curvature on it.
    ///
    /// Between the ends of its two axes that of an ellipse goes one way: it is least at an end of
    /// the long axis, or where the path ends short of one.
    pub(super) fn bend(&self) -> f64 {
        let [a, b] = self.of.axes;
        let [lo, hi] = self.span;
        let quarter = std::f64::consts::FRAC_PI_2;
        // The first end of the long axis on the way or past it.
        let phase = if a >= b { 0.0 } else { quarter };
        let turns = ((lo - phase) / (2.0 * quarter)).ceil();
        if phase + turns * 2.0 * quarter <= hi {
            return a.min(b) * a.min(b) / a.max(b);
        }
        let at = |t: f64| {
            let (s, c) = fmath::sin_cos(t);
            let speed = fmath::hypot(a * s, b * c);
            speed * speed * speed / (a * b)
        };
        at(lo).min(at(hi))
    }
}

impl Turn {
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
pub(super) fn over([lo, hi]: [f64; 2]) -> Tm {
    let [lo, hi] = [lo, hi].map(Ivl::from);
    let half = Ivl::from(0.5);
    Tm::from_poly(&[(lo + hi) * half, (hi - lo) * half], Ivl::from(0.0))
}

/// `v` as long as one, where it is proved to be longer than nothing.
pub(super) fn unit(v: &Vec3<Tm>) -> Option<Vec3<Tm>> {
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
pub(super) fn is_positive(f: &Tm) -> bool {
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
    use super::*;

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

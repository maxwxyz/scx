// Written for solidcorex. Apache-2.0.
//! Sums that say how far they may be off, by the error of what is added and by their own rounding:
//! those a file states ([`crate::write::Validation`]) and those its figures are held against.

use scx_num::vector3d::{Point3, Vec3};

/// A sum of estimates, and how far it may be off: by the error of each and by its own rounding.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Total {
    pub value: f64,
    pub error: f64,
}

impl Total {
    /// Adds `times` times the estimate `x`.
    pub(crate) fn add(&mut self, times: f64, x: f64, error: f64) {
        let x = times * x;
        self.value += x;
        // Each of the two is half of this off at most; the rest is for the error's own rounding.
        self.error += times * error + f64::EPSILON * (x.abs() + self.value.abs());
    }
}

/// The volume or the area of some bodies or faces, or the number of some points, and its first
/// moment about a reference.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Moment {
    pub amount: Total,
    first: [Total; 3],
    /// Whether there is any body or face.
    any: bool,
}

impl Moment {
    /// Adds `times` times an amount and its moment, each with its error estimate.
    pub(crate) fn add(&mut self, times: f64, amount: [f64; 2], first: [Vec3; 2]) {
        self.amount.add(times, amount[0], amount[1]);
        let [x, error] = first.map(|v| [v.x, v.y, v.z]);
        for (sum, (x, error)) in self.first.iter_mut().zip(x.into_iter().zip(error)) {
            sum.add(times, x, error);
        }
        self.any = true;
    }

    /// Adds a point that may be off by `error` on each axis: the centroid of points is their mean.
    pub(crate) fn point(&mut self, at: Point3, error: f64) {
        self.add(1.0, [1.0, 0.0], [at.to_vec(), Vec3::splat(error)]);
    }

    /// The amount; `None` for no face.
    pub(crate) fn value(&self) -> Option<f64> {
        self.any.then_some(self.amount.value)
    }

    /// The centroid, `about` being the reference, and how far it may be off; `None` for no amount.
    pub(crate) fn centroid(&self, about: Point3) -> Option<([f64; 3], f64)> {
        let Total { value, error } = self.amount;
        if value.is_nan() || value <= 0.0 {
            return None;
        }
        let axis = |sum: Total, about: f64| {
            let from = sum.value / value;
            let at = about + from;
            let off = (sum.error + from.abs() * error) / (value - error);
            (at, off + f64::EPSILON * (from.abs() + at.abs()))
        };
        let [x, y, z] = self.first;
        let [x, y, z] = [axis(x, about.x), axis(y, about.y), axis(z, about.z)];
        let off = if error < value {
            Vec3::new(x.1, y.1, z.1).length()
        } else {
            f64::INFINITY
        };
        Some(([x.0, y.0, z.0], off))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// What rounding alone takes is in the errors, those of the integrals being zero: 1 of the sum
    /// of 1e16, 1 and -1e16, and a third of a centroid at 1e16 and a third.
    #[test]
    fn what_rounding_takes_is_in_the_errors() {
        let mut sum = Total::default();
        for x in [1e16, 1.0, -1e16] {
            sum.add(1.0, x, 0.0);
        }
        let off = (sum.value - 1.0).abs();
        assert!(off > 0.5 && off <= sum.error, "{off} {}", sum.error);

        let mut third = Moment::default();
        third.add(1.0, [3.0, 0.0], [Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO]);
        let (at, error) = third.centroid(Point3::new(1e16, 0.0, 0.0)).unwrap();
        let off = (at[0] - 1e16 - 1.0 / 3.0).abs();
        assert!(off > 0.1 && off <= error, "{off} {error}");
    }
}

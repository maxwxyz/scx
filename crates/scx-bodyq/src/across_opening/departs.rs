// Written for solidcorex. Apache-2.0.
//! How a line or circle leaves a face it touches at a known place: that it does not come back to
//! the face's surface over a stretch from there, proved on enclosures. A crossing's end strips are
//! read so, since no distance tells a second touch from the known one beside it.
//!
//! The face's parameters are cut into cells, and those whose boxes stand off the stretch's box
//! are dropped. The cells left must make one box `D` that holds the known place (or one on each
//! side of a closed surface's cut there). With `c` the
//! curve and `S` the surface, `S(u, v) - c(t)` is then one to one over `D` and the stretch where
//! the interval determinant `(S_u x S_v) . c'` is clear of 0: by the mean value theorem taken in
//! each coordinate, the difference of two of its values is a matrix out of the enclosure times the
//! difference of the arguments, and no such matrix is singular. So the known touch is the only one.
//!
//! A carrying face ([`Meets::Along`]) runs on under the stretch, and no determinant is clear of 0.
//! It is proved a graph over its tangent plane over `D`, no further from the stretch than the
//! tolerance: it can reach the stretch only over one of its own edges.

use scx_brep::Face;
use scx_curve::Curve;
use scx_num::budget::{Budget, Stop};
use scx_num::extent2d::Extent2d;
use scx_num::extent3d::Extent3d;
use scx_num::interval::{Ivl, norm3_upper};
use scx_num::jet::SurfaceJet;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::Approach;
use scx_surface::Surface;

use super::curve_box;
use crate::error::BodyqError;

/// Cells one proof reads at most, and those it may be left with.
const CELLS: usize = 4096;
const LEFT: usize = 64;
/// Newton steps to the known place.
const STEPS: usize = 12;

/// How the face meets the curve at the known place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Meets {
    /// The curve crosses it.
    Across,
    /// The curve runs on along it.
    Along,
}

/// A stretch of a line or circle that starts at a known place of a face.
pub(super) struct Strip<'a> {
    pub(super) curve: &'a Curve,
    /// Its parameter at the known place, and the place.
    pub(super) from: f64,
    pub(super) place: Point3,
    /// Its signed length in the parameter at most.
    pub(super) most: f64,
    pub(super) tol: f64,
}

impl Strip<'_> {
    /// The longest of the strip's halvings the proof holds over; `None` where it holds over none.
    pub(super) fn clear_of(
        &self,
        f: Face<'_>,
        how: Meets,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Result<Option<f64>, BodyqError> {
        let Some(uv) = f.uv_cover() else {
            return Ok(None);
        };
        let mut long = self.most;
        loop {
            let (a, b) = (self.from, self.from + long);
            let (lo, hi) = (a.min(b), a.max(b));
            let Some(bx) = curve_box(self.curve, lo, hi).and_then(|x| x.expanded(self.tol)) else {
                return Ok(None);
            };
            // (a strip no longer than the tolerance tells nothing)
            if bx.max_length() < 4.0 * self.tol {
                return Ok(None);
            }
            if let Some(parts) = about(f.surface(), uv, bx, budget, stop)?
                && !parts.is_empty()
                && parts
                    .into_iter()
                    .all(|d| self.holds(f.surface(), d, [lo, hi], how) == Some(true))
            {
                return Ok(Some(long.abs()));
            }
            long *= 0.5;
        }
    }

    /// The parameters over `about` of the known place.
    fn place_in(&self, s: &Surface, about: Extent2d) -> Option<Point2> {
        let mut at = about.mid();
        for _ in 0..STEPS {
            let jet: SurfaceJet<Vec3, 1> = s.jet(at, [Approach::Above; 2]);
            let (p, a, b) = (jet.get(0, 0)?, jet.get(1, 0)?, jet.get(0, 1)?);
            let d = self.place - Point3::ORIGIN - p;
            let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b));
            let det = aa * bb - ab * ab;
            let (x, y) = (d.dot(a), d.dot(b));
            let step = Point2::new(
                at.x + (x * bb - y * ab) / det,
                at.y + (y * aa - x * ab) / det,
            );
            if !(step.x.is_finite() && step.y.is_finite()) {
                return None;
            }
            at = about.clamp_point(step);
        }
        (s.point(at).distance(self.place) <= 2.0 * self.tol).then_some(at)
    }

    /// Whether the proof holds over `about` and `[lo, hi]`; `None` where it cannot be read.
    fn holds(&self, s: &Surface, about: Extent2d, [lo, hi]: [f64; 2], how: Meets) -> Option<bool> {
        let at = self.place_in(s, about)?;
        let (su, sv) = partials(s, about)?;
        let normal = su.cross(sv);
        let [along] = self.curve.enclose_jet_over(lo, hi).d;
        if how == Meets::Across {
            return Some(clear_of_zero(normal.dot(along)));
        }
        let n = s.normal(at, [Approach::Above; 2])?.as_vec();
        let up = Vec3::new(Ivl::from(n.x), Ivl::from(n.y), Ivl::from(n.z));
        let rise = normal.dot(up);
        if !clear_of_zero(rise) {
            return Some(false);
        }
        let mag = |v: Vec3<Ivl>| norm3_upper([v.x.mag(), v.y.mag(), v.z.mag()]);
        // the surface's slope over the plane, then how far it and the curve part over the strip
        let slope = mag(normal.cross(up)) / rise.mig();
        let apart = (hi - lo) * (along.dot(up).mag() + mag(along) * slope);
        Some(apart <= self.tol)
    }
}

/// Boxes of parameters, apart, off which the surface over `uv` stays clear of `bx`; `None`
/// where the work allowed does not find them. More than one where the known place lies on a
/// closed surface's cut: each side of the cut then has it.
fn about(
    s: &Surface,
    uv: Extent2d,
    bx: Extent3d,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Option<Vec<Extent2d>>, BodyqError> {
    let fine = bx.max_length();
    let mut open = vec![(uv, 0_u32)];
    let mut left: Vec<Extent2d> = Vec::new();
    let mut read = 0;
    while let Some((r, depth)) = open.pop() {
        stop.check()?;
        budget.charge(1)?;
        read += 1;
        if read > CELLS || left.len() > LEFT {
            return Ok(None);
        }
        let Some(b) = s.box_over(r) else {
            return Ok(None);
        };
        if b.are_disjoint(&bx, 0.0) {
            continue;
        }
        if b.max_length() <= fine || depth >= 100 {
            left.push(r);
            continue;
        }
        let (lo, hi, m) = (r.min(), r.max(), r.mid());
        let halves = if depth.is_multiple_of(2) {
            [[lo.x, lo.y, m.x, hi.y], [m.x, lo.y, hi.x, hi.y]]
        } else {
            [[lo.x, lo.y, hi.x, m.y], [lo.x, m.y, hi.x, hi.y]]
        };
        for [a, b, c, d] in halves {
            let Some(h) = Extent2d::from_bounds(a, b, c, d) else {
                return Ok(None);
            };
            open.push((h, depth + 1));
        }
    }
    // the cells joined where they touch, until those left apart are apart
    let mut parts: Vec<Extent2d> = Vec::new();
    while let Some(mut r) = left.pop() {
        while let Some(i) = parts.iter().position(|p| !p.are_disjoint(&r, 0.0)) {
            r = r.union(parts.swap_remove(i));
        }
        parts.push(r);
    }
    Ok(Some(parts))
}

fn clear_of_zero(x: Ivl) -> bool {
    x.is_finite() && x.mig() > 0.0
}

/// The partials of `s` over every point of `r`, enclosed.
fn partials(s: &Surface, r: Extent2d) -> Option<(Vec3<Ivl>, Vec3<Ivl>)> {
    if let Surface::Procedural(p) = s {
        let j = p.defining_jet_over(r).or_else(|| s.swept_jet_over(r))?;
        return Some((j.su, j.sv));
    }
    s.jet1_over(r).map(|j| (j.su, j.sv))
}

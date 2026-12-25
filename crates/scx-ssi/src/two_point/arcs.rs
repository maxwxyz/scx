// Written for solidcorex. Apache-2.0.
//! Which branch through a node a point of the sides' crossing lies on (row PF6070).
//!
//! No reading of a trace's directions tells it: a branch may bend away and come back between any
//! two stations, and point along the other one at each. What does is a bound on how the sides part
//! over the whole piece between the point and the node.
//!
//! At a node the sides share a tangent plane. Over it their height difference `w` begins with a
//! quadratic form that is zero along the two branches, unit `d1` and `d2`. In the coordinates `p`,
//! `q` of `p c1 + q c2`, `c1 = (d1 + d2) / 2` and `c2 = (d1 - d2) / 2`, the branches are `p = q` and
//! `p = -q`, one half of one in each quadrant, and the form is `m (p^2 - q^2) / 2`. Let `m > 0` (else
//! turn `w` over), and let `w`'s second partials over the triangle from the node to `(r, 0)` and
//! `(0, r)`, in one quadrant, keep `w_pp - |w_pq| >= m'` and `-w_qq - |w_pq| >= m'`, `m' > 0`. Then
//! along `p + q = r` `w` falls strictly from the `p` axis to the `q` axis, above 0 on the one and below
//! it on the other, once `m' r^2 / 2` is more than what the sides miss each other by at the node and
//! what the slope of `w` there adds: they cross on it once. So they do on each line nearer, down to
//! where that miss hides them: the crossing in the quadrant is one arc, and it is the half branch
//! of that quadrant.

use scx_num::extent2d::Extent2d;
use scx_num::interval::Ivl;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;

use super::partials;
use crate::general::lift;

/// What is told of the branch a point is on ([`branch_of`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Told {
    /// It is on the half branch that runs into the node this way, unit.
    In(Vec3),
    /// Not from there: the sides are not bounded well enough over so large a piece.
    Nearer,
    /// Not at all: a side has no enclosure, or the sides' miss at the node hides the branches.
    Not,
}

/// One side's height over the common tangent plane, along [`branch_of`]'s two coordinates.
struct Height {
    /// Its slopes at the node.
    slope: [f64; 2],
    /// Its second partials over the piece: `pp`, `pq`, `qq`.
    bend: [Ivl; 3],
}

/// The inverse of the matrix of rows `[a, b]`, `[c, d]`; `None` where it may have none.
fn inverse([[a, b], [c, d]]: [[Ivl; 2]; 2]) -> Option<[[Ivl; 2]; 2]> {
    let det = a * d - b * c;
    let zero = Ivl::from(0.0);
    (det.is_finite() && det.mig() > 0.0)
        .then(|| [[d / det, (zero - b) / det], [(zero - c) / det, a / det]])
}

/// Which half branch into the node the point `at` of the sides' crossing is on. At the node, at the
/// sides' parameters `uv` and midway at `p`, their branches are `dirs`; `miss` is how far they are
/// apart there and at `at` together. The sides are read over their extents `e`: past an extent's
/// edge there is no crossing to be on.
pub(super) fn branch_of(
    s: [&Surface; 2],
    e: [&Extent2d; 2],
    uv: [Point2; 2],
    p: Point3,
    dirs: [Vec3; 2],
    at: Point3,
    miss: f64,
) -> Told {
    let [d1, d2] = dirs;
    let (c1, c2) = ((d1 + d2) * 0.5, (d1 - d2) * 0.5);
    let (g1, g2) = (c1 / c1.dot(c1), c2 / c2.dot(c2));
    let Some(n) = c1.cross(c2).normalized().map(Vec3::from) else {
        return Told::Not;
    };
    let (x, y) = ((at - p).dot(g1), (at - p).dot(g2));
    let r = x.abs() + y.abs();
    // on an axis, between the branches, it is on neither
    if !(x != 0.0 && y != 0.0 && r.is_finite()) {
        return Told::Nearer;
    }
    let corner = [r.copysign(x), r.copysign(y)];
    let mut heights = [const { None }; 2];
    for (slot, ((s, e), uv)) in heights.iter_mut().zip(s.into_iter().zip(e).zip(uv)) {
        match height(s, e, uv, [n, g1, g2], corner) {
            Ok(h) => *slot = Some(h),
            Err(told) => return told,
        }
    }
    let [Some(a), Some(b)] = heights else {
        return Told::Not;
    };
    let [pp, pq, qq] = [0, 1, 2].map(|k| {
        let zero = Ivl::from(0.0);
        let of = |h: &Height| h.bend.get(k).copied().unwrap_or(zero);
        of(&a) - of(&b)
    });
    let zero = Ivl::from(0.0);
    let (up, down) = if pp.mid() > 0.0 {
        (pp, zero - qq)
    } else {
        (zero - pp, qq)
    };
    let slope: f64 = a
        .slope
        .iter()
        .zip(b.slope)
        .map(|(a, b)| (a - b).abs())
        .sum();
    let hides = miss + slope * r;
    let clear = |least: f64| 0.5 * least * r * r > hides;
    if clear(up.lo.min(down.lo) - pq.mag()) {
        // both unit: `c1 + c2` is `d1` and `c1 - c2` is `d2`
        let out = c1 * 1.0_f64.copysign(x) + c2 * 1.0_f64.copysign(y);
        return Told::In(-out);
    }
    // the form at the node is among the enclosed: where the most they hold is hidden, it is
    // from any nearer point too
    if clear(up.hi.min(down.hi)) {
        Told::Nearer
    } else {
        Told::Not
    }
}

/// The height of `s` over the plane through its point at `uv` across `n`, over the triangle from
/// there to `corner[0]` along the first coordinate and `corner[1]` along the second, whose dual
/// vectors are `g1` and `g2` ([`branch_of`]).
fn height(
    s: &Surface,
    e: &Extent2d,
    uv: Point2,
    [n, g1, g2]: [Vec3; 3],
    corner: [f64; 2],
) -> Result<Height, Told> {
    let at = |v: f64| Ivl::from(v);
    let (_, su, sv) = partials(s, uv).ok_or(Told::Not)?;
    let here = inverse([
        [at(g1.dot(su)), at(g1.dot(sv))],
        [at(g2.dot(su)), at(g2.dot(sv))],
    ])
    .ok_or(Told::Not)?;
    // the parameters at the two corners, to first order, with half as much again to each side
    let zero = Ivl::from(0.0);
    let reach = |[a, b]: [Ivl; 2]| {
        let [c1, c2] = corner.map(at);
        zero.hull(a * c1).hull(b * c2)
    };
    let [du, dv] = here.map(|row| {
        let to = reach(row);
        let more = 0.25 * (to.hi - to.lo);
        Ivl::new(to.lo - more, to.hi + more)
    });
    let piece = Extent2d::from_bounds(
        (uv.x + du.lo).max(e.x_min()),
        (uv.y + dv.lo).max(e.y_min()),
        (uv.x + du.hi).min(e.x_max()),
        (uv.y + dv.hi).min(e.y_max()),
    )
    .ok_or(Told::Not)?;
    let j = s.swept_jet_over(piece).ok_or(Told::Not)?;
    let [n1, h1, h2] = [n, g1, g2].map(lift);
    let over = inverse([[h1.dot(j.su), h1.dot(j.sv)], [h2.dot(j.su), h2.dot(j.sv)]])
        .ok_or(Told::Nearer)?;
    // no point of the triangle is past the piece, but for the extent's edges
    let within = |row: [Ivl; 2], d: Ivl| {
        let to = reach(row);
        d.lo <= to.lo && to.hi <= d.hi
    };
    let [ou, ov] = over;
    if !(within(ou, du) && within(ov, dv)) {
        return Err(Told::Nearer);
    }
    let slopes = |v: [[Ivl; 2]; 2], nu: Ivl, nv: Ivl| {
        let [[up, uq], [vp, vq]] = v;
        [nu * up + nv * vp, nu * uq + nv * vq]
    };
    let slope = slopes(here, at(n.dot(su)), at(n.dot(sv))).map(Ivl::mid);
    // the second partials of a height over the plane, by the chain rule through the parameters
    let [hp, hq] = slopes(over, n1.dot(j.su), n1.dot(j.sv));
    let m = n1 - h1 * hp - h2 * hq;
    let (uu, uv, vv) = (m.dot(j.suu), m.dot(j.suv), m.dot(j.svv));
    let [[up, uq], [vp, vq]] = over;
    let form = |[u1, v1]: [Ivl; 2], [u2, v2]: [Ivl; 2]| {
        uu * u1 * u2 + uv * (u1 * v2 + v1 * u2) + vv * v1 * v2
    };
    let (along_p, along_q) = ([up, vp], [uq, vq]);
    Ok(Height {
        slope,
        bend: [
            form(along_p, along_p),
            form(along_p, along_q),
            form(along_q, along_q),
        ],
    })
}

// Written for solidcorex. Apache-2.0.
//! Turning at a pole where the section opens quadratically (#700).
//!
//! Write u across the pole and v along it. At a clamped point row `S_v` is zero.
//! If the next row is also a point or lies on one line through the tip,
//! `S_u` there runs along that line, even with unequal weights. Its v derivative
//! is parallel to it. Thus `n = S_u × S_v` and `n_u` both vanish on the side.
//! With t the signed distance in parameter from that side,
//!
//!   `2 n / t² = 2 ∫₀¹ (1 − s) n_uu(s t, v) ds`.
//!
//! This vector has the same direction as n on either end. Its enclosure is
//! `n_uu` on the box grown to the side. Its u derivative lies in `n_uuu / 3`
//! (the extra factor s in the integral), its v derivative in `n_uuv`. As for
//! [`super::pole_turn`], a box that cannot exclude zero has no such bound.

use super::{About, Ivl, NurbsSurface, ParamAxis, Point2, Pole, cross, hypot, norm, sqrt};

type Vector = [Ivl; 3];

fn sum<const N: usize>(terms: [(f64, Vector); N]) -> Vector {
    let mut total = [Ivl::from(0.0); 3];
    for (k, v) in terms {
        for (sum, component) in total.iter_mut().zip(v) {
            *sum = *sum + component.times_point(k);
        }
    }
    total
}

/// Only the first span across the pole. Integrating a jet across a knot with
/// a jump in its derivatives would miss that jump.
fn flat(net: &NurbsSurface<3>, pole: Pole, lo: f64, hi: f64) -> bool {
    let kv = net.knot_vector(ParamAxis::U);
    if pole.axis != ParamAxis::U || kv.degree() < 2 {
        return false;
    }
    let pts = net.points();
    let last = pts.nrows() - 1;
    let (end, next) = if pole.at == net.domain().max().x {
        if !kv.knots().get(last).is_some_and(|&k| lo >= k) {
            return false;
        }
        (last, last - 1)
    } else {
        if !kv.knots().get(kv.degree() + 1).is_some_and(|&k| hi <= k) {
            return false;
        }
        (0, 1)
    };
    let (Some(tip), Some(row)) = (pts.get(end, 0), pts.row(next)) else {
        return false;
    };
    // Dividing the homogeneous points by their weights can move them along
    // the edge. For an axial edge require both transverse coordinates exactly.
    row.windows(2).all(|w| w.first() == w.last())
        || (0..3).any(|axis| {
            row.iter().all(|p| {
                p.iter()
                    .zip(tip)
                    .enumerate()
                    .all(|(i, (x, y))| i == axis || x == y)
            })
        })
}

/// The rate along any side, the two axis rates and zero tilt on the net itself.
pub(super) fn turn(
    net: &NurbsSurface<3>,
    lo: Point2,
    hi: Point2,
    pole: Pole,
    scale: (f64, f64),
) -> Option<(f64, [f64; 2], f64)> {
    if !flat(net, pole, lo.x, hi.x) {
        return None;
    }
    let uv = [Ivl::new(lo.x, hi.x), Ivl::new(lo.y, hi.y)];
    let jet = net.partials_over::<4>(uv, 0, About::Middle).ok()?;
    let d = |i, j| jet.get(i, j);
    let (u, v) = (d(1, 0)?, d(0, 1)?);
    let (uu, uv, vv) = (d(2, 0)?, d(1, 1)?, d(0, 2)?);
    let (uuu, uuv, uvv) = (d(3, 0)?, d(2, 1)?, d(1, 2)?);
    let n2 = sum([
        (1.0, cross(uuu, v)),
        (2.0, cross(uu, uv)),
        (1.0, cross(u, uuv)),
    ]);
    let least = sqrt(n2.iter().map(|x| x.mig() * x.mig()).sum());
    if least <= 0.0 || !least.is_finite() {
        return None;
    }
    let n3 = sum([
        (1.0, cross(d(4, 0)?, v)),
        (3.0, cross(uuu, uv)),
        (3.0, cross(uu, uuv)),
        (1.0, cross(u, d(3, 1)?)),
    ]);
    let n2v = sum([
        (1.0, cross(d(3, 1)?, v)),
        (1.0, cross(uuu, vv)),
        (1.0, cross(uuv, uv)),
        (2.0, cross(uu, uvv)),
        (1.0, cross(u, d(2, 2)?)),
    ]);
    let up = (1.0 + 16.0 * f64::EPSILON) / least;
    let rates = [norm(n3) * up / 3.0 / scale.0, norm(n2v) * up / scale.1];
    let rate = hypot(rates[0], rates[1]);
    rate.is_finite().then_some((rate, rates, 0.0))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use scx_nurbs::KnotVector;
    use scx_nurbs_surface::Net;

    /// S = (3u, r v, r v²), a flat tip at u = 0. At v = 0 the limiting
    /// normal is parallel to (0, −2v, 1) to first order, so its turn rate
    /// there is 2. A second zero inside the span must still defeat the bound.
    #[test]
    fn a_quadratic_tip_has_a_turn_bound_but_an_interior_pinch_does_not() {
        let net = |third| {
            let points = [0.0, 0.0, third, 3.0]
                .into_iter()
                .enumerate()
                .flat_map(|(i, r)| {
                    let x = i as f64;
                    [[x, 0.0, 0.0], [x, 0.5 * r, 0.0], [x, r, r]]
                })
                .collect();
            NurbsSurface::new(
                KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap(),
                KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
                Net::new(4, 3, points).unwrap(),
                None,
            )
            .unwrap()
        };
        let pole = Pole {
            axis: ParamAxis::U,
            at: 0.0,
            flat_tip: true,
        };
        let rates = |net: &NurbsSurface<3>, hi| {
            turn(
                net,
                Point2::new(0.0, 0.0),
                Point2::new(hi, 0.0625),
                pole,
                (3.0, 1.0),
            )
        };
        // r = 3u² and r = 3u²(2u − 1), respectively.
        let (_, [_, along], _) = rates(&net(1.0), 0.0625).unwrap();
        assert!(along >= 2.0);
        assert!(rates(&net(-1.0), 0.75).is_none());
    }
}

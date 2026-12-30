// Written for solidcorex. Apache-2.0.
//! The pin's `support_plan.rs::a_spline_that_bows_between_the_samples_of_a_line_test_is_not_proved_a_line`
//! (SolidCraft `solidcore/crates/solidcore-blend/src/blend/fillet_executive/session/`, row
//! `PF5057`, batch D1) on [`Curve::line_within`], scx's one line test of a curve. The pin's
//! `proven_line` (which reads a B-spline's control points against its chord, within its
//! `CURVE_TOL` 1e-8) is the same test; its sampled `is_line` has no counterpart in scx.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::sync::Arc;

use scx_curve::Curve;
use scx_num::extent1d::Extent1d;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{KnotVector, NurbsCurve};

/// The pin's `CURVE_TOL` in `support_plan.rs`.
const CURVE_TOL: f64 = 1.0e-8;

/// The quintic Bezier from (0, 0, 0) to (1, 0, 0) with `y = bow t (t - 1/2)^2 (t - 1)^2`.
fn quintic(bow: f64) -> Curve {
    let points = [0.0, 0.05, -0.05, 0.025, 0.0, 0.0]
        .iter()
        .zip([0.0, 0.2, 0.4, 0.6, 0.8, 1.0])
        .map(|(y, x)| [x, bow * y, 0.0])
        .collect();
    let knots = KnotVector::new(
        5,
        vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    )
    .unwrap();
    Curve::Nurbs(Arc::new(NurbsCurve::new(knots, points, None).unwrap()))
}

/// The bowed quintic is on its chord at both ends and the middle, with the chord's direction
/// at the middle and the ends (all a line test of three samples reads), and 0.0115 off it at
/// `t = 0.2`: it is not a line. The same control points flattened onto the chord, or within
/// the tolerance of it, are; 5e-8 off it is not.
#[test]
fn a_spline_that_bows_between_the_samples_of_a_line_test_is_not_proved_a_line() {
    let bowed = quintic(1.0);
    let whole = Extent1d::new(0.0, 1.0).unwrap();
    for t in [0.0, 0.5, 1.0] {
        let p = bowed.point(t);
        assert!(p.y.abs() < 1e-15 && (p.x - t).abs() < 1e-15, "{t}: {p:?}");
    }
    let off = bowed.point(0.2);
    assert!(
        (off.x - 0.2).abs() < 1e-14 && (off.y - 0.2 * 0.09 * 0.64).abs() < 1e-14,
        "{off:?}"
    );
    assert_eq!(bowed.line_within(whole, CURVE_TOL), None);
    for bow in [0.0, 1.0e-7] {
        let (point, direction) = quintic(bow).line_within(whole, CURVE_TOL).unwrap();
        assert_eq!(point, Point3::new(0.0, 0.0, 0.0), "{bow}");
        assert_eq!(direction, Vec3::new(1.0, 0.0, 0.0), "{bow}");
    }
    assert_eq!(quintic(1.0e-6).line_within(whole, CURVE_TOL), None);
}

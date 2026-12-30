// Written for solidcorex. Apache-2.0.
//! [`Curve::stays_within`] (`PF854`): whether a whole piece of a curve lies within a distance
//! of a point, proved on its hull. The first two are the pin's tests of `speck_on_vertex`.

#![allow(clippy::unwrap_used)]

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use scx_curve::{Circle, Curve, Line};
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{KnotVector, NurbsCurve};

const TOL: f64 = 1e-5;
const VERTEX: Point3 = Point3::new(1.0, 2.0, 3.0);

/// Sixteen legs over `[0, 1]`: the even points (the points at `i / 8`) on the vertex, the
/// odd ones `bump` off it.
fn zigzag(bump: f64) -> Curve {
    let mut knots = vec![0.0];
    knots.extend((0..=16).map(|k| f64::from(k) / 16.0));
    knots.push(1.0);
    let y = |k: i32| VERTEX.y + if k % 2 == 1 { bump } else { 0.0 };
    let points = (0..=16).map(|k| [VERTEX.x, y(k), VERTEX.z]).collect();
    let knots = KnotVector::new(1, knots).unwrap();
    Curve::Nurbs(Arc::new(NurbsCurve::new(knots, points, None).unwrap()))
}

#[test]
fn a_curve_leaving_the_point_between_samples_does_not_stay() {
    let c = zigzag(100.0 * TOL);
    for i in 0..=8 {
        assert!(c.point(f64::from(i) / 8.0).distance(VERTEX) <= TOL);
    }
    assert!(!c.stays_within(0.0, 1.0, VERTEX, TOL));
    assert!(!c.stays_within(1.0, 0.0, VERTEX, TOL));
}

#[test]
fn a_speck_within_the_distance_stays() {
    let c = zigzag(0.5 * TOL);
    assert!(c.stays_within(0.0, 1.0, VERTEX, TOL));
    assert!(c.stays_within(1.0, 0.0, VERTEX, TOL));
    assert!(!c.stays_within(0.0, 1.0, VERTEX, 0.49 * TOL));
}

/// An arc reads its own distance, not its hull's: the control points of a quarter stand
/// farther out than the arc.
#[test]
fn a_conic_is_decided_to_its_own_distance() {
    let f = Frame::new(VERTEX, Vec3::Z, Vec3::X).unwrap();
    let c = Curve::Circle(Circle::new(f, Length::from_mm(2.0), Sense::Forward).unwrap());
    let seam = c.point(0.0);
    // Whole: back at the seam, and a diameter from it between.
    assert!(!c.stays_within(0.0, TAU, seam, 3.9));
    assert!(c.stays_within(0.0, TAU, seam, 4.0 + 2e-5));
    assert!(c.stays_within(0.0, TAU, VERTEX, 2.0 + 1e-5));
    // Half: its far end is the diameter away.
    assert!(!c.stays_within(0.0, PI, seam, 4.0 - 1e-9));
    assert!(c.stays_within(0.0, PI, seam, 4.0 + 2e-5));
}

#[test]
fn a_line_and_a_single_parameter() {
    let l = Curve::Line(Line::new(VERTEX, Vec3::X).unwrap());
    assert!(l.stays_within(-1.0, 1.0, VERTEX, 1.0));
    assert!(!l.stays_within(-1.0, 1.1, VERTEX, 1.0));
    assert!(l.stays_within(0.5, 0.5, VERTEX, 0.5));
    assert!(!l.stays_within(0.5, 0.5, VERTEX, 0.4));
    assert!(!l.stays_within(0.0, f64::NAN, VERTEX, 1.0));
}

/// [`Curve::farthest_from_segment`] (`PF3671`): the largest distance of a piece from a
/// segment, read on its hull. A line's is its ends'; a zigzag's at least its odd points'
/// and within the rounding of them; a piece past the segment's end counts how far past.
#[test]
fn the_farthest_from_a_segment_is_read_on_the_hull() {
    let (p, q) = (
        Point3::new(VERTEX.x, VERTEX.y, VERTEX.z - 1.0),
        Point3::new(VERTEX.x, VERTEX.y, VERTEX.z + 1.0),
    );
    // A line beside the segment, 3e-5 off at one end and 1e-5 at the other.
    let line = Curve::Line(
        Line::through(
            Point3::new(VERTEX.x + 3e-5, VERTEX.y, VERTEX.z - 1.0),
            Point3::new(VERTEX.x + 1e-5, VERTEX.y, VERTEX.z + 1.0),
        )
        .unwrap(),
    );
    let d = line.farthest_from_segment(0.0, 1.0, p, q).unwrap();
    assert!((3e-5..3e-5 + 1e-12).contains(&d), "{d}");
    // The zigzag (along y, at the segment's middle): its odd points stand `bump` off.
    let bump = 100.0 * TOL;
    let d = zigzag(bump).farthest_from_segment(0.0, 1.0, p, q).unwrap();
    assert!((bump..bump + 1e-12).contains(&d), "{d}");
    // Past the segment's end by 0.5 along it.
    let past = Curve::Line(
        Line::through(VERTEX, Point3::new(VERTEX.x, VERTEX.y, VERTEX.z + 1.5)).unwrap(),
    );
    let d = past.farthest_from_segment(0.0, 1.0, p, q).unwrap();
    assert!((0.5..0.5 + 1e-12).contains(&d), "{d}");
}

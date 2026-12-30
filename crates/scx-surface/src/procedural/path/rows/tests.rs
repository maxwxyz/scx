// Written for solidcorex. Apache-2.0.
//! The row bound (row PF4175) against sampled distances: it holds `|F - S|` on every cell of a
//! fit, of a fit moved off its definition, through twist, scale, a placement and a mirror,
//! across a profile's knot and a path's joint; it closes on the sampled distance; and it
//! applies only to a polynomial profile on a path.

use core::f64::consts::PI;
use std::sync::Arc;

use scx_curve::{Curve, Line};
use scx_num::extent1d::Extent1d;
use scx_num::extent2d::Extent2d;
use scx_num::fmath::hypot;
use scx_num::math::Affine;
use scx_num::units::{Length, Resolution};
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, UnitVec3, Vec3};
use scx_nurbs::{Approach, KnotVector, NurbsCurve};
use scx_nurbs_surface::{Net, NurbsSurface, ParamAxis};

use super::super::{Carry, PathMotion};
use super::{applies, rows};
use crate::frames::{Path, Piece};
use crate::procedural::{Definition, Motion, Procedural, Sweep};

fn res() -> Resolution {
    Resolution::new(Length::from_mm(1e-3)).unwrap()
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A line along its start tangent, then half a turn of a helix of radius 3 and rise 0.4 per
/// radian: one joint.
fn coil() -> Path {
    let (a, b) = (3.0, 0.4);
    let start = p(a, 0.0, 0.0);
    let t = Vec3::new(0.0, a, b) / hypot(a, b);
    let pieces = [
        Piece::Line {
            from: start - t * 5.0,
            to: start,
        },
        Piece::Helix {
            centre: p(0.0, 0.0, 0.0),
            axis: UnitVec3::Z,
            start,
            angle: PI,
            rise: b,
        },
    ];
    Path::new(&pieces, res()).unwrap()
}

/// A straight path of length 10 along z, as the gear drop's walls.
fn straight() -> Path {
    Path::new(
        &[Piece::Line {
            from: p(0.0, 0.0, 0.0),
            to: p(0.0, 0.0, 10.0),
        }],
        res(),
    )
    .unwrap()
}

/// A cubic profile of two pieces (one inner knot) about `o`, in the plane square to `t`.
fn cubic(o: Point3, x: Vec3, y: Vec3) -> Curve {
    let at = |a: f64, b: f64| (o + x * a + y * b).to_array();
    let pts = vec![
        at(0.5, 0.0),
        at(0.7, 0.3),
        at(0.6, 0.7),
        at(0.2, 0.9),
        at(-0.3, 0.8),
    ];
    let knots = KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.4, 1.0, 1.0, 1.0, 1.0]).unwrap();
    Curve::Nurbs(Arc::new(NurbsCurve::new(knots, pts, None).unwrap()))
}

fn sweep(path: Path, profile: &Curve, range: (f64, f64), twist: f64, scale: f64) -> Procedural {
    carried(path, Carry::Minimising, profile, range, twist, scale)
}

fn carried(
    path: Path,
    carry: Carry,
    profile: &Curve,
    range: (f64, f64),
    twist: f64,
    scale: f64,
) -> Procedural {
    let m = PathMotion::carried(path, carry, twist, scale, res()).unwrap();
    let s = Sweep::new(profile, Extent1d::new(range.0, range.1).unwrap(), m).unwrap();
    Procedural::new(s).unwrap()
}

/// The sweeps: a twisted, scaled two-piece cubic up the coil, carried by the minimising
/// frame, upright and parallel; a cubic twisted along the straight (the gear wall's shape); a
/// line profile twisted up the coil; and the first moved, mirrored, moved far (coordinates
/// near 1e4) and reversed each way.
fn sweeps() -> Vec<(&'static str, Procedural)> {
    let c = coil();
    let start = p(3.0, 0.0, 0.0);
    let t = Vec3::new(0.0, 3.0, 0.4) / hypot(3.0, 0.4);
    let (x, y) = (Vec3::X, Vec3::Z.cross(t).cross(t) * -1.0);
    let coiled = sweep(c.clone(), &cubic(start, x, y), (0.0, 1.0), 0.7, 1.3);
    let gear = sweep(
        straight(),
        &cubic(p(18.0, -1.7, 0.0), Vec3::X * 2.0, Vec3::Y * 1.5),
        (0.0, 1.0),
        0.182,
        1.0,
    );
    let line = Curve::Line(Line::through(start, start + x * 0.8 + y * 0.3).unwrap());
    let ruled = sweep(c, &line, (0.0, 0.8), 0.4, 1.0);
    let place = Affine::from_axes(
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        p(4.0, -3.0, 7.0),
    );
    let mirror = Affine::reflection(p(0.0, 0.0, 1.0), Vec3::Z).unwrap();
    let (moved, _) = coiled.transformed(&place).unwrap();
    let (mirrored, _) = coiled.transformed(&mirror).unwrap();
    let far = Affine::from_axes(Vec3::X, Vec3::Y, Vec3::Z, p(1e4, -2e4, 5e3));
    let (far, _) = coiled.transformed(&far).unwrap();
    let (back_u, _) = coiled.reversed(ParamAxis::U);
    let (back_v, _) = coiled.reversed(ParamAxis::V);
    let profile = cubic(start, x, y);
    let upright = carried(
        coil(),
        Carry::Upright { along: UnitVec3::Z },
        &profile,
        (0.0, 1.0),
        0.3,
        0.8,
    );
    let normal = x.cross(y).normalized().unwrap();
    let parallel = carried(
        coil(),
        Carry::Parallel { normal },
        &profile,
        (0.0, 1.0),
        0.5,
        1.1,
    );
    vec![
        ("upright", upright),
        ("parallel", parallel),
        ("far", far),
        ("reversed in u", back_u),
        ("reversed in v", back_v),
        ("coiled", coiled),
        ("gear", gear),
        ("ruled", ruled),
        ("moved", moved),
        ("mirrored", mirrored),
    ]
}

fn parts(s: &Procedural) -> (&super::super::super::Profile, &PathMotion) {
    let Definition::Sweep(sw) = s.definition() else {
        unreachable!()
    };
    let Motion::Path(m) = &sw.motion else {
        unreachable!()
    };
    (&sw.profile, m)
}

/// The boxes the search bounds: each cell of `net` cut at the profile's knots and the
/// path's joints.
fn boxes(s: &Procedural, net: &NurbsSurface<3>) -> Vec<Extent2d> {
    let (profile, m) = parts(s);
    let cuts = |axis, extra: Vec<f64>| {
        let mut t: Vec<f64> = net
            .knot_vector(axis)
            .breakpoints()
            .map(|(t, _)| t)
            .collect();
        t.extend(extra);
        t.sort_by(f64::total_cmp);
        t.dedup();
        t
    };
    let us = cuts(ParamAxis::U, m.joints());
    let vs = cuts(ParamAxis::V, super::super::profile_breaks(profile));
    let mut out = Vec::new();
    for wu in us.windows(2) {
        for wv in vs.windows(2) {
            out.push(Extent2d::from_bounds(wu[0], wv[0], wu[1], wv[1]).unwrap());
        }
    }
    out
}

/// The largest `|F - S|` at a 13 x 13 grid on the box, its edges included.
fn sampled(s: &Procedural, net: &NurbsSurface<3>, b: Extent2d) -> f64 {
    let (lo, hi) = (b.min(), b.max());
    let mut most = 0.0_f64;
    for i in 0..=12 {
        for j in 0..=12 {
            let u = lo.x + (hi.x - lo.x) * f64::from(i) / 12.0;
            let v = lo.y + (hi.y - lo.y) * f64::from(j) / 12.0;
            let mid = Point2::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
            let f = s.eval(u, v, mid);
            let g = net
                .point([u, v], [Approach::Above, Approach::Above])
                .unwrap();
            most = most.max((Point3::from_array(g) - f).length());
        }
    }
    most
}

/// The row bound of the box, the smaller of the whole's and the quarters' (as the search
/// takes it).
fn bound(s: &Procedural, net: &NurbsSurface<3>, b: Extent2d) -> f64 {
    let (profile, m) = parts(s);
    let r = rows(profile, m, net, b).unwrap();
    let whole = r.bound();
    let quarters = r
        .quarters()
        .iter()
        .map(super::Rows::bound)
        .fold(0.0, f64::max);
    whole.min(quarters)
}

/// `net` with its control point `(i, j)` moved by `d`: a net off its definition there.
fn nudged(net: &NurbsSurface<3>, i: usize, j: usize, d: Vec3) -> NurbsSurface<3> {
    let pts = net.points();
    let (nu, nv) = (pts.nrows(), pts.ncols());
    let mut all = pts.points().to_vec();
    let k = i.min(nu - 1) * nv + j.min(nv - 1);
    all[k] = (Point3::from_array(all[k]) + d).to_array();
    net.with_points(Net::new(nu, nv, all).unwrap()).unwrap()
}

/// On every box of every sweep's own net, and of the net with an inner point moved, the row
/// bound holds the sampled distance; on the fitted nets it is within twice it (plus the
/// rounding of the coordinates), so it decides as the distance does.
#[test]
fn the_rows_hold_the_distance_and_close_on_it() {
    for (name, s) in sweeps() {
        let (profile, m) = parts(&s);
        assert!(applies(profile, &Motion::Path(m.clone()), 3), "{name}");
        let net = s.net();
        let off = nudged(net, 2, 1, Vec3::new(3e-4, -2e-4, 1e-4));
        for (which, n) in [("fit", net), ("nudged", &off)] {
            for b in boxes(&s, n) {
                let (got, seen) = (bound(&s, n, b), sampled(&s, n, b));
                assert!(
                    got >= seen,
                    "{name} {which} {b:?}: bound {got} under {seen}"
                );
                if which == "fit" {
                    assert!(
                        got <= 2.0 * seen + 1e-12 * 64.0,
                        "{name} {b:?}: bound {got} far past {seen}"
                    );
                }
            }
        }
        // A fresh fit is within its bound, which is at most the aim.
        if !matches!(name, "moved" | "mirrored" | "far") {
            assert!(
                s.bound() <= m.aim(),
                "{name}: {} past {}",
                s.bound(),
                m.aim()
            );
        }
    }
}

/// A conic profile, a screw's motion and a fit past quintic along keep the interval
/// certificate.
#[test]
fn only_a_polynomial_profile_on_a_path_is_bounded_by_rows() {
    let c = coil();
    let circle = Curve::Circle(
        scx_curve::Circle::new(
            scx_num::frame::Frame::new(p(3.0, 0.0, 0.0), Vec3::Y, Vec3::X).unwrap(),
            Length::from_mm(0.5),
            scx_num::frame::Sense::Forward,
        )
        .unwrap(),
    );
    let ring = sweep(c, &circle, (0.0, core::f64::consts::TAU), 0.0, 1.0);
    let (profile, m) = parts(&ring);
    assert!(!applies(profile, &Motion::Path(m.clone()), 3));
    let (_, gear) = sweeps().swap_remove(1);
    let (profile, m) = parts(&gear);
    let motion = Motion::Path(m.clone());
    assert!(applies(profile, &motion, 3));
    assert!(applies(profile, &motion, super::super::WINDOW_ALONG));
    assert!(!applies(profile, &motion, 6));
}

// Written for solidcorex. Apache-2.0.
//! Two level tubes of one radius against the tubes themselves: every point's distance from both
//! centre circles, the ends in closed form, and the whole section found on the way.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use core::f64::consts::{FRAC_PI_2, PI, TAU};

use scx_curve::Curve;
use scx_num::extent2d::Extent2d;
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::{Accuracy, Length, Resolution};
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::{Closed, Surface, Torus};

use crate::analytic::{Contact, Intersection, IntersectionCurve, intersect};

const TOL: f64 = 1e-5;

/// A ring torus about a line along z, its extent the tube angles `v` over the angles `u` round it
/// from `seam`.
#[derive(Clone, Copy, Debug)]
struct Ring {
    o: Point3,
    major: f64,
    minor: f64,
    v: [f64; 2],
    u: [f64; 2],
    seam: f64,
    /// Whether its frame points down, so that its own tube angles run the other way.
    down: bool,
    /// Whether it runs with its frame: one that does not is a mirror's image, and its tube angles
    /// run against its frame's z.
    sense: Sense,
}

impl Ring {
    fn new(x: f64, major: f64, minor: f64) -> Self {
        Self {
            o: Point3::new(x, 0.0, 4.0),
            major,
            minor,
            v: [0.0, FRAC_PI_2],
            u: [0.0, TAU],
            seam: 0.0,
            down: false,
            sense: Sense::Forward,
        }
    }

    fn surface(&self) -> (Surface, Extent2d) {
        let (s, c) = fmath::sin_cos(self.seam);
        let up = if self.down { -Vec3::Z } else { Vec3::Z };
        let t = Torus::new(
            Frame::new(self.o, up, Vec3::new(c, s, 0.0)).unwrap(),
            Length::from_mm(self.major),
            Length::from_mm(self.minor),
            self.sense,
        )
        .unwrap();
        let [v0, v1] = if self.down == (self.sense == Sense::Forward) {
            [-self.v[1], -self.v[0]]
        } else {
            self.v
        };
        let (lo, hi) = (
            t.from_step(Point2::new(self.u[0], v0)),
            t.from_step(Point2::new(self.u[1], v1)),
        );
        (
            Surface::Torus(t),
            Extent2d::from_bounds(lo.x, lo.y, hi.x, hi.y).unwrap(),
        )
    }

    /// `p`'s signed distance from the tube.
    fn off(&self, p: Point3) -> f64 {
        let v = p - self.o;
        fmath::hypot(fmath::hypot(v.x, v.y) - self.major, v.z) - self.minor
    }
}

fn solve(a: &Ring, b: &Ring) -> Closed<Intersection> {
    let ((sa, ea), (sb, eb)) = (a.surface(), b.surface());
    let res = Resolution::new(Length::from_mm(TOL)).unwrap();
    intersect(&sa, &ea, &sb, &eb, [Accuracy::ZERO; 2], res)
}

/// The curves, each on both tubes to the distance it states.
fn curves(tag: &str, a: &Ring, b: &Ring) -> Vec<IntersectionCurve> {
    let found = match solve(a, b).as_solved() {
        Some(Intersection::Pieces { curves, points }) => {
            assert!(points.is_empty(), "{tag}: {points:?}");
            curves.clone()
        }
        other => panic!("{tag}: {other:?}"),
    };
    for c in &found {
        assert!(matches!(c.curve, Curve::Nurbs(_)), "{tag}");
        assert_eq!(c.contact, Contact::Transversal, "{tag}");
        let on = c.on_surfaces.unwrap().mm();
        assert!(on == c.near.mm() && on <= TOL / 64.0, "{tag}: {on}");
        for i in 0..=4000 {
            let t = c.span.min() + (c.span.max() - c.span.min()) * f64::from(i) / 4000.0;
            let p = c.curve.point(t);
            let off = a.off(p).abs().max(b.off(p).abs());
            assert!(off <= on, "{tag}: {off} off at {p:?}");
        }
    }
    found
}

fn ends(c: &IntersectionCurve) -> [Point3; 2] {
    [c.span.min(), c.span.max()].map(|t| c.curve.point(t))
}

/// The posts of radius `big` and `other`, `d` apart, rounded by `r`: the tubes of their top edges.
fn rounded(big: f64, other: f64, d: f64, r: f64) -> [Ring; 2] {
    [Ring::new(0.0, big - r, r), Ring::new(d, other - r, r)]
}

/// Where the walls of the posts cross, by the law of cosines, at the height the rounds start.
fn foot(big: f64, other: f64, d: f64) -> [f64; 2] {
    let x = (d * d + big * big - other * other) / (2.0 * d);
    [x, (big * big - x * x).sqrt()]
}

/// The rounds of two posts' top edges from half the size at which their circles touch to half as
/// much again, that size itself, and a rounding to a thousandth beside it. Short of it the section
/// is two curves from the circles' crossing down; at it and past it one, over the top.
#[test]
fn rounds_that_cross_touch_and_part() {
    for (big, other, d) in [(10.0, 10.0, 18.0), (10.0, 10.0, 19.9), (10.0, 6.0, 14.0)] {
        let half = 0.5 * (big + other - d);
        let [x, y] = foot(big, other, d);
        for by in [
            -0.5, -1e-2, -1e-4, -1e-6, -1e-9, -1e-12, 0.0, 1e-12, 1e-9, 1e-6, 1e-4, 1e-2, 0.5,
        ] {
            let r = half * (1.0 + by);
            for seam in [0.0, 37.0_f64.to_radians()] {
                for down in [false, true] {
                    let tag = format!("R{big} R{other} d {d} by {by} seam {seam} {down}");
                    let [a, b] = rounded(big, other, d, r).map(|t| Ring { seam, down, ..t });
                    let found = curves(&tag, &a, &b);
                    // How far under the tops the circles pass one another.
                    let short = half - r;
                    let one = short * r * 2.0 <= 1e-9 || short <= TOL;
                    assert_eq!(found.len(), if one { 1 } else { 2 }, "{tag}");
                    for c in &found {
                        for p in ends(c) {
                            let low = p.distance(Point3::new(x, y.copysign(p.y), 4.0));
                            // The circles' own crossing.
                            let [tx, ty] = foot(big - r, other - r, d);
                            let top = p.distance(Point3::new(tx, ty.copysign(p.y), 4.0 + r));
                            assert!(low <= TOL || (!one && top <= TOL), "{tag}: {p:?}");
                        }
                    }
                }
            }
        }
    }
}

/// The whole outsides of two tubes that stand apart meet in one closed curve, those of tubes whose
/// circles cross in two, from top to bottom; and the length is that of the section sampled.
#[test]
fn whole_outsides() {
    for (d, pieces) in [(19.0, 1), (18.0, 1), (17.0, 2)] {
        let outside = |x: f64| Ring {
            v: [-FRAC_PI_2, FRAC_PI_2],
            ..Ring::new(x, 9.0, 1.0)
        };
        let (a, b) = (outside(0.0), outside(d));
        let found = curves(&format!("d {d}"), &a, &b);
        assert_eq!(found.len(), pieces, "d {d}");
        for c in &found {
            let [p, q] = ends(c);
            assert_eq!(p == q, pieces == 1, "d {d}");
        }
        // The middle plane holds the section of two alike: `(rho - 9)^2 + w^2 = 1` over it.
        let steps = 200_000_u32;
        // The tube angle where that plane leaves the outside or the tube, and even steps there.
        let last = fmath::acos((0.5 * d - 9.0).max(0.0));
        let at = |i: u32| {
            let f = last * fmath::sin(-FRAC_PI_2 + PI * f64::from(i) / f64::from(steps));
            let rho = 9.0 + fmath::cos(f);
            let y = (rho * rho - 0.25 * d * d).max(0.0).sqrt();
            Point3::new(0.5 * d, y, fmath::sin(f))
        };
        let length: f64 = (1..=steps).map(|i| 2.0 * at(i - 1).distance(at(i))).sum();
        let got: f64 = found
            .iter()
            .map(|c| {
                let n = 20_000_u32;
                let p = |i: u32| {
                    let share = f64::from(i) / f64::from(n);
                    c.curve
                        .point(c.span.min() + (c.span.max() - c.span.min()) * share)
                };
                (1..=n).map(|i| p(i - 1).distance(p(i))).sum::<f64>()
            })
            .sum();
        assert!((got - length).abs() <= 1e-3, "d {d}: {got} vs {length}");
    }
}

/// An extent that ends short of the tops gives the two sides; one inside a centre circle, tubes of
/// two radii and tubes not level are left to the other methods.
#[test]
fn what_is_answered() {
    let [a, b] = rounded(10.0, 10.0, 18.0, 1.0);
    let short = |t: Ring| Ring { v: [0.0, 1.2], ..t };
    let found = curves("short of the tops", &short(a), &short(b));
    assert_eq!(found.len(), 2);
    for c in &found {
        let top = ends(c).map(|p| p.z).into_iter().fold(0.0, f64::max);
        assert!((top - 4.0 - fmath::sin(1.2)).abs() <= TOL, "{top}");
    }
    let general = |a: &Ring, b: &Ring| {
        super::section(
            &a.surface().0,
            &a.surface().1,
            &b.surface().0,
            &b.surface().1,
            TOL,
        )
        .is_none()
    };
    assert!(!general(&a, &b));
    let over = Ring {
        v: [0.0, FRAC_PI_2 + 0.1],
        ..b
    };
    assert!(general(&a, &over));
    assert!(general(
        &a,
        &Ring {
            major: 9.1,
            minor: 0.9,
            ..b
        }
    ));
    assert!(general(
        &a,
        &Ring {
            o: Point3::new(18.0, 0.0, 4.001),
            ..b
        }
    ));
}

/// A mirrored body's tubes stand against their frames: their tube angles run against the frame's z.
/// The section is the one of the tubes that run with theirs, whichever of the two is mirrored.
#[test]
fn mirrored_tubes() {
    let turned = |t: Ring| {
        [false, true].into_iter().flat_map(move |down| {
            [Sense::Forward, Sense::Reversed].map(|sense| Ring { down, sense, ..t })
        })
    };
    for (r, pieces) in [(0.5, 2), (1.0, 1)] {
        let [a, b] = rounded(10.0, 10.0, 18.0, r);
        for (a, b) in turned(a).flat_map(|a| turned(b).map(move |b| (a, b))) {
            let tag = format!("r {r}, {} {:?}, {} {:?}", a.down, a.sense, b.down, b.sense);
            let found = curves(&tag, &a, &b);
            assert_eq!(found.len(), pieces, "{tag}");
            let top = found
                .iter()
                .flat_map(|c| {
                    (0..=100)
                        .map(|i| c.span.min() + c.span.length() * f64::from(i) / 100.0)
                        .map(|t| c.curve.point(t).z)
                })
                .fold(0.0, f64::max);
            assert!((top - 4.0 - r).abs() <= TOL, "{tag}: {top}");
        }
    }
}

/// The isolated points, no curve beside them.
fn points(tag: &str, a: &Ring, b: &Ring) -> Vec<Point3> {
    match solve(a, b).as_solved() {
        Some(Intersection::Empty) => Vec::new(),
        Some(Intersection::Pieces { curves, points }) => {
            assert!(curves.is_empty(), "{tag}: {curves:?}");
            points.iter().map(|p| p.point).collect()
        }
        other => panic!("{tag}: {other:?}"),
    }
}

/// Two extents that hold one place of the section between them, on a side of each, meet there: a
/// quarter of one tube above the line of centres and one of the other below it, up to an overlap
/// or a gap within the tolerance, and an extent that starts at the wall where the section ends.
#[test]
fn a_place_on_the_sides_of_both() {
    let outside = |x: f64, u: [f64; 2]| Ring {
        v: [-FRAC_PI_2, FRAC_PI_2],
        u,
        ..Ring::new(x, 9.0, 1.0)
    };
    for (d, high) in [(19.0, 0.75_f64.sqrt()), (18.0, 1.0)] {
        for (over, held) in [(0.0, true), (0.4, true), (-0.4, true), (-4.0, false)] {
            let tag = format!("d {d}, {over} over");
            let a = outside(0.0, [-over * TOL / 10.0, FRAC_PI_2]);
            let b = outside(d, [PI, 1.5 * PI]);
            let mut found = points(&tag, &a, &b);
            found.sort_by(|p, q| p.z.total_cmp(&q.z));
            let at = [-high, high].map(|w| Point3::new(0.5 * d, 0.0, 4.0 + w));
            assert_eq!(found.len(), if held { 2 } else { 0 }, "{tag}: {found:?}");
            for (p, q) in found.iter().zip(at) {
                assert!(p.distance(q) <= TOL, "{tag}: {p:?}");
            }
        }
    }
    let [a, b] = rounded(10.0, 10.0, 18.0, 1.0);
    let [x, y] = foot(10.0, 10.0, 18.0);
    let past = Ring {
        u: [fmath::atan2(y, x), PI],
        ..a
    };
    let found = points("from the foot on", &past, &b);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].distance(Point3::new(x, y, 4.0)) <= TOL,
        "{found:?}"
    );
}

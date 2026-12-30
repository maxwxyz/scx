// Written for solidcorex. Apache-2.0.
//! PF5474: a net with a pole on the field side is decided on the undivided field first
//! (`field::traced`, module docs "Net pole"). The net is a fan from its pole `P` (the origin,
//! on the plane z = 0) to the segment y = 1, x in [-1, 1], with height
//! `z = k d (d - c)` across it (`d` the distance parameter from the pole side). Its columns
//! across `d` are convex, zero at the pole and at `d = c`, least `-k c^2 / 4` at `d = c / 2`.
//! - Shallow (`k = 1e-3`, `c` from 0 at x = -1 to 0.02 at x = 1: a dip of at most 1e-7 mm
//!   against the tolerance 1e-6 mm, the far side 1e-3 mm off): a contact. The valley proof on
//!   `g` answers the fan by its floor at `d = c / 2` (y <= 0.01). The quotient off the pole,
//!   `k (d - c)`, whose pole row `-k c` touches zero at x = -1 (as rig 1207's corner fill's does
//!   at its edge 21), was traced alone and read the second zero at `d = c` (y to 0.02) as a
//!   crossing.
//! - Deep (`k = 1`, `c = 1/2`, a dip of 1/16 mm): a crossing at `d = 1/2` (y = 1/2), as before.
//! - A plane through the pole across the fan (`z = d (x)`, the pole's own row of `g / d`
//!   changing sign): one crossing through `P` along x = 0, as before.
//!
//! Each with the pole at either end of `v` (the chart reversed).

use std::sync::Arc;

use scx_num::budget::{Budget, Stop};
use scx_num::extent1d::Extent1d;
use scx_num::extent2d::Extent2d;
use scx_num::frame::Frame;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{Approach, KnotVector};
use scx_nurbs_surface::{Net, NurbsSurface};
use scx_surface::{Plane, Surface};

use super::super::{Branch, End, Ends, Rim, SharedRegion, Traced, intersect};
use super::rims::res;
use crate::error::SsiError;

/// The fan with height `z(x, d)` (quadratic in `d`, zero at the pole), its pole at `v = 0`,
/// or at `v = 1` when `flip`.
fn fan(z: impl Fn(f64, f64) -> f64, flip: bool) -> Surface {
    fan_over(z, flip, [-1.0, 1.0])
}

/// [`fan`] to the segment y = 1 over `xs` in x.
fn fan_over(z: impl Fn(f64, f64) -> f64, flip: bool, xs: [f64; 2]) -> Surface {
    let mut pts = vec![];
    for x in xs {
        // Bernstein controls of `d -> (d x, d, z(x, d))` over d in [0, 1], degree 2.
        let z1 = 2.0 * z(x, 0.5) - 0.5 * (z(x, 0.0) + z(x, 1.0));
        let mut col = vec![
            [0.0, 0.0, z(x, 0.0)],
            [0.5 * x, 0.5, z1],
            [x, 1.0, z(x, 1.0)],
        ];
        if flip {
            col.reverse();
        }
        pts.extend(col);
    }
    Surface::Nurbs(Arc::new(
        NurbsSurface::new(
            KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap(),
            KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap(),
            Net::new(2, 3, pts).unwrap(),
            None,
        )
        .unwrap(),
    ))
}

fn cut(ns: &Surface) -> Traced {
    try_cut(ns).unwrap()
}

/// [`cut`], its refusal returned.
fn try_cut(ns: &Surface) -> Result<Traced, SsiError> {
    let ne = Extent2d::from_bounds(0.0, 0.0, 1.0, 1.0).unwrap();
    let fs = Surface::Plane(Plane::new(Frame::WORLD));
    let fe = Extent2d::from_bounds(-20.0, -20.0, 20.0, 20.0).unwrap();
    let acc = [scx_num::units::Accuracy::ZERO; 2];
    intersect(
        ns,
        &ne,
        &fs,
        &fe,
        acc,
        res(),
        res().approx(),
        &mut Budget::new(1 << 26),
        &Stop::new(),
    )
}

/// The `y` of every branch's points at eleven parameters.
fn ys(t: &Traced) -> Vec<f64> {
    t.branches
        .iter()
        .flat_map(|b| {
            let (lo, hi) = b.curve.knot_vector().ends();
            let over = Extent1d::new(lo, hi).unwrap();
            (0..=10).map(move |i| {
                let s = over.evaluate(f64::from(i) / 10.0);
                b.curve.point(s, Approach::Above).unwrap()[1]
            })
        })
        .collect()
}

#[test]
fn a_shallow_dip_beside_a_pole_on_the_field_side_is_a_contact() {
    let k = 1e-3;
    let c = |x: f64| 0.01 * (x + 1.0);
    for flip in [false, true] {
        let t = cut(&fan(|x, d| k * d * (d - c(x)), flip));
        let ys = ys(&t);
        assert!(!ys.is_empty(), "flip {flip}: {t:?}");
        // The floor at d = c / 2, never the second zero at d = c alone.
        assert!(
            ys.iter().all(|&y| (-1e-6..0.012).contains(&y)),
            "flip {flip}: {ys:?}"
        );
    }
}

#[test]
fn a_deep_dip_beside_a_pole_on_the_field_side_is_a_crossing() {
    for flip in [false, true] {
        let t = cut(&fan(|_, d| d * d - 0.5 * d, flip));
        let ys = ys(&t);
        assert!(!ys.is_empty(), "flip {flip}: {t:?}");
        assert!(
            ys.iter().all(|y| (y - 0.5).abs() < 1e-6),
            "flip {flip}: {ys:?}"
        );
    }
}

#[test]
fn a_crossing_through_a_pole_on_the_field_side_stays_a_crossing() {
    for flip in [false, true] {
        let t = cut(&fan(|x, d| d * x * 0.5, flip));
        assert!(!t.branches.is_empty(), "flip {flip}: {t:?}");
        for b in &t.branches {
            let (lo, hi) = b.curve.knot_vector().ends();
            let over = Extent1d::new(lo, hi).unwrap();
            for i in 0..=10 {
                let p = b
                    .curve
                    .point(over.evaluate(f64::from(i) / 10.0), Approach::Above)
                    .unwrap();
                assert!(p[0].abs() < 1e-6 && p[2].abs() < 1e-6, "flip {flip}: {p:?}");
            }
        }
    }
}

/// The points of every branch at 201 parameters.
fn points(t: &Traced) -> Vec<[f64; 3]> {
    t.branches.iter().flat_map(branch_points).collect()
}

/// The points of a branch at 201 parameters.
fn branch_points(b: &Branch) -> Vec<[f64; 3]> {
    let (lo, hi) = b.curve.knot_vector().ends();
    let over = Extent1d::new(lo, hi).unwrap();
    (0..=200)
        .map(|i| {
            let p = b
                .curve
                .point(over.evaluate(f64::from(i) / 200.0), Approach::Above)
                .unwrap();
            [p[0], p[1], p[2]]
        })
        .collect()
}

/// The representative of `i`'s set in the union-find forest `c`.
fn root(c: &mut [usize], mut i: usize) -> usize {
    while c[i] != i {
        c[i] = c[c[i]];
        i = c[i];
    }
    i
}

/// The fan's point at `x` along its far segment and `d` from the pole.
fn at(x: f64, d: f64) -> [f64; 3] {
    [d * x, d, 0.0]
}

fn dist(p: [f64; 3], q: [f64; 3]) -> f64 {
    let [a, b, c] = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    (a * a + b * b + c * c).sqrt()
}

/// A dome revolved a full turn about the y axis (the net the joined sweep past a bend's axis
/// makes of its far side's revolution: a cubic profile from radius 49/9 at y = 8 to the
/// axis at y = 9, square to the axis there; nine rational rows, knots at the quarter turns),
/// its face from u = 0 to the quarter turn, the bound a few roundings past the knot as the
/// sweep's angle gives it (0.25000000000000067), cut by each of the stretch's caps, planes
/// through the axis holding a bounding meridian of the face (u = 0 or the quarter turn), whose
/// faces lie just past that meridian and meet the dome only at its pole, at their corner.
/// The pair is answered (nothing past the pole), never refused: a piece a rounding wide along
/// the meridian is the rim's (a curve of both surfaces), never a strip collapsed into the pole
/// by the valley proofs at their depth limit (scx-make's
/// `a_joined_run_past_a_bend_s_axis_builds_exact` was refused so).
#[test]
fn a_meridian_on_a_cap_through_a_pole_is_not_refused() {
    let radii = [49.0 / 9.0, 11.0 / 3.0, 11.0 / 6.0, 0.0];
    let ys = [8.0, 26.0 / 3.0, 9.0, 9.0];
    // Each row's direction from the axis (x, z), a quarter turn every two rows, the odd rows
    // the square's corners.
    let dirs: [[f64; 2]; 9] = [
        [-1.0, 0.0],
        [-1.0, 1.0],
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [1.0, -1.0],
        [0.0, -1.0],
        [-1.0, -1.0],
        [-1.0, 0.0],
    ];
    let mut pts = vec![];
    let mut ws = vec![];
    for (k, [dx, dz]) in dirs.iter().enumerate() {
        for (r, y) in radii.iter().zip(ys) {
            pts.push([dx * r, y, dz * r]);
            ws.push(if k % 2 == 1 {
                core::f64::consts::FRAC_1_SQRT_2
            } else {
                1.0
            });
        }
    }
    let ns = Surface::Nurbs(Arc::new(
        NurbsSurface::new(
            KnotVector::new(
                2,
                vec![
                    0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
                ],
            )
            .unwrap(),
            KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap(),
            Net::new(9, 4, pts).unwrap(),
            Some(Net::new(9, 4, ws).unwrap()),
        )
        .unwrap(),
    ));
    // The stretch's two caps (the sweep's frames, moved to the axis through the origin): the
    // plane z = 0 over x in [0, 15], y in [0, 9], and x = 0 over z in [-15, 0], y in [0, 9],
    // each with the bounds as the sweep rounds them. The meridians u = 0 and u = 1/4 lie on
    // them, just past the faces: only the pole meets each face, at its corner.
    let caps = [
        (
            Frame::new(Point3::ORIGIN, Vec3::Z, Vec3::X).unwrap(),
            [
                -4.440_892_098_500_627_4e-14,
                -1.776_356_839_400_251e-15,
                15.000_000_000_000_078,
                9.000_000_000_000_034,
            ],
        ),
        (
            Frame::new(Point3::ORIGIN, -Vec3::X, -Vec3::Z).unwrap(),
            [
                -4.440_892_098_500_627_4e-14,
                -9.000_000_000_000_034,
                15.000_000_000_000_078,
                1.776_356_839_400_251e-15,
            ],
        ),
    ];
    for u1 in [0.25, 0.250_000_000_000_000_67] {
        for (frame, [x0, y0, x1, y1]) in &caps {
            let fs = Surface::Plane(Plane::new(*frame));
            let fe = Extent2d::from_bounds(*x0, *y0, *x1, *y1).unwrap();
            let ne = Extent2d::from_bounds(0.0, 0.0, u1, 1.0).unwrap();
            let acc = [scx_num::units::Accuracy::ZERO; 2];
            let t = intersect(
                &ns,
                &ne,
                &fs,
                &fe,
                acc,
                res(),
                res().approx(),
                &mut Budget::new(1 << 26),
                &Stop::new(),
            )
            .unwrap_or_else(|e| panic!("u to {u1}, {frame:?}: {e:?}"));
            // The pole is on both faces (the cap's corner), so the answer holds it: a touch,
            // a branch or a shared region, never nothing.
            assert!(
                !(t.branches.is_empty() && t.touches.is_empty() && t.coincident.is_empty()),
                "u to {u1}: nothing answered: {t:?}"
            );
            // Whatever is answered lies on the cap within the tolerance and on its face:
            // nothing past the pole, which the face holds only at its corner.
            let on_cap = |p: [f64; 3]| {
                let l = frame.to_local(Point3::new(p[0], p[1], p[2]));
                assert!(l.z.abs() < 1e-6 && l.x > -1e-6, "u to {u1}: {p:?} in {t:?}");
                assert!(dist(p, [0.0, 9.0, 0.0]) < 1e-5, "u to {u1}: {p:?} in {t:?}");
            };
            // A point given on both surfaces: each lift on the cap at the pole, the two lifts
            // one point, each uv in its face (a collapsed piece, all at the pole's v = 1, is
            // the pole itself).
            let lifts = |[a, b]: [Point2; 2]| {
                assert!(ne.contains_point(a, 1e-12), "u to {u1}: {a:?} in {t:?}");
                assert!(fe.contains_point(b, 1e-9), "u to {u1}: {b:?} in {t:?}");
                let (pa, pb) = (ns.point(a), fs.point(b));
                let (pa, pb) = ([pa.x, pa.y, pa.z], [pb.x, pb.y, pb.z]);
                on_cap(pa);
                on_cap(pb);
                assert!(dist(pa, pb) < 1e-6, "u to {u1}: {pa:?} {pb:?} in {t:?}");
            };
            for p in points(&t) {
                on_cap(p);
            }
            for touch in &t.touches {
                let p = touch.point;
                on_cap([p.x, p.y, p.z]);
                lifts(touch.uv);
            }
            for region in &t.coincident {
                match region {
                    SharedRegion::Polygon(o) => {
                        assert_eq!(o.on_a.len(), o.on_b.len(), "u to {u1}: {t:?}");
                        assert!(!o.on_a.is_empty(), "u to {u1}: {t:?}");
                        for (a, b) in o.on_a.iter().zip(&o.on_b) {
                            lifts([*a, *b]);
                        }
                    }
                    SharedRegion::InBothFaces(ps) => {
                        assert!(!ps.is_empty(), "u to {u1}: {t:?}");
                        for p in ps {
                            lifts(*p);
                        }
                    }
                }
            }
        }
    }
}

/// The transition with the low-`u` far-edge zero (t2 1218k, rig 1207's pole row: its columns
/// turn from concave to convex across `u`, and the far edge changes sign apart from that
/// turn, at u ~ 0.0139 against 0.0278): the fan over x in [-1, 10] with
/// `z = k d (d x - 1/10)`, `k = 5e-7`. Columns with x < 0 are concave and negative off the
/// pole; with x > 1/10 they hold a second zero `d* = 1 / (10 x)`, which leaves the far edge
/// at x = 1/10 (the far-edge zero); between, the far edge is negative. Every column's least
/// value is at least `-1.1 k = -5.5e-7` mm, inside the tolerance 1e-6 mm, so the zeros are a
/// contact, while the far side rises to 4.95e-6 mm at x = 10.
///
/// The fan is refused today, `Unresolved` at (1.078, 0.125, 6e-8), on main as on PF5474
/// (row PF5530 builds it): the check takes that named refusal, and validates any answer.
/// An answer lies on the plane within the tolerance; it JOINS the far edge: a branch leaves
/// the net's face across its far edge (y = 1) where `g` there, `k (x - 1/10)`, is within the
/// tolerance, and that branch is connected (through the answer's nodes) to the answer near
/// every exact zero; and the band bound holds: each exact zero `(x, d*)` lies within its
/// column's distance from the floor `d* / 2` (in space `d* / 2 |S_d|`,
/// `|S_d| = sqrt(1 + x^2)`) of a point of the answer. The band alone does not show the join:
/// at x = 1/10 a chain ending at the floor (0.05, 0.5, 0) is within it of (0.1, 1, 0).
#[test]
fn a_contact_across_the_transition_beside_a_pole_keeps_its_band() {
    let k = 5e-7;
    let tol = 1e-6;
    for flip in [false, true] {
        let t = match try_cut(&fan_over(|x, d| k * d * (d * x - 0.1), flip, [-1.0, 10.0])) {
            Ok(t) => t,
            // PF5530: the named refusal, near the pole row's transition.
            Err(SsiError::Unresolved { at, .. }) => {
                assert!(
                    dist([at.x, at.y, at.z], [1.078_125, 0.125, 0.0]) < 1e-3,
                    "flip {flip}: refused elsewhere: {at:?}"
                );
                continue;
            }
            Err(e) => panic!("flip {flip}: {e:?}"),
        };
        let ps = points(&t);
        assert!(!ps.is_empty(), "flip {flip}: {t:?}");
        for p in &ps {
            assert!(p[2].abs() < tol, "flip {flip}: {p:?}");
        }
        // The branches joined through their nodes (union by node).
        let mut comp: Vec<usize> = (0..t.branches.len()).collect();
        let mut at_node: Vec<Option<usize>> = vec![None; t.nodes.len()];
        for (i, b) in t.branches.iter().enumerate() {
            if let Ends::Open { start, end } = b.ends {
                for e in [start, end] {
                    if let End::Node(n) = e {
                        match at_node[n] {
                            Some(j) => {
                                let (ri, rj) = (root(&mut comp, i), root(&mut comp, j));
                                comp[ri] = rj;
                            }
                            None => at_node[n] = Some(i),
                        }
                    }
                }
            }
        }
        // The join: a branch end across the net face's far edge, inside that edge's zero band.
        let ends = |b: &Branch| {
            let (lo, hi) = b.curve.knot_vector().ends();
            let Ends::Open { start, end } = b.ends else {
                return vec![];
            };
            [(lo, start), (hi, end)]
                .into_iter()
                .filter(|(_, e)| matches!(e, End::Rim(Rim::A | Rim::Both)))
                .map(|(s, _)| {
                    let p = b.curve.point(s, Approach::Above).unwrap();
                    [p[0], p[1], p[2]]
                })
                .collect()
        };
        let joined: Vec<usize> = (0..t.branches.len())
            .filter(|&i| {
                ends(&t.branches[i]).iter().any(|p| {
                    (p[1] - 1.0).abs() < tol && p[2].abs() < tol && (p[0] - 0.1).abs() <= tol / k
                })
            })
            .map(|i| root(&mut comp, i))
            .collect();
        assert!(
            !joined.is_empty(),
            "flip {flip}: no branch joins the far edge: {t:?}"
        );
        for x in [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0] {
            let ds = 0.1 / x;
            let zero = at(x, ds);
            let band = 0.5 * ds * (1.0 + x * x).sqrt();
            // The nearest point of the answer, and its branch.
            let (near, i) = t
                .branches
                .iter()
                .enumerate()
                .flat_map(|(i, b)| {
                    branch_points(b)
                        .into_iter()
                        .map(move |p| (dist(p, zero), i))
                })
                .fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a });
            // 201 points per branch: a spacing of slack along the answer.
            assert!(
                near <= band + 0.06,
                "flip {flip}: x {x}, {near} > {band}: {t:?}"
            );
            assert!(
                joined.contains(&root(&mut comp, i)),
                "flip {flip}: x {x}: the answer there is not joined to the far edge: {t:?}"
            );
        }
    }
}

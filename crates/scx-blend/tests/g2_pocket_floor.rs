// Written for solidcorex. Apache-2.0.
//! #506. Cut the outline left by the top round. A circle fitted to that outline
//! would erase the very variation in curvature that matters at the floor.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use core::f64::consts::PI;

use crate::sc::b3::edge_near;
use crate::sc::b5::{blend_sampled, full_clean_sampled, g2_ask, round_ask, with_settings};
use crate::sc::{block, chain, edge_at, mm, p2};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Proofs, Scratch, Settings};
use scx_brep::{Brep, EdgeId, EdgeShape, Face};
use scx_curve::{Curve, Measure};
use scx_make::{Span, extrude_joined};
use scx_mass::{MassSpec, RelAccuracy, edge_length, mass};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::{Frame, Sense};
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{Approach, NurbsCurve};
use scx_planar::{Region, Segment, nurbs_segments};
use scx_surface::Surface;

const RADII: [f64; 8] = [1.5, 1.6, 1.7, 1.8, 1.86, 1.9, 1.96, 1.98];

fn flat(body: &Brep, z: f64) -> Face<'_> {
    let mut faces = body.faces().filter(|f| {
        matches!(f.surface(), Surface::Plane(p)
            if (p.frame().origin().z - z).abs() < 1e-9 && p.frame().z().z.abs() > 0.99)
    });
    let face = faces.next().expect("flat face at the requested height");
    assert!(faces.next().is_none());
    assert_eq!(face.loops().len(), 1);
    face
}

fn blank(g2: bool) -> Brep {
    let b = block([-30., -30., 0.], [60., 60., 24.]);
    let edges =
        [[30., 30.], [30., -30.], [-30., 30.], [-30., -30.]].map(|[x, y]| edge_at(&b, [x, y, 12.]));
    let b = blend_sampled(&b, &[round_ask(edges.to_vec(), 8.)]).expect("uprights");
    let rim = chain(&b, &[edge_at(&b, [0., -30., 24.])]);
    assert_eq!(rim.len(), 8);
    let ask = if g2 {
        g2_ask(rim, 6.)
    } else {
        round_ask(rim, 6.)
    };
    blend_sampled(&b, &[ask]).expect("top round")
}

// Read each trimmed edge in loop order. Keep the weights and join the Bezier
// spans of one spline into one extruded wall, even at an inserted knot.
fn cut_top(b: &Brep) -> Brep {
    let xy = |p: Point3| p2(p.x, p.y);
    let mut outer = Vec::new();
    let mut joins = Vec::new();
    for u in flat(b, 24.).uses() {
        let EdgeShape::Curve { curve, interval } = u.edge().shape() else {
            panic!("collapsed top edge")
        };
        let a = xy(u.start().point());
        let b = xy(u.end().point());
        let parts = match curve {
            Curve::Line(_) => vec![Segment::line(a, b)],
            Curve::Circle(c) => {
                let centre = xy(c.frame().origin());
                let sense = if (a - centre).cross(b - centre) > 0.0 {
                    Sense::Forward
                } else {
                    Sense::Reversed
                };
                vec![Segment::arc(centre, a, b, sense)]
            }
            Curve::Nurbs(n) => {
                let n = n.trimmed(*interval).unwrap();
                let n = if u.sense() == Sense::Reversed {
                    n.reversed()
                } else {
                    n
                };
                let points = n.points().iter().map(|&[x, y, _]| [x, y]).collect();
                let planar = NurbsCurve::new(
                    n.knot_vector().clone(),
                    points,
                    n.weights().map(<[_]>::to_vec),
                )
                .unwrap();
                nurbs_segments(&planar).expect("top edge as exact profile segments")
            }
            _ => panic!("unexpected top edge {curve:?}"),
        };
        joins.extend((0..parts.len()).map(|i| i > 0));
        outer.extend(parts);
    }
    cut(b, outer, joins)
}

fn cut(b: &Brep, outer: Vec<Segment>, joins: Vec<bool>) -> Brep {
    let profile = Region::new(outer, vec![], b.resolution()).expect("pocket outline");
    let settings = Settings::new().with_proofs(Proofs::Sample);
    let tool = with_settings(&settings, |cx| {
        extrude_joined(
            &profile,
            &[joins],
            &Frame::WORLD,
            Span::new(mm(14.), mm(24.)),
            cx,
        )
    })
    .expect("extruded top")
    .body;
    with_settings(&settings, |cx| boolean(b, &tool, BooleanOp::Subtract, cx))
        .expect("pocket cut")
        .body
}

fn checked_volume(b: &Brep, label: &str) -> f64 {
    full_clean_sampled(b, label);
    let mut regions = b.regions().filter(|r| r.is_solid());
    assert_eq!(regions.next().unwrap().shells().count(), 1);
    assert!(regions.next().is_none());
    assert!(b.edges().all(|e| e.fins().len() == 2));
    let holes: usize = b.faces().map(|f| f.loops().len() - 1).sum();
    assert_eq!(
        b.vertices().count() + b.faces().count(),
        b.edges().count() + 2 + holes
    );
    let m = mass(
        b,
        &MassSpec::new(RelAccuracy::new(1e-9).unwrap()),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap_or_else(|e| panic!("{label}: {e}"));
    let i = m.inertia().unwrap();
    assert!(m.centroid().unwrap().is_finite());
    assert!(m.volume > 0.0 && m.area > 0.0);
    assert!(
        [
            m.mass(),
            m.area,
            m.error.volume,
            i.xx,
            i.yy,
            i.zz,
            i.xy,
            i.yz,
            i.zx
        ]
        .into_iter()
        .all(f64::is_finite)
    );
    m.volume
}

// A ball on a vertical wall touches it r above the old edge. Its floor
// contact is r along the inward normal. Check both on the new boundary.
fn contacts(before: &Brep, edges: &[EdgeId], after: &Brep, r: f64) {
    let zone = after.resolution().zone().mm();
    let floor = flat(after, 14.);
    for &id in edges {
        let EdgeShape::Curve { curve, interval } = before.edge(id).unwrap().shape() else {
            panic!("collapsed floor edge")
        };
        let j = curve.jet::<1>(interval.mid(), Approach::Above);
        let [v] = j.d;
        let mut inward = *Vec3::Z.cross(v).normalized().unwrap();
        if inward.dot(Point3::ORIGIN - j.point) < 0.0 {
            inward = -inward;
        }
        let foot = edge_near(after, j.point + inward * r, zone);
        assert!(floor.uses().any(|u| u.edge().id() == foot));
        let wall = edge_near(after, j.point + Vec3::Z * r, zone);
        let strip = after
            .edge(foot)
            .unwrap()
            .fins()
            .find(|f| f.face != floor.id())
            .unwrap()
            .face;
        assert!(after.edge(wall).unwrap().fins().any(|f| f.face == strip));
    }
}

fn sweep(pocket: &Brep, radii: &[f64]) {
    let edges = chain(pocket, &[edge_at(pocket, [0., -24., 14.])]);
    assert_eq!(edges.len(), 8);
    assert_eq!(flat(pocket, 14.).uses().count(), edges.len());
    let mut perimeter = 0.0;
    for &id in &edges {
        perimeter += edge_length(
            pocket.edge(id).unwrap(),
            RelAccuracy::new(1e-10).unwrap(),
            &mut Budget::unlimited(),
            &Stop::new(),
        )
        .unwrap()
        .value;
    }
    let initial = checked_volume(pocket, "unrounded pocket");
    let mut previous = initial;
    let mut failures = Vec::new();
    for &r in radii {
        let rounded = match blend_sampled(pocket, &[round_ask(edges.clone(), r)]) {
            Ok(b) => b,
            Err(e) => {
                failures.push((r, e.to_string()));
                continue;
            }
        };
        let volume = checked_volume(&rounded, &format!("floor R{r}"));
        contacts(pocket, &edges, &rounded, r);
        assert!(volume > previous, "R{r}: {volume} after {previous}");
        // At distance s inwards the parallel perimeter is P - 2 pi s.
        // Integrate against r - sqrt(r² - (r-s)²) from 0 to r. Allow one
        // document zone on the swept quarter-circle surface.
        let gain = perimeter * (1. - PI / 4.) * r * r - 2. * PI * (5. / 6. - PI / 4.) * r * r * r;
        let allowance = pocket.resolution().zone().mm() * perimeter * PI * r / 2.;
        assert!(
            (volume - initial - gain).abs() < allowance,
            "R{r}: {volume} vs {initial} + {gain}"
        );
        previous = volume;
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn floor_under_a_g2_round() {
    sweep(&cut_top(&blank(true)), &RADII);
}

#[test]
fn floor_under_a_circular_round() {
    sweep(&cut_top(&blank(false)), &RADII);
}

#[test]
fn the_actual_g2_corners_have_room_for_the_ball() {
    let b = blank(true);
    let mut corners = 0;
    for u in flat(&b, 24.).uses() {
        let EdgeShape::Curve { curve, interval } = u.edge().shape() else {
            panic!("collapsed edge")
        };
        if matches!(curve, Curve::Line(_)) {
            continue;
        }
        assert!(matches!(curve, Curve::Nurbs(_)), "G2 corner: {curve:?}");
        let gap = 1e-4;
        let mut budget = Budget::unlimited();
        let stop = Stop::new();
        let lo = curve
            .least(*interval, Measure::Curvature, gap, &mut budget, &stop)
            .unwrap();
        let hi = curve
            .greatest(*interval, Measure::Curvature, gap, &mut budget, &stop)
            .unwrap();
        assert!(
            lo.value - gap > 0.49 && hi.value + gap < 1. / 1.98,
            "{lo:?} .. {hi:?}"
        );
        corners += 1;
    }
    assert_eq!(corners, 4);
}

// A separate pocket with four tangent lines and four rational quadratic
// corners. Keep even the exact quarter circle in rational form.
fn control(w: f64) -> Brep {
    let mut profile = Vec::new();
    for (x, y) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] {
        let p = |a, b| p2(x * a - y * b, y * a + x * b);
        profile.push(Segment::line(p(24., -22.), p(24., 22.)));
        profile.push(Segment::rational(p(24., 22.), p(24., 24.), p(22., 24.), w).unwrap());
    }
    cut(&block([-30., -30., 0.], [60., 60., 24.]), profile, vec![])
}

#[test]
fn the_rational_circle_still_has_room_at_1_98() {
    let pocket = control(core::f64::consts::FRAC_1_SQRT_2);
    sweep(&pocket, &[1.5, 1.96, 1.98]);
}

#[test]
fn the_flatter_middle_changes_the_limit_at_the_ends() {
    use scx_blend::InsertError;

    let pocket = control(0.70);
    let edges = chain(&pocket, &[edge_at(&pocket, [0., -24., 14.])]);
    assert_eq!(edges.len(), 8);
    for r in [1.96, 1.98] {
        match blend_sampled(&pocket, &[round_ask(edges.clone(), r)]) {
            Ok(b) => {
                checked_volume(&b, &format!("limit R{r}"));
                contacts(&pocket, &edges, &b, r);
            }
            Err(InsertError::TooLarge { fits, .. }) => assert!(fits <= 1.96),
            Err(e) => panic!("R{r}: {e:?}"),
        }
    }
    sweep(&pocket, &[1.5]);
}

// #506, comment 8116078877. With u = t(1-t) and D the weight polynomial,
// differentiating the rational quadratic gives rho = 4 q^(3/2) / w.
// q increases strictly with u for w < 1/sqrt(2), so there can be only
// one crossing on each half. The endpoints have rho = 4 w².
fn rho(w: f64, t: f64) -> f64 {
    let u = t * (1. - t);
    let d = 1. - 2. * (1. - w) * u;
    let q = w * w + 2. * (1. - 2. * w * w) * u * (w + (1. - w) * (1. - w) * u) / (d * d);
    4. * q * q.sqrt() / w
}

#[test]
fn the_two_offset_singularities_survive_reversal_and_knot_insertion() {
    use core::f64::consts::FRAC_1_SQRT_2;
    use scx_curve::Property;
    use scx_nurbs::KnotVector;

    for w in [FRAC_1_SQRT_2, 0.70] {
        let c = NurbsCurve::new(
            KnotVector::new(2, vec![0., 0., 0., 1., 1., 1.]).unwrap(),
            vec![[2., 0., 0.], [2., 2., 0.], [0., 2., 0.]],
            Some(vec![1., w, 1.]),
        )
        .unwrap();
        let split = c.insert_knot(0.5, 1).unwrap();
        for n in [c.reversed(), c, split.reversed(), split] {
            let domain = n.domain();
            let curve = Curve::from(n);
            for t in [0., 0.25, 0.5, 0.75, 1.] {
                let [v, a] = curve.jet::<2>(t, Approach::Above).d;
                let speed = v.length();
                let radius = speed * speed * speed / v.cross(a).length();
                assert!((radius - rho(w, t)).abs() < 1e-12);
            }
            for r in [1.5, 1.96, 1.98] {
                let zeros = curve
                    .property_zeros(
                        domain,
                        Property::Radius(r),
                        1e-10,
                        &mut Budget::unlimited(),
                        &Stop::new(),
                    )
                    .unwrap();
                if w == FRAC_1_SQRT_2 || r < 1.96 {
                    assert!(zeros.is_empty(), "w={w} R{r}: {zeros:?}");
                    continue;
                }
                let [left, right] = zeros.as_slice() else {
                    panic!("w={w} R{r}: {zeros:?}")
                };
                assert!(left.end() < 0.5 && right.start() > 0.5);
                for t in [left.start(), right.end()] {
                    assert!((rho(w, t) - r).abs() < 1e-9, "R{r}: {zeros:?}");
                }
                if r > 1.96 {
                    assert!(left.start() > 0. && right.end() < 1.);
                } else {
                    assert!(left.start() < 1e-8 && right.end() > 1. - 1e-8);
                }
            }
        }
    }
}

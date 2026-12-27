// Written for solidcorex. Apache-2.0.
//! #652. Move the operands before the Boolean. A point of tangency must still admit a
//! closed solid, a proved shell sign, a decided face check and a display mesh.

#![allow(clippy::unwrap_used, clippy::panic)]
// The independent volume formula and the 37 degree input seam.
#![allow(clippy::disallowed_methods)]

use core::f64::consts::PI;

use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeShape};
use scx_check::{Contacts, Finding, Scope, check, contract};
use scx_mass::RelAccuracy;
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::Frame;
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_tess::{TessSpec, tessellate};
use scx_testkit::bodies::made::{cylinder, sphere};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

fn place(distance: f64, turned: bool) -> Affine {
    let origin = Point3::new(distance, -0.7 * distance, 0.3 * distance);
    if !turned {
        return Affine::from_axes(X, Y, Z, origin);
    }
    Affine::from_axes(
        Vec3::new(0.8, 0.6 * 12.0 / 13.0, 0.6 * 5.0 / 13.0),
        Vec3::new(-0.6, 0.8 * 12.0 / 13.0, 0.8 * 5.0 / 13.0),
        Vec3::new(0.0, -5.0 / 13.0, 12.0 / 13.0),
        origin,
    )
}

fn moved(b: Brep, by: &Affine) -> Brep {
    let doc = Document::default();
    let mut draft = b.into_draft();
    draft.transform(by, &doc).unwrap();
    draft.finish(&doc).unwrap().0
}

/// Print only the evidence at the node when a regression fails in CI.
fn report(b: &Brep, touch: Point3) {
    use scx_num::interval::Ivl;
    for face in b.faces() {
        for u in face.uses() {
            let scx_brep::UseGeom::Pcurve {
                curve: uv,
                interval,
            } = u.geom()
            else {
                continue;
            };
            let EdgeShape::Curve {
                curve: scx_curve::Curve::Nurbs(c),
                ..
            } = u.edge().shape()
            else {
                continue;
            };
            for t in [interval.min(), interval.max()] {
                let p = Point3::from(c.point(t, scx_nurbs::Approach::Above).unwrap());
                if p.distance(touch) < 0.1 {
                    eprintln!(
                        "face {:?} edge {:?}, degree {} of {} controls, [{:.12},{:.12}] t={t:?} delta {:?}, uv {:?}, enclosure {:?}",
                        face.id(),
                        u.edge().id(),
                        c.degree(),
                        c.points().len(),
                        interval.min(),
                        interval.max(),
                        p - touch,
                        uv.point(t),
                        uv.point_over(Ivl::from(t))
                    );
                }
            }
        }
    }
}

fn verify(pair: [Brep; 2], op: BooleanOp, touch: Point3, expected: f64) {
    let [a, b] = pair;
    let doc = Document::default();
    let stop = Stop::new();
    for proofs in [Proofs::Sample, Proofs::Prove] {
        let settings = Settings::new().with_proofs(proofs);
        let mut scratch = Scratch::new();
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let body = boolean(&a, &b, op, &mut cx).unwrap().body;
        assert_eq!(body.regions().filter(|r| r.is_solid()).count(), 1);
        for edge in body.edges() {
            if matches!(edge.shape(), EdgeShape::Curve { .. }) {
                assert_eq!(edge.fins().len(), 2);
            }
        }
        let acc = RelAccuracy::new(1e-9).unwrap();
        let mut budget = Budget::unlimited();
        let volume = scx_mass::volume(&body, acc, &mut scratch, &mut budget, &stop)
            .unwrap()
            .value;
        assert!(
            (volume - expected).abs() <= 1e-6,
            "{proofs:?} at {touch:?}: {volume} vs {expected}"
        );
        // Read both results afresh under Prove, including a build made under Sample.
        let found = check(&body, &mut PlainCx::new().cx(&doc), Scope::Full).unwrap();
        if !found.undecided.is_empty() {
            report(&body, touch);
        }
        assert!(
            found.undecided.is_empty(),
            "{proofs:?} at {touch:?}: {:?}",
            found.undecided
        );
        for finding in found.list {
            let Finding::VertexNotManifold { vertex, pieces: 2 } = finding else {
                panic!("{proofs:?} at {touch:?}: {finding:?}");
            };
            assert!(
                body.vertex(vertex).unwrap().point().distance(touch)
                    <= body.resolution().zone().mm()
            );
        }
        contract(&body, &mut PlainCx::new().cx(&doc), Contacts::Radial).unwrap_or_else(|e| {
            report(&body, touch);
            let bounds = scx_mass::enclose_volume(&body, expected / 2.0, &mut budget, &stop);
            panic!("{proofs:?} at {touch:?}: {e:?}, enclosure {bounds:?}");
        });
        let chord = (body.span() * 2e-4).max(2e-5);
        let spec = TessSpec::new(Length::from_mm(chord), body.resolution()).unwrap();
        let mesh = tessellate(&body, &spec, &mut budget, &stop).unwrap_or_else(|e| {
            report(&body, touch);
            let bounds = scx_mass::enclose_volume(&body, expected / 2.0, &mut budget, &stop);
            panic!("{proofs:?} at {touch:?}: {e:?}, enclosure {bounds:?}");
        });
        let o = *mesh.positions.first().unwrap();
        let drawn: f64 = mesh
            .triangles
            .iter()
            .map(|t| {
                let [p, q, r] = t.map(|i| *mesh.positions.get(i as usize).unwrap() - o);
                p.dot(q.cross(r)) / 6.0
            })
            .sum();
        let area = scx_mass::area(&body, acc, &mut scratch, &mut budget, &stop)
            .unwrap()
            .value;
        assert!(
            (drawn - volume).abs() <= area * chord + 1e-6,
            "{drawn} vs {volume}"
        );
    }
}

fn drum(distance: f64, turned: bool, seam: Vec3) {
    let doc = Document::default();
    let by = place(distance, turned);
    let rod = |p, z, x, r| {
        let frame = Frame::new(p, z, x).unwrap();
        cylinder(&frame, Length::from_mm(r), Length::from_mm(40.0), &doc)
            .unwrap()
            .body
    };
    let a = rod(Point3::new(0.0, 0.0, -20.0), Z, X, 15.0);
    let b = rod(Point3::new(-20.0, 10.0, 0.0), X, seam, 5.0);
    // The removed rectangles have area 4 (15-y) sqrt((y+15)(y-5)).
    // Integrate with u = y+5 from 10 to 20.
    let removed = 400.0 * 300.0_f64.sqrt() - 4000.0 * 2.0_f64.acosh();
    verify(
        [a, b].map(|b| moved(b, &by)),
        BooleanOp::Subtract,
        by.apply(Point3::new(0.0, 15.0, 0.0)),
        9000.0 * PI - removed,
    );
}

#[test]
fn tangent_bore() {
    for d in [1e3, 1e4] {
        drum(d, false, Y);
    }
}

#[test]
fn distant_bore() {
    for d in [1e5, 1e6] {
        drum(d, false, Y);
    }
}

#[test]
fn turned_tangent_bore() {
    for d in [1e3, 1e4, 1e5] {
        drum(d, true, Y);
    }
}

#[test]
fn most_distant_turned_bore() {
    drum(1e6, true, Y);
}

#[test]
fn turned_bore_with_the_seam_off_the_node() {
    let (sin, cos) = 37.0_f64.to_radians().sin_cos();
    for seam in [Vec3::new(0.0, cos, sin), Z, -Y] {
        drum(1e5, true, seam);
    }
}

#[test]
fn viviani() {
    let doc = Document::default();
    let at = |x, z| Frame::new(Point3::new(x, 0.0, z), Z, X).unwrap();
    let ball = sphere(&at(0.0, 0.0), Length::from_mm(10.0), &doc)
        .unwrap()
        .body;
    let rod = cylinder(
        &at(5.0, -15.0),
        Length::from_mm(5.0),
        Length::from_mm(30.0),
        &doc,
    )
    .unwrap()
    .body;
    // In polar coordinates the common solid extends to radius 10 cos(theta)
    // for -pi/2 <= theta <= pi/2, between the two hemispheres.
    let expected = 2000.0 / 3.0 * (PI - 4.0 / 3.0);
    for d in [1e3, 1e4, 1e5, 1e6] {
        let by = place(d, false);
        verify(
            [ball.clone(), rod.clone()].map(|b| moved(b, &by)),
            BooleanOp::Intersect,
            by.apply(Point3::new(10.0, 0.0, 0.0)),
            expected,
        );
    }
}

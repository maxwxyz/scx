// Written for solidcorex. Apache-2.0.
//! Contacts on a full round through a split or a change of curvature (#669).

use super::*;
use crate::sc::b3::{edge_at, frame, full_clean, p3, with_cx};
use scx_blend::Bend;
use scx_blend::full_trace::{Failure, Trace, trace};
use scx_boolean::{Tool, split_faces};
use scx_brep::FaceId;
use scx_num::vector3d::Vec3;
use scx_surface::{Plane, Surface};

fn faces(b: &Brep, y: [f64; 2], z: f64) -> [FaceId; 3] {
    at_rims(b, y.map(|v| p3(0.0, v, z)))
}

fn at_rims(b: &Brep, picks: [Point3; 2]) -> [FaceId; 3] {
    let edges = picks.map(|p| b.edge(edge_at(b, p)).unwrap());
    let mid = edges[0]
        .fins()
        .map(|f| f.face)
        .find(|&id| edges[1].fins().any(|f| f.face == id))
        .unwrap();
    let [a, b] = edges.map(|e| e.fins().find(|f| f.face != mid).unwrap().face);
    [a, b, mid]
}

fn path(body: &Brep, [a, b, m]: [FaceId; 3]) -> Trace {
    trace(
        body,
        [&[a], &[b], &[m]],
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
}

#[test]
fn a_smooth_split_preserves_the_three_contacts_and_the_round() {
    let b = rect(-20.0, -5.0, 20.0, 5.0, 0.0, 20.0);
    let ids = faces(&b, [-5.0, 5.0], 20.0);
    let one = path(&b, ids);
    let plane = Surface::Plane(Plane::new(frame(
        p3(2.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    )));
    let split = with_cx(|cx| split_faces(&b, &[ids[0]], &[Tool::Surface(&plane)], cx)).unwrap();
    let [left, right, top] = ids.map(|id| split.changes.faces.kept(id));
    assert_eq!(left.len(), 2);
    let many = trace(
        &split.body,
        [&left, &right, &top],
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap();
    for t in [&one, &many] {
        for s in &t.stations {
            close(s.radius.mm(), 5.0);
            close(s.centre.y, 0.0);
            close(s.centre.z, 15.0);
            assert_eq!(s.bend, Bend::Convex);
        }
    }
    let result = run(&split.body, many.rounds.as_ref().unwrap());
    full_clean(&result.done.body, "split wall");
    close(
        vol(&b) - vol(&result.done.body),
        40.0 * 25.0 * (2.0 - PI / 2.0),
    );
}

#[test]
fn cylindrical_walls_along_the_run_give_a_translated_round() {
    // The two arcs have radius 26 and axes through (±19,10). An inside
    // ball at (0,20-r) therefore satisfies 19² + (10-r)² = (26-r)².
    use scx_planar::Sense::Forward;
    let body = extruded(
        vec![
            Segment::line(p2(-5., 0.), p2(5., 0.)),
            Segment::arc(p2(-19., 10.), p2(5., 0.), p2(5., 20.), Forward),
            Segment::line(p2(5., 20.), p2(-5., 20.)),
            Segment::arc(p2(19., 10.), p2(-5., 20.), p2(-5., 0.), Forward),
        ],
        &Frame::WORLD,
        0.,
        40.,
    );
    let [a, b, m] = at_rims(&body, [-5., 5.].map(|x| p3(x, 20., 20.)));
    for ids in [[a, b, m], [b, a, m]] {
        let traced = path(&body, ids);
        for s in &traced.stations {
            close(s.radius.mm(), 215. / 32.);
            close(s.centre.x, 0.);
            close(s.centre.y, 20. - 215. / 32.);
        }
        let asks = traced.rounds.unwrap();
        let [ask] = &asks[..] else {
            panic!("one translated section")
        };
        let Size::Radius(radius) = &ask.size else {
            panic!("constant radius")
        };
        close(radius.mm(), 215. / 32.);
        assert_eq!(ask.edges.len(), 2);
    }
}

#[test]
fn a_curved_wall_gives_the_three_tangent_feet_in_either_order() {
    // y=0 below and the circle x²+(y+10)²=25² above. The centre at
    // x has y=r and (x²+(r+10)²)=(25-r)², hence r=(525-x²)/70.
    let b = extruded(
        vec![
            Segment::line(p2(-15.0, 0.0), p2(15.0, 0.0)),
            Segment::line(p2(15.0, 0.0), p2(15.0, 10.0)),
            Segment::arc(
                p2(0.0, -10.0),
                p2(15.0, 10.0),
                p2(-15.0, 10.0),
                scx_planar::Sense::Forward,
            ),
            Segment::line(p2(-15.0, 10.0), p2(-15.0, 0.0)),
        ],
        &Frame::WORLD,
        0.0,
        20.0,
    );
    let [a, c, m] = faces(&b, [0.0, 15.0], 20.0);
    for ids in [[a, c, m], [c, a, m]] {
        let traced = path(&b, ids);
        assert!(traced.rounds.is_none());
        assert!(traced.stations.iter().any(|s| s.centre.x.abs() < 1e-8));
        for s in traced.stations {
            let x = s.centre.x;
            let r = (525.0 - x * x) / 70.0;
            assert!((s.radius.mm() - r).abs() < 1e-6);
            assert!((s.centre.z - (20.0 - r)).abs() < 1e-6);
            for p in s.contacts {
                assert!(((p - s.centre).length() - r).abs() < 1e-6);
            }
            assert_eq!(s.faces, ids);
        }
    }
}

#[test]
fn approaching_a_wedge_preserves_the_design_range_on_either_material_side() {
    for groove in [false, true] {
        let tool = extruded(
            polygon(&[[-31.0, -15.1], [31.0, -8.9], [31.0, 8.9], [-31.0, 15.1]]),
            &Frame::WORLD,
            0.0,
            40.0,
        );
        let stock = rect(-30.0, -25.0, 30.0, 25.0, -10.0, 35.0);
        let b = combine(
            &stock,
            &tool,
            if groove {
                BooleanOp::Subtract
            } else {
                BooleanOp::Intersect
            },
        );
        let t = path(
            &b,
            faces(&b, [-12.0, 12.0], if groove { 0.0 } else { 35.0 }),
        );
        for s in t.stations {
            close(s.radius.mm(), (12.0 - 0.1 * s.centre.x) / 1.01_f64.sqrt());
            assert_eq!(s.bend, if groove { Bend::Concave } else { Bend::Convex });
            if (s.centre.x - 30.0).abs() < 1e-6 {
                assert_eq!(s.beyond_end, [true, true, false]);
            }
        }
    }
}

#[test]
fn a_kink_a_missing_wall_or_a_spent_budget_is_not_a_trace() {
    let b = rect(-20.0, -5.0, 20.0, 5.0, 0.0, 20.0);
    let [a, c, m] = faces(&b, [-5.0, 5.0], 20.0);
    let stop = Stop::new();
    let groups: [&[FaceId]; 3] = [&[a], &[c], &[m]];
    assert!(matches!(
        trace(&b, groups, &mut Budget::new(0), &stop),
        Err(Failure::Exhausted(_))
    ));
    let mut budget = Budget::unlimited();
    let end = b
        .edge(edge_at(&b, p3(-20.0, 0.0, 20.0)))
        .unwrap()
        .fins()
        .find(|f| f.face != m)
        .unwrap()
        .face;
    assert_eq!(
        trace(&b, [&[a, end], &[c], &[m]], &mut budget, &stop).unwrap_err(),
        Failure::Kink(end)
    );
    assert_eq!(
        trace(&b, [&[a], &[a], &[m]], &mut budget, &stop).unwrap_err(),
        Failure::Face(a)
    );
    stop.set();
    assert_eq!(
        trace(&b, groups, &mut budget, &stop).unwrap_err(),
        Failure::Stopped
    );
}

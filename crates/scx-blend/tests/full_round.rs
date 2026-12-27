// Written for solidcorex. Apache-2.0.
//! Row `BL23`: full rounds, where a round's rails meet another's (research 80 `BL23`).
//! Truth is closed form: the pin's wall with plates (#19502), a bar and a post whose rounds
//! consume a side face (each rounded corner section takes (1 - pi/4) r^2 per unit length).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use core::f64::consts::PI;
use scx_brep::op::PlainCx;

use scx_blend::{BlendAsk, Blended, Size, blend};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId, EdgeShape};
use scx_check::{Class, Contacts, Scope};
use scx_make::{Span, extrude};
use scx_mass::{RelAccuracy, area, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::Point3;
use scx_planar::{Region, Segment};
use scx_surface::blend::Section;

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

fn p2(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn extruded(segs: Vec<Segment>, frame: &Frame, z0: f64, z1: f64) -> Brep {
    let doc = Document::default();
    let region = Region::new(segs, vec![], doc.resolution()).unwrap();
    extrude(
        &region,
        frame,
        Span::new(mm(z0), mm(z1)),
        &mut PlainCx::new().cx(&doc),
    )
    .unwrap()
    .body
}

fn polygon(pts: &[[f64; 2]]) -> Vec<Segment> {
    (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            Segment::line(p2(a[0], a[1]), p2(b[0], b[1]))
        })
        .collect()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64) -> Brep {
    extruded(
        polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]]),
        &Frame::WORLD,
        z0,
        z1,
    )
}

fn combine(a: &Brep, b: &Brep, op: BooleanOp) -> Brep {
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    boolean(a, b, op, &mut cx).unwrap().body
}

/// The edges every point of which (ends and middle) `on` takes.
fn edges_where(body: &Brep, on: impl Fn(Point3) -> bool) -> Vec<EdgeId> {
    body.edges()
        .filter(|e| {
            let EdgeShape::Curve { curve, interval } = e.shape() else {
                return false;
            };
            [interval.min(), interval.mid(), interval.max()]
                .iter()
                .all(|t| on(curve.point(*t)))
        })
        .map(scx_brep::Edge::id)
        .collect()
}

fn ask(edges: Vec<EdgeId>, size: &Size, section: Section) -> BlendAsk {
    BlendAsk {
        edges,
        size: size.clone(),
        section,
    }
}

fn round(edges: Vec<EdgeId>, r: f64) -> BlendAsk {
    ask(edges, &Size::Radius(mm(r)), Section::Circle)
}

fn run(body: &Brep, asks: &[BlendAsk]) -> Blended {
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    blend(body, asks, &mut cx).unwrap()
}

fn rel() -> RelAccuracy {
    RelAccuracy::new(1e-12).unwrap()
}

fn vol(b: &Brep) -> f64 {
    volume(
        b,
        rel(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

fn surface_area(b: &Brep) -> f64 {
    area(
        b,
        rel(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

/// The body passes the check as a solid, and its contract.
fn sound(b: &Brep) {
    let d = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&d, &settings, &mut scratch, &stop, &NoTrace);
    let report = scx_check::check(b, &mut cx, Scope::Import).unwrap();
    assert_eq!(report.class, Class::Solid, "{report:?}");
    scx_check::contract(b, &mut cx, Contacts::Refused).unwrap();
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} != {b}");
}

/// Built, sound, of the volume and area given, with `faces` faces, and bit-equal on a
/// repeat.
fn check(body: &Brep, asks: &[BlendAsk], v: f64, a: f64, faces: usize) {
    let got = run(body, asks);
    let b = got.done.body;
    sound(&b);
    close(vol(&b), v);
    close(surface_area(&b), a);
    assert_eq!(b.faces().len(), faces);
    let again = run(body, asks);
    assert_eq!(
        scx_record::encode(&b).unwrap(),
        scx_record::encode(&again.done.body).unwrap()
    );
}

/// The pin's wall (#19502): a 50 x 20 x 1 wall on top of plates 1 thick and 10 tall at
/// `xs`, its front edges at z = 10 (across every plate) and z = 9 (the wall's own) rounded.
fn wall(xs: &[f64]) -> (Brep, Vec<EdgeId>) {
    let mut b = rect(0.0, 0.0, 50.0, 20.0, 9.0, 10.0);
    for &x in xs {
        b = combine(
            &b,
            &rect(x, 0.0, x + 1.0, 20.0, 0.0, 10.0),
            BooleanOp::Union,
        );
    }
    let mut e = edges_where(&b, |q| q.y.abs() < 1e-9 && (q.z - 10.0).abs() < 1e-9);
    e.extend(edges_where(&b, |q| {
        q.y.abs() < 1e-9 && (q.z - 9.0).abs() < 1e-9 && q.x > -1e-9 && q.x < 50.0 + 1e-9
    }));
    assert_eq!(e.len(), 2);
    (b, e)
}

/// The wall rounded at `r` (both edges, in either order): the top round's run `top` long, the
/// lower's 50, each corner section (1 - pi/4) r^2 off the volume. Each round turns a width
/// 2r of its faces into a quarter circle. A round ending on a free end face (both of the
/// top's, the lower's at a wall end) takes a corner section from it; the lower round ending
/// on a plate's side lays one bare there, so the plate's side gains it.
fn wall_case(xs: &[f64], r: f64, faces: usize) {
    let (body, edges) = wall(xs);
    let n = xs.len() as f64;
    let (v0, a0, top) = (1000.0 + 200.0 * n, 2140.0 + 420.0 * n, 50.0 + n);
    let v = v0 - (1.0 - PI / 4.0) * r * r * (top + 50.0);
    let a = a0 + (PI / 2.0 - 2.0) * r * (top + 50.0) + (2.0 * n - 4.0) * (1.0 - PI / 4.0) * r * r;
    for reversed in [false, true] {
        let mut e = edges.clone();
        if reversed {
            e.reverse();
        }
        check(&body, &[round(e, r)], v, a, faces);
    }
}

#[test]
fn a_wall_on_one_plate_rounded_apart_has_rails_on_its_front() {
    wall_case(&[-1.0], 0.25, 10);
}

#[test]
fn a_wall_on_one_plate_rounded_nearly_full_runs_out_on_the_plate() {
    wall_case(&[-1.0], 0.4999, 10);
}

#[test]
fn a_wall_on_one_plate_rounded_full_is_a_half_cylinder_whose_rails_meet() {
    wall_case(&[-1.0], 0.5, 10);
}

#[test]
fn a_wall_between_two_plates_rounded_full_is_a_half_cylinder() {
    wall_case(&[-1.0, 50.0], 0.25, 12);
    wall_case(&[-1.0, 50.0], 0.4999, 12);
    wall_case(&[-1.0, 50.0], 0.5, 12);
}

/// The vertical edges of `b` at x in `xs` (y = 0 or 6).
fn vertical(b: &Brep, xs: &[f64]) -> Vec<EdgeId> {
    edges_where(b, |q| {
        xs.iter().any(|x| (q.x - x).abs() < 1e-9) && (q.y.abs() < 1e-9 || (q.y - 6.0).abs() < 1e-9)
    })
    .into_iter()
    .filter(|&id| {
        let EdgeShape::Curve { curve, interval } = b.edge(id).unwrap().shape() else {
            return false;
        };
        (curve.point(interval.min()).z - curve.point(interval.max()).z).abs() > 1.0
    })
    .collect()
}

#[test]
fn a_bar_rounded_on_four_edges_to_half_its_width_has_half_cylinder_ends() {
    let bar = rect(14.0, 0.0, 28.0, 6.0, 0.0, 10.0);
    let e = vertical(&bar, &[14.0, 28.0]);
    assert_eq!(e.len(), 4);
    let a = 2.0 * (84.0 - 4.0 * (1.0 - PI / 4.0) * 9.0) + 10.0 * (2.0 * 8.0 + 6.0 * PI);
    check(&bar, &[round(e, 3.0)], 840.0 - (4.0 - PI) * 90.0, a, 8);
}

#[test]
fn a_bar_rounded_on_two_edges_to_half_its_width_has_one_half_cylinder_end() {
    let bar = rect(14.0, 0.0, 28.0, 6.0, 0.0, 10.0);
    let e = vertical(&bar, &[28.0]);
    assert_eq!(e.len(), 2);
    let a = 2.0 * (84.0 - 2.0 * (1.0 - PI / 4.0) * 9.0) + 10.0 * (6.0 + 2.0 * 11.0 + 3.0 * PI);
    check(&bar, &[round(e, 3.0)], 840.0 - (4.0 - PI) * 45.0, a, 7);
}

#[test]
fn a_square_post_rounded_on_all_four_edges_to_half_its_width_is_a_cylinder() {
    let post = rect(0.0, 0.0, 6.0, 6.0, 0.0, 10.0);
    let e = edges_where(&post, |q| {
        (q.x.abs() < 1e-9 || (q.x - 6.0).abs() < 1e-9)
            && (q.y.abs() < 1e-9 || (q.y - 6.0).abs() < 1e-9)
    });
    assert_eq!(e.len(), 4);
    check(
        &post,
        &[round(e, 3.0)],
        PI * 90.0,
        2.0 * 9.0 * PI + 60.0 * PI,
        6,
    );
}

/// Past half the bar's 6 mm width the two rounds on each end cross. The pin refuses them
/// (`TooLarge`, naming 3); rule B (row `PF3326`, the owner's ruling 12-14, re-truthed on
/// purpose, docs/12 `equal-crossing-rounds-built-a-and-b`) builds each end's `A ∩ B`, a pointed
/// arch with a crease along the end's middle: the bar less the union of the corner sections,
/// eight faces, Full-clean. At 3.001 it is within 0.06 mm³ of the full round.
#[test]
fn a_round_past_half_the_bar_s_width_builds_a_and_b() {
    let bar = rect(14.0, 0.0, 28.0, 6.0, 0.0, 10.0);
    for r in [3.001, 3.5] {
        let doc = Document::default();
        let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let b = blend(&bar, &[round(vertical(&bar, &[14.0, 28.0]), r)], &mut cx)
            .unwrap_or_else(|e| panic!("{r}: {e:?}"))
            .done
            .body;
        let found = scx_check::check(&b, &mut cx, Scope::Full).unwrap();
        assert!(found.list.is_empty(), "{r}: {:?}", found.list);
        assert_eq!(b.faces().len(), 8, "{r}");
        close(
            vol(&b),
            840.0 - 2.0 * 10.0 * crate::x::crossing_corners(r, 6.0),
        );
    }
}

mod tracing {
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
}

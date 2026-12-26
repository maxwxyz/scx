// Written for solidcorex. Apache-2.0.
//! A round keeps its own end when a face beside it moves (row `PF9454`).
//!
//! A block stands on a log cut flush with its end, and an upright edge of it is rounded. Behind
//! the wall the round ends on the log's tangent plane (`SurfaceExtension::Tangent`), a small flat
//! face of its own, or on the log carried on (`Follow`). The part is then edited beside the round,
//! and must be the one rounded after the same edit.
//!
//! **Truth.** The round of radius `r` takes, over each point `u` in from the wall, a strip
//! `r - sqrt(2 r u - u^2)` wide from the end's height `h(u)` up to the top `t`. Its area is
//! `(1 - pi/4) r^2` and its first moment `(5/6 - pi/4) r^3`. For the tangent plane from the foot
//! `(w, z)`, `z = sqrt(R^2 - w^2)`, `h = z + u w / z`: the round takes
//! `(1 - pi/4) r^2 (t - z) - (5/6 - pi/4) r^3 w / z`. On the log `h = sqrt(R^2 - (w - u)^2)`,
//! integrated by Simpson's rule in `a`, `u = r (1 - cos a)`. The sharp part's volume is closed.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods
)]

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

use scx_blend::{
    BlendAsk, BlendOptions, Size, SurfaceExtension, blend_with, delete_faces_past_later_round,
};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, NotHonoured, Scratch, Settings, Warning, WarningKind};
use scx_brep::{Brep, Document, EdgeId, EdgeShape, Entity, FaceId, Origin};
use scx_check::{Class, Scope};
use scx_local::Motion;
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_offset::{Join, direct, draft_faces, offset_faces};
use scx_surface::Plane;
use scx_surface::blend::Section;

use SurfaceExtension::{Follow, Tangent};

const LOG: f64 = 20.0;
const LONG: f64 = 100.0;
const HALF: f64 = 10.0;
const TOP: f64 = 40.0;

const EACH: [(Proofs, bool); 3] = [
    (Proofs::Prove, false),
    (Proofs::Sample, false),
    // geometry promotion off: a net stays the net it is
    (Proofs::Prove, true),
];

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

fn p(q: [f64; 3]) -> Point3 {
    Point3::new(q[0], q[1], q[2])
}

fn under<T>((proofs, bare): (Proofs, bool), f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let doc = Document::default();
    let settings = Settings::new()
        .with_proofs(proofs)
        .with_geometry_promotion_disabled(bare);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace))
}

fn with_cx<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    under(EACH[0], f)
}

fn mass(b: &Brep) -> f64 {
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let accuracy = RelAccuracy::new(1e-12).unwrap();
    volume(b, accuracy, &mut scratch, &mut Budget::unlimited(), &stop)
        .unwrap()
        .value
}

/// A box from `at` of `size`.
fn block(at: [f64; 3], size: [f64; 3]) -> Brep {
    with_cx(|cx| {
        let (z, x) = (Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0));
        let f = Frame::new(p(at), z, x).unwrap();
        scx_make::block(&f, size.map(mm), cx).unwrap().body
    })
}

fn log(long: f64) -> Brep {
    with_cx(|cx| {
        let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        let f = Frame::new(p([0.0; 3]), x, y).unwrap();
        scx_make::cylinder(&f, mm(LOG), mm(long), cx).unwrap().body
    })
}

fn join(a: &Brep, b: &Brep, how: BooleanOp) -> Brep {
    with_cx(|cx| boolean(a, b, how, cx).unwrap().body)
}

/// The block `long` along the log, from `y = -HALF` to `y = wall`, its top at `top`, on a log as long.
fn on_log(long: f64, wall: f64, top: f64) -> Brep {
    let b = block([0.0, -HALF, 0.0], [long, wall + HALF, top]);
    join(&log(long), &b, BooleanOp::Union)
}

/// What a round of `r` takes off the edge over a wall at `w` under a top at `t` (module docs).
fn taken(r: f64, w: f64, t: f64, law: SurfaceExtension) -> f64 {
    let z = (LOG * LOG - w * w).sqrt();
    if law == Tangent {
        return (1.0 - PI / 4.0) * r * r * (t - z) - (5.0 / 6.0 - PI / 4.0) * r.powi(3) * w / z;
    }
    let n = 2000_u32;
    let f = |a: f64| {
        let u = r * (1.0 - a.cos());
        r * (1.0 - a.sin()) * (t - (LOG * LOG - (w - u).powi(2)).sqrt()) * r * a.sin()
    };
    let step = FRAC_PI_2 / f64::from(n);
    let sum: f64 = (0..=n)
        .map(|i| {
            let k = match i {
                0 => 1.0,
                _ if i == n => 1.0,
                _ if i % 2 == 1 => 4.0,
                _ => 2.0,
            };
            k * f(f64::from(i) * step)
        })
        .sum();
    sum * step / 3.0
}

fn distance(b: &Brep, e: EdgeId, q: [f64; 3]) -> f64 {
    let Some(EdgeShape::Curve { curve, interval }) = b.edge(e).map(|e| e.shape().clone()) else {
        return f64::MAX;
    };
    (0..=64)
        .map(|i| interval.min() + interval.length() * f64::from(i) / 64.0)
        .map(|t| (curve.point(t) - p(q)).length())
        .fold(f64::MAX, f64::min)
}

fn edge_at(b: &Brep, q: [f64; 3]) -> EdgeId {
    let near = |e: &EdgeId| distance(b, *e, q);
    b.edges()
        .map(scx_brep::Edge::id)
        .min_by(|x, y| near(x).total_cmp(&near(y)))
        .unwrap()
}

fn face_at(b: &Brep, q: [f64; 3]) -> FaceId {
    let on = |f: &FaceId| {
        with_cx(|cx| {
            scx_bodyq::closest_to_point(b, &[*f], &[], p(q), &mut cx.budget(), cx.stop)
                .unwrap()
                .is_some_and(|n| n.distance.mm() < 1e-6)
        })
    };
    b.faces().map(scx_brep::Face::id).find(on).unwrap()
}

/// A point of the round of `r` on the edge at `x`, `w` and height `z`.
fn on_round(r: f64, x: f64, w: f64, z: f64) -> [f64; 3] {
    let q = r * (1.0 - FRAC_1_SQRT_2);
    [x - q, w - q, z]
}

fn rounded(b: &Brep, at: &[[f64; 3]], r: f64, law: SurfaceExtension) -> Brep {
    let opts = BlendOptions {
        surface_extension: law,
        ..BlendOptions::default()
    };
    let ask = BlendAsk {
        edges: at.iter().map(|&q| edge_at(b, q)).collect(),
        size: Size::Radius(mm(r)),
        section: Section::Circle,
    };
    with_cx(|cx| blend_with(b, &[ask], &opts, cx).unwrap().done.body)
}

fn twin(b: &Brep) -> Brep {
    scx_bodyq::nurbs_twin(b, &[]).unwrap().body
}

/// How `b` misses a clean solid of volume `want`.
fn off(b: &Brep, want: f64) -> Option<String> {
    let report = with_cx(|cx| scx_check::check(b, cx, Scope::Full).unwrap());
    if !(report.is_clean() && report.class == Class::Solid) {
        return Some(format!("{report:?}").chars().take(300).collect());
    }
    let v = mass(b);
    ((v - want).abs() > 1e-7 * want).then(|| format!("{v:.7}, not {want:.7}"))
}

fn end_warnings(all: &[Warning]) -> Vec<Entity> {
    all.iter()
        .filter(|w| {
            matches!(
                w.kind,
                WarningKind::PickNotHonoured {
                    why: NotHonoured::EndFollowsFace { .. } | NotHonoured::EndNotVerified { .. }
                }
            )
        })
        .map(|w| w.entity)
        .collect()
}

/// Every plain move of a face beside the round, offset and direct, in and out, small and wide.
#[test]
fn a_round_keeps_its_end_when_a_face_beside_it_moves() {
    let mut missed = Vec::new();
    let sharp = on_log(LONG, HALF, TOP);
    for r in [3.0, 9.0] {
        for law in [Tangent, Follow] {
            let b = rounded(&sharp, &[[LONG, HALF, 30.0]], r, law);
            for d in [2.0, -2.0] {
                let moves = [
                    ([50.0, HALF, 30.0], [0.0, d, 0.0], (LONG, HALF + d, TOP)),
                    ([LONG, 0.0, 30.0], [d, 0.0, 0.0], (LONG + d, HALF, TOP)),
                    ([50.0, 0.0, TOP], [0.0, 0.0, d], (LONG, HALF, TOP + d)),
                ];
                for (q, by, (long, w, t)) in moves {
                    let want = mass(&on_log(long, w, t)) - taken(r, w, t, law);
                    let f = face_at(&b, q);
                    for mode in [EACH[0], EACH[1]] {
                        let what = format!("r {r} {law:?} by {by:?} {mode:?}");
                        let done = under(mode, |cx| {
                            offset_faces(&b, &[(f, mm(d))], Join::Extend, cx)
                                .map(|x| (x.body, x.report.warnings))
                        });
                        match done {
                            Ok((out, said)) => {
                                missed.extend(off(&out, want).map(|m| format!("{what}: {m}")));
                                if !end_warnings(&said).is_empty() {
                                    missed.push(format!("{what}: {said:?}"));
                                }
                            }
                            Err(e) => missed.push(format!("{what}: {e:?}")),
                        }
                        let by = Motion::Translate(Vec3::new(by[0], by[1], by[2]));
                        match under(mode, |cx| direct::move_faces(&b, &[f], by, cx)) {
                            Ok(x) => missed
                                .extend(off(&x.body, want).map(|m| format!("{what} direct: {m}"))),
                            Err(e) => missed.push(format!("{what} direct: {e:?}")),
                        }
                    }
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

/// The log under the wall moved itself: the round and its flat go with it.
#[test]
fn a_flat_end_goes_with_the_log_it_goes_on_from() {
    let b = rounded(
        &on_log(LONG, HALF, TOP),
        &[[LONG, HALF, 30.0]],
        9.0,
        Tangent,
    );
    let f = face_at(&b, [50.0, 0.0, -LOG]);
    let done = with_cx(|cx| offset_faces(&b, &[(f, mm(1.0))], Join::Extend, cx));
    let big: f64 = LOG + 1.0;
    let z = (big * big - HALF * HALF).sqrt();
    let took = (1.0 - PI / 4.0) * 81.0 * (TOP - z) - (5.0 / 6.0 - PI / 4.0) * 729.0 * HALF / z;
    // the log of 21 and the block over it: the disc and what of the block lies outside it
    let over = 2.0 * HALF * TOP - (HALF * z + big * big * (HALF / big).asin());
    let want = LONG * (PI * big * big + over) - took;
    assert_eq!(off(&done.unwrap().body, want), None);
}

/// The flat is made again under its own name, and is no other face's.
#[test]
fn a_flat_end_keeps_its_name() {
    let b = rounded(
        &on_log(LONG, HALF, TOP),
        &[[LONG, HALF, 30.0]],
        9.0,
        Tangent,
    );
    let flat = |b: &Brep, w: f64| {
        let z = (LOG * LOG - w * w).sqrt();
        face_at(b, [LONG - 1.0, w - 1.0, z + w / z])
    };
    let (old, side) = (flat(&b, HALF), face_at(&b, [50.0, HALF, 30.0]));
    let round = face_at(&b, on_round(9.0, LONG, HALF, 30.0));
    let done = with_cx(|cx| offset_faces(&b, &[(side, mm(2.0))], Join::Extend, cx).unwrap());
    let now = flat(&done.body, HALF + 2.0);
    let names = |f| {
        let o = done.changes.faces.origins(f);
        o.map_or_else(|| vec![Origin::Face(f)], |o| o.iter().copied().collect())
    };
    assert_eq!(names(now), [Origin::Face(old)]);
    let again = face_at(&done.body, on_round(9.0, LONG, HALF + 2.0, 30.0));
    assert_eq!(names(again), [Origin::Face(round)]);
}

/// The round deleted, alone picked: its flat goes with it and the part is sharp again.
#[test]
fn a_deleted_round_takes_its_flat_end_with_it() {
    let sharp = on_log(LONG, HALF, TOP);
    let want = mass(&sharp);
    for r in [3.0, 9.0] {
        let b = rounded(&sharp, &[[LONG, HALF, 30.0]], r, Tangent);
        let f = face_at(&b, on_round(r, LONG, HALF, 30.0));
        let a = with_cx(|cx| direct::delete_faces(&b, &[f], cx).unwrap().body);
        assert_eq!(off(&a, want), None);
        let a = with_cx(|cx| delete_faces_past_later_round(&b, &[f], cx).unwrap().body);
        assert_eq!(off(&a, want), None);
        assert_eq!(a.faces().count(), sharp.faces().count());
    }
}

/// A wall drafted, the round on it made again on its tangent plane.
#[test]
fn a_flat_end_follows_a_draft() {
    let sharp = on_log(LONG, HALF, TOP);
    let b = rounded(&sharp, &[[LONG, HALF, 30.0]], 3.0, Tangent);
    let turned = |b: &Brep| {
        let end = face_at(b, [LONG, 0.0, 30.0]);
        let up = Vec3::new(0.0, 0.0, 1.0);
        let f = Frame::new(p([LONG, 0.0, 30.0]), up, Vec3::new(1.0, 0.0, 0.0)).unwrap();
        with_cx(|cx| {
            draft_faces(b, &[end], &Plane::new(f), f.z(), 0.05, cx)
                .unwrap()
                .body
        })
    };
    let want = mass(&rounded(
        &turned(&sharp),
        &[[LONG, HALF, 30.0]],
        3.0,
        Tangent,
    ));
    assert_eq!(off(&turned(&b), want), None);
}

/// The round on every face a net, geometry promotion on and off: as on the solids, or refused.
/// Never the other end.
#[test]
fn a_flat_end_on_nets_is_kept_or_refused() {
    let sharp = twin(&on_log(LONG, HALF, TOP));
    let b = rounded(&sharp, &[[LONG, HALF, 30.0]], 3.0, Tangent);
    let mut missed = Vec::new();
    for mode in EACH {
        for (q, d, (long, w)) in [
            ([50.0, HALF, 30.0], 2.0, (LONG, HALF + 2.0)),
            ([LONG, 0.0, 30.0], -2.0, (LONG - 2.0, HALF)),
        ] {
            let want = mass(&on_log(long, w, TOP)) - taken(3.0, w, TOP, Tangent);
            let f = face_at(&b, q);
            if let Ok(x) = under(mode, |cx| offset_faces(&b, &[(f, mm(d))], Join::Extend, cx)) {
                missed.extend(off(&x.body, want).map(|m| format!("{q:?} {mode:?}: {m}")));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

/// The two rounds of a short block over the same foot, each with its own flat on one plane.
#[test]
fn two_rounds_on_one_foot_each_keep_a_flat() {
    let sharp = on_log(12.0, HALF, TOP);
    let ends = [[0.0, HALF, 30.0], [12.0, HALF, 30.0]];
    let b = rounded(&sharp, &ends, 4.0, Tangent);
    for (q, d, (long, w)) in [
        ([6.0, HALF, 30.0], 1.0, (12.0, HALF + 1.0)),
        ([12.0, 0.0, 30.0], 1.0, (13.0, HALF)),
    ] {
        let want = mass(&on_log(long, w, TOP)) - 2.0 * taken(4.0, w, TOP, Tangent);
        let f = face_at(&b, q);
        let out = with_cx(|cx| offset_faces(&b, &[(f, mm(d))], Join::Extend, cx).unwrap());
        assert_eq!(off(&out.body, want), None, "{q:?}");
    }
}

/// Nothing on the part told how the round ends: the log stood out past the block, and is cut
/// back flush with it. The round follows it, as before, and the result says so on the round.
#[test]
fn an_end_nobody_chose_is_said() {
    let b = block([0.0, -HALF, 0.0], [LONG, 2.0 * HALF, TOP]);
    let b = join(&log(LONG + 5.0), &b, BooleanOp::Union);
    let b = rounded(&b, &[[LONG, HALF, 30.0]], 9.0, Tangent);
    let round = face_at(&b, on_round(9.0, LONG, HALF, 30.0));
    let end = face_at(&b, [LONG, 0.0, 30.0]);
    let done = with_cx(|cx| offset_faces(&b, &[(end, mm(5.0))], Join::Extend, cx).unwrap());
    let want = mass(&on_log(LONG + 5.0, HALF, TOP)) - taken(9.0, HALF, TOP, Follow);
    assert_eq!(off(&done.body, want), None);
    assert_eq!(end_warnings(&done.report.warnings), [Entity::Face(round)]);
}

/// A flat the user milled on the log at the wall's foot, tangent to it and running on past the
/// block's end: the round ends on it, and it is not read as the round's own.
#[test]
fn a_flat_of_the_part_is_no_end_of_the_round() {
    let z = (LOG * LOG - HALF * HALF).sqrt();
    // all above the tangent plane inside the wall, over x from LONG to LONG + 5, is left; the log
    // is filled up to that plane there
    let slope = HALF / z;
    let made = |long: f64| {
        let fill = with_cx(|cx| {
            use scx_num::vector2d::Point2;
            use scx_planar::{Region, Segment};
            let q = |y: f64| Point2::new(y, z + (HALF - y) * slope);
            let low = Point2::new(0.0, 0.0);
            let outline = vec![
                Segment::line(low, q(HALF)),
                Segment::line(q(HALF), q(0.0)),
                Segment::line(q(0.0), low),
            ];
            let region = Region::new(outline, vec![], cx.doc.resolution()).unwrap();
            let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
            let f = Frame::new(p([0.0; 3]), x, y).unwrap();
            let span = scx_make::Span::new(mm(0.0), mm(LONG + 5.0));
            scx_make::extrude(&region, &f, span, cx).unwrap().body
        });
        let b = block([0.0, -HALF, 0.0], [long, 2.0 * HALF, TOP]);
        let b = join(&log(LONG + 5.0), &b, BooleanOp::Union);
        join(&b, &fill, BooleanOp::Union)
    };
    let sharp = made(LONG);
    let b = rounded(&sharp, &[[LONG, HALF, 30.0]], 5.0, Tangent);
    let round = face_at(&b, on_round(5.0, LONG, HALF, 30.0));
    assert_eq!(b.faces().count(), sharp.faces().count() + 1);
    let sides = [[50.0, HALF, 30.0], [LONG, 0.0, 30.0]].map(|q| face_at(&b, q));
    let ends = |b: &Brep, round, sides| {
        with_cx(|cx| scx_blend::flat_ends(b, round, sides, &mut cx.budget(), cx.stop).unwrap())
    };
    assert_eq!(ends(&b, round, sides), []);
    // the same reading finds the flat a round made itself
    let b = rounded(
        &on_log(LONG, HALF, TOP),
        &[[LONG, HALF, 30.0]],
        5.0,
        Tangent,
    );
    let round = face_at(&b, on_round(5.0, LONG, HALF, 30.0));
    let sides = [[50.0, HALF, 30.0], [LONG, 0.0, 30.0]].map(|q| face_at(&b, q));
    assert_eq!(ends(&b, round, sides).len(), 1);
}

/// A block with its wall where a log runs on into a flat top: the round's flat lies on the plane of
/// that top, and the top itself, past the block's other wall, stays as it is.
#[test]
fn a_flat_top_beside_the_log_stays() {
    use scx_num::frame::Sense;
    use scx_num::vector2d::Point2;
    use scx_planar::{Region, Segment};
    let made = |long: f64| {
        let q = Point2::new;
        let outline = vec![
            Segment::line(q(-30.0, 0.0), q(LOG, 0.0)),
            Segment::arc(q(0.0, 0.0), q(LOG, 0.0), q(0.0, LOG), Sense::Forward),
            Segment::line(q(0.0, LOG), q(0.0, TOP)),
            Segment::line(q(0.0, TOP), q(-20.0, TOP)),
            Segment::line(q(-20.0, TOP), q(-20.0, LOG)),
            Segment::line(q(-20.0, LOG), q(-30.0, LOG)),
            Segment::line(q(-30.0, LOG), q(-30.0, 0.0)),
        ];
        with_cx(|cx| {
            let region = Region::new(outline, vec![], cx.doc.resolution()).unwrap();
            let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
            let f = Frame::new(p([0.0; 3]), x, y).unwrap();
            let span = scx_make::Span::new(mm(0.0), mm(long));
            scx_make::extrude(&region, &f, span, cx).unwrap().body
        })
    };
    let b = rounded(&made(LONG), &[[LONG, 0.0, 30.0]], 12.0, Tangent);
    let end = face_at(&b, [LONG, -15.0, 30.0]);
    for d in [2.0, -2.0] {
        let done = with_cx(|cx| offset_faces(&b, &[(end, mm(d))], Join::Extend, cx).unwrap());
        let took = (1.0 - PI / 4.0) * 144.0 * (TOP - LOG);
        let want = (LONG + d) * (PI * 100.0 + 30.0 * LOG + 20.0 * 20.0) - took;
        assert_eq!(off(&done.body, want), None, "{d}");
    }
}

/// A flat end drilled since: it is not the round's alone, so the part is right or refused.
#[test]
fn a_flat_end_in_use_is_not_taken_off() {
    let hole = |b: &Brep| {
        with_cx(|cx| {
            let f = Frame::new(
                p([LONG - 1.6, HALF - 1.6, 0.0]),
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, 0.0),
            );
            let drill = scx_make::cylinder(&f.unwrap(), mm(0.5), mm(30.0), cx).unwrap();
            boolean(b, &drill.body, BooleanOp::Subtract, cx)
                .unwrap()
                .body
        })
    };
    let b = hole(&rounded(
        &on_log(LONG, HALF, TOP),
        &[[LONG, HALF, 30.0]],
        9.0,
        Tangent,
    ));
    let end = face_at(&b, [LONG, 0.0, 30.0]);
    if let Ok(x) = with_cx(|cx| offset_faces(&b, &[(end, mm(2.0))], Join::Extend, cx)) {
        let at = [[LONG + 2.0, HALF, 30.0]];
        let want = mass(&hole(&rounded(
            &on_log(LONG + 2.0, HALF, TOP),
            &at,
            9.0,
            Tangent,
        )));
        assert_eq!(off(&x.body, want), None);
    }
}

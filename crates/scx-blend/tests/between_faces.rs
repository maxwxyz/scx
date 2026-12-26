// Written for solidcorex. Apache-2.0.
//! The round between two faces that share no edge (issue 610): straight boss walls with
//! parallel axes on a plate.
//!
//! What to expect is closed form. Square to the axes the filling is the quadrilateral (or two
//! triangles) between the walls' centres and the balls' centres, less a sector of each circle:
//! [`section_area`]. The issue's three volumes at height 30 are [`KNOWN`]; they were worked out
//! apart from this code, by the same closed form and by adding up columns.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use core::f64::consts::PI;

use scx_blend::{
    BetweenAsk, BetweenError, BlendedBetween, Chamfer, MadeBetween, MadeBlend, Size, blend_between,
};
use scx_bodyq::{Tangency, tangent_all_along};
use scx_brep::op::{Cx, NoTrace, Outcome, Scratch, Settings};
use scx_brep::{Brep, Document, FaceId, Located};
use scx_num::budget::{Budget, Stop};
use scx_num::error::ErrorKind;
use scx_num::fmath;
use scx_num::frame::Sense;
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::Segment;
use scx_surface::Surface;
use scx_surface::blend::Section;

use crate::sc::b3::{
    blend, block, chain, chamfer, close, cut, cylinder, extrude_on, faces, fillet, full_clean, mm,
    p2, p3, plane_xy, round_ask, shells, union, vol, with_cx,
};

/// Radii of the walls, distance of their axes, ball in front and behind, and the volume the
/// rounds add at height 30 mm.
const KNOWN: [([f64; 2], f64, [f64; 2], f64); 3] = [
    ([15.0, 15.0], 40.0, [10.0, 10.0], 3_748.963_723),
    ([15.0, 15.0], 40.0, [10.0, 8.0], 3_178.667_999),
    ([15.0, 10.0], 35.0, [10.0, 10.0], 3_043.741_623),
];

const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The centre of the ball of radius `r` in front, the first wall's axis at the origin and the
/// second's at `(d, 0)`.
fn centre([a, b]: [f64; 2], d: f64, r: f64) -> [f64; 2] {
    let x = ((a + r) * (a + r) - (b + r) * (b + r) + d * d) / (2.0 * d);
    [x, ((a + r) * (a + r) - x * x).sqrt()]
}

/// The area of the filling square to the axes: on each side the triangle of the three centres
/// less the sectors of both walls and of the ball, whose angles are the triangle's.
fn section_area([a, b]: [f64; 2], d: f64, balls: [f64; 2]) -> f64 {
    balls
        .iter()
        .map(|&r| {
            let [x, y] = centre([a, b], d, r);
            let (at_a, at_b) = (fmath::atan2(y, x), fmath::atan2(y, d - x));
            let at_ball = PI - at_a - at_b;
            d * y / 2.0 - (a * a * at_a + b * b * at_b + r * r * at_ball) / 2.0
        })
        .sum()
}

/// A plate with its top at z = 0.
fn plate() -> Brep {
    block([-60.0, -60.0, -10.0], [100.0, 60.0, 0.0])
}

/// The plate and two bosses on it, the first at the origin, the second at `(d, 0)`.
fn bosses(r: [f64; 2], d: f64, h: [f64; 2]) -> Brep {
    let one = union(&plate(), &cylinder([0.0; 3], UP, r[0], h[0]));
    union(&one, &cylinder([d, 0.0, 0.0], UP, r[1], h[1]))
}

/// The cylinder faces of radius `r` about the vertical line through `(x, y)`.
fn walls(b: &Brep, [x, y]: [f64; 2], r: f64) -> Vec<FaceId> {
    b.faces()
        .filter(|f| {
            let Surface::Cylinder(c) = f.surface() else {
                return false;
            };
            let off = c.frame().origin() - p3(x, y, 0.0);
            fmath::hypot(off.x, off.y) < 1e-9 && (c.radius().mm() - r).abs() < 1e-9
        })
        .map(scx_brep::Face::id)
        .collect()
}

fn ask(sides: [Vec<FaceId>; 2], r: f64) -> BetweenAsk {
    BetweenAsk {
        sides,
        size: Size::Radius(mm(r)),
        section: Section::Circle,
        near: None,
    }
}

fn ask_near(sides: [Vec<FaceId>; 2], r: f64, near: Point3) -> BetweenAsk {
    BetweenAsk {
        near: Some(near),
        ..ask(sides, r)
    }
}

/// The asks for a round of `front` in front of the plane y = 0 and one of `back` behind it.
fn both(sides: &[Vec<FaceId>; 2], front: f64, back: f64) -> Vec<BetweenAsk> {
    vec![
        ask_near(sides.clone(), front, p3(20.0, 5.0, 3.0)),
        ask_near(sides.clone(), back, p3(20.0, -5.0, 3.0)),
    ]
}

fn run(b: &Brep, asks: &[BetweenAsk]) -> Result<BlendedBetween, BetweenError> {
    with_cx(|cx| blend_between(b, asks, cx))
}

/// The refusal of `asks` on `b`, which is left as it was.
fn refused(b: &Brep, asks: &[BetweenAsk]) -> BetweenError {
    let before = scx_record::write_text(b).unwrap();
    let e = run(b, asks).unwrap_err();
    assert_eq!(before, scx_record::write_text(b).unwrap());
    assert!(!e.to_string().is_empty());
    e
}

/// The round `m` is one face, a cylinder of radius `r`, tangent to a wall of each side along
/// a whole edge.
fn tangent_to_both(b: &Brep, m: &MadeBetween, r: f64, what: &str) {
    let face = b.face(m.face()).unwrap();
    let Surface::Cylinder(c) = face.surface() else {
        panic!("{what}: {:?}", face.surface());
    };
    assert_eq!(c.radius(), mm(r), "{what}: the ball's radius, exactly");
    let MadeBlend::Rolled(rolled) = m.blend() else {
        panic!("{what}: {:?}", m.blend());
    };
    assert_eq!(rolled.section(), Section::Circle, "{what}");
    let mut smooth = 0;
    for e in face.uses().map(scx_brep::Use::edge) {
        let over = e.fins().map(|f| f.face).find(|f| *f != m.face()).unwrap();
        if !matches!(b.face(over).unwrap().surface(), Surface::Cylinder(_)) {
            continue;
        }
        let t = tangent_all_along(b, e.id(), 1e-7, &mut Budget::unlimited(), &Stop::new()).unwrap();
        assert!(matches!(t, Tangency::Tangent { .. }), "{what}: {t:?}");
        smooth += 1;
    }
    assert_eq!(smooth, 2, "{what}: one edge on each wall");
}

/// `b` moved by `map`, its entities under their names.
fn moved(b: &Brep, map: &Affine) -> Brep {
    let (doc, mut draft) = (Document::default(), b.clone().into_draft());
    draft.transform(map, &doc).unwrap();
    draft.finish(&doc).map_err(|u| u.cause).unwrap().0
}

/// The issue's three volumes: the body checks clean, the two walls' tops become one face with
/// the filling's, each round is one exact cylinder tangent to both walls, and the record names
/// it.
#[test]
fn the_known_volumes_are_built() {
    for (r, d, [front, back], added) in KNOWN {
        let what = format!("{r:?} {d} {front} {back}");
        let b = bosses(r, d, [30.0, 30.0]);
        let sides = [walls(&b, [0.0, 0.0], r[0]), walls(&b, [d, 0.0], r[1])];
        let out = run(&b, &both(&sides, front, back)).unwrap();
        full_clean(out.body(), &what);
        let got = vol(out.body()) - vol(&b);
        assert!((got - added).abs() < 1e-6, "{what}: {got}");
        close(got, 30.0 * section_area(r, d, [front, back]), 1e-10, &what);
        assert_eq!(faces(out.body()), faces(&b) + 2 - 1, "{what}");
        assert_eq!(out.made.len(), 2, "{what}");
        for (i, (m, size)) in out.made.iter().zip([front, back]).enumerate() {
            tangent_to_both(out.body(), m, size, &what);
            assert_eq!(m.ask(), i, "{what}");
            let [a, c] = m.between();
            assert!(sides[0].contains(&a) && sides[1].contains(&c), "{what}");
        }
        // the same asked once, where the sizes agree
        if front == back {
            let once = run(&b, &[ask(sides, front)]).unwrap();
            assert_eq!(
                scx_record::write_text(once.body()).unwrap(),
                scx_record::write_text(out.body()).unwrap(),
                "{what}"
            );
            assert!(once.made.iter().all(|m| m.ask() == 0), "{what}");
        }
    }
}

/// A point overrides the ask that names no point, for its own round only.
#[test]
fn a_point_sets_one_round_and_the_rest_keeps_the_other_size() {
    let ([r, d], [front, back]) = ([[15.0, 15.0], [40.0, 0.0]], [10.0, 8.0]);
    let b = bosses(r, d[0], [30.0, 30.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
    let asks = [
        ask(sides.clone(), front),
        ask_near(sides, back, p3(20.0, -3.0, 50.0)),
    ];
    let out = run(&b, &asks).unwrap();
    assert!((vol(out.body()) - vol(&b) - 3_178.667_999).abs() < 1e-6);
    assert_eq!(
        out.made.iter().map(MadeBetween::ask).collect::<Vec<_>>(),
        [0, 1]
    );
}

/// Bosses of two heights: the filling ends at the lower one's top, which it carries on, and
/// meets the taller wall there along an edge.
#[test]
fn unequal_heights_end_at_the_lower_top() {
    for h in [[30.0, 20.0], [20.0, 30.0]] {
        let (r, d, balls) = ([15.0, 10.0], 35.0, [10.0, 10.0]);
        let what = format!("{h:?}");
        let b = bosses(r, d, h);
        let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [d, 0.0], 10.0)];
        let out = run(&b, &[ask(sides, 10.0)]).unwrap();
        full_clean(out.body(), &what);
        close(
            vol(out.body()) - vol(&b),
            20.0 * section_area(r, d, balls),
            1e-10,
            &what,
        );
        assert_eq!(faces(out.body()), faces(&b) + 2, "{what}");
        for m in &out.made {
            tangent_to_both(out.body(), m, 10.0, &what);
        }
        // the waist's middle, just below and just above the lower top
        let top = out
            .body()
            .faces()
            .filter(|f| matches!(f.surface(), Surface::Plane(p) if (p.frame().origin().z - 20.0).abs() < 1e-9))
            .count();
        assert_eq!(top, 1, "{what}: one top at the lower height");
    }
}

/// The sides named the other way round give the same rounds; in front and behind change
/// places in the order they are named.
#[test]
fn swapped_sides_give_the_same_body() {
    for (r, d, [front, back], added) in KNOWN {
        let what = format!("{r:?} {front} {back}");
        let b = bosses(r, d, [30.0, 24.0]);
        let sides = [walls(&b, [0.0, 0.0], r[0]), walls(&b, [d, 0.0], r[1])];
        let [one, two] = sides.clone();
        let there = run(&b, &both(&sides, front, back)).unwrap();
        let back_again = run(&b, &both(&[two, one], front, back)).unwrap();
        full_clean(back_again.body(), &what);
        for out in [&there, &back_again] {
            close(vol(out.body()) - vol(&b), added * 0.8, 1e-9, &what);
        }
        assert_eq!(faces(there.body()), faces(back_again.body()), "{what}");
        let radius = |out: &BlendedBetween, ask: usize| {
            let m = out.made.iter().find(|m| m.ask() == ask).unwrap();
            match out.body().face(m.face()).unwrap().surface() {
                Surface::Cylinder(c) => (c.radius(), c.frame().origin().y > 0.0),
                other => panic!("{other:?}"),
            }
        };
        for i in 0..2 {
            assert_eq!(radius(&there, i), radius(&back_again, i), "{what}");
        }
    }
}

/// Turned to a skew position and moved far off, the same rounds are built.
#[test]
fn a_turned_and_far_moved_body_rounds_the_same() {
    let turn = Affine::rotation(p3(3.0, -2.0, 7.0), Vec3::new(1.0, 2.0, 3.0), 0.7).unwrap();
    for far in [0.0, 1e3, 2e4] {
        let shift = Affine::translation(Vec3::new(far, -2.0 * far, 1.5 * far));
        for (r, d, [front, back], added) in KNOWN {
            let what = format!("{r:?} {front} {back}, {far} off");
            let b = bosses(r, d, [30.0, 30.0]);
            let sides = [walls(&b, [0.0, 0.0], r[0]), walls(&b, [d, 0.0], r[1])];
            let place = |p: Point3| shift.apply(turn.apply(p));
            let asks: Vec<BetweenAsk> = both(&sides, front, back)
                .into_iter()
                .map(|a| BetweenAsk {
                    near: a.near.map(place),
                    ..a
                })
                .collect();
            let b = moved(&moved(&b, &turn), &shift);
            let out = run(&b, &asks).unwrap();
            full_clean(out.body(), &what);
            let got = vol(out.body()) - vol(&b);
            assert!((got - added).abs() < 1e-4, "{what}: {got}");
            assert_eq!(faces(out.body()), faces(&b) + 1, "{what}");
            for (m, size) in out.made.iter().zip([front, back]) {
                tangent_to_both(out.body(), m, size, &what);
            }
        }
    }
}

/// What a round of radius `rho` along a whole rim takes off outside, or fills in at a foot:
/// the corner's area `(1 - pi/4) rho^2` along the rim, its centroid `(10 - 3 pi) / (12 - 3 pi)
/// rho` in from it, or out.
fn rim_round(length: f64, rho: f64, foot: bool) -> f64 {
    let off = rho * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let turn = if foot { 2.0 * PI } else { -2.0 * PI };
    (1.0 - PI / 4.0) * rho * rho * (length + turn * off)
}

/// An ordinary round goes on from a new edge: along the rim of the joined top, and along the
/// foot on the plate, through both walls and both new rounds.
#[test]
fn a_later_round_runs_along_the_new_edges() {
    let (r, d) = ([15.0, 15.0], 40.0);
    let b = bosses(r, d, [30.0, 30.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [d, 0.0], 15.0)];
    let out = run(&b, &[ask(sides, 10.0)]).unwrap();
    let [x, y] = centre(r, d, 10.0);
    // each wall turns 2 (pi - alpha), each round pi - 2 alpha
    let alpha = fmath::atan2(y, x);
    let rim = 4.0 * 15.0 * (PI - alpha) + 2.0 * 10.0 * (PI - 2.0 * alpha);
    for (z, foot) in [(30.0, false), (0.0, true)] {
        let edges = chain(out.body(), &[p3(x, y - 10.0, z)]);
        let later = blend(out.body(), &[round_ask(edges, 2.0)]).unwrap();
        full_clean(&later, &format!("the round at {z}"));
        let change = vol(&later) - vol(out.body());
        let want = rim_round(rim, 2.0, foot);
        close(change.abs(), want, 1e-9, &format!("the round at {z}"));
        assert_eq!(change > 0.0, foot, "at {z}");
    }
}

/// The least radius: `((D/2)^2 - R^2) / (2 R)` for equal walls. Below half the gap the ball
/// does not reach, up to that radius it rolls through, just past it a thin web is left.
#[test]
fn the_ball_must_leave_material_between_the_rounds() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
    let least = 175.0 / 30.0;
    let named = |above: Length| {
        assert!((above.mm() - least).abs() < 1e-12, "{above:?}");
        above.mm()
    };
    for r in [0.1, 3.0, 5.0] {
        let e = refused(&b, &[ask(sides.clone(), r)]);
        let BetweenError::TooSmall { ask: 0, gap, above } = e else {
            panic!("{r}: {e:?}");
        };
        assert!((gap.mm() - 10.0).abs() < 1e-12);
        named(above);
        assert_eq!(e.kind(), ErrorKind::Refused);
    }
    for r in [5.0 + 1e-6, 5.5, 5.8, least] {
        let e = refused(&b, &[ask(sides.clone(), r)]);
        let BetweenError::RollsThrough {
            asks: [0, 0],
            above,
        } = e
        else {
            panic!("{r}: {e:?}");
        };
        named(above);
        assert_eq!(e.kind(), ErrorKind::Refused);
        assert!(e.to_string().contains("5.83333"), "{e}");
    }
    for r in [least + 1e-3, 5.9, 6.0, 25.0, 300.0] {
        let out = run(&b, &[ask(sides.clone(), r)]).unwrap();
        full_clean(out.body(), &format!("ball {r}"));
        close(
            vol(out.body()) - vol(&b),
            30.0 * section_area([15.0, 15.0], 40.0, [r, r]),
            1e-8,
            &format!("ball {r}"),
        );
    }
    // a front ball that would roll through against its like is held off by a larger one behind
    let out = run(&b, &both(&sides, 5.5, 10.0)).unwrap();
    full_clean(out.body(), "5.5 and 10");
    close(
        vol(out.body()) - vol(&b),
        30.0 * section_area([15.0, 15.0], 40.0, [5.5, 10.0]),
        1e-9,
        "5.5 and 10",
    );
}

/// Many pairs of walls and sizes, beyond what the figures in the issue cover: each is built
/// with the closed-form volume, or refused for the size with a radius above it.
#[test]
fn every_size_is_built_or_refused_by_name() {
    let mut built = 0;
    for r in [[15.0, 15.0], [15.0, 10.0], [3.0, 25.0], [1.0, 1.0]] {
        for gap in [0.5, 7.0, 30.0] {
            let d = r[0] + r[1] + gap;
            let b = bosses(r, d, [5.0, 6.0]);
            let sides = [walls(&b, [0.0, 0.0], r[0]), walls(&b, [d, 0.0], r[1])];
            for ball in [0.3, 2.0, 11.0, 40.0, 1000.0] {
                let what = format!("{r:?} gap {gap} ball {ball}");
                match run(&b, &[ask(sides.clone(), ball)]) {
                    Ok(out) => {
                        full_clean(out.body(), &what);
                        close(
                            vol(out.body()) - vol(&b),
                            5.0 * section_area(r, d, [ball, ball]),
                            1e-7,
                            &what,
                        );
                        built += 1;
                    }
                    Err(
                        BetweenError::TooSmall { above, .. }
                        | BetweenError::RollsThrough { above, .. },
                    ) => assert!(ball <= above.mm(), "{what}: {above:?}"),
                    Err(e) => panic!("{what}: {e:?}"),
                }
            }
        }
    }
    assert!(built > 25, "{built}");
}

/// Faces no ball touches as asked: the same face on both sides, one boss inside the other's
/// outline, no common height, a bore, a plane, axes that lean, sides that share an edge.
#[test]
fn faces_no_such_ball_touches_are_refused() {
    let b = bosses([15.0, 10.0], 35.0, [30.0, 30.0]);
    let (one, two) = (walls(&b, [0.0, 0.0], 15.0), walls(&b, [35.0, 0.0], 10.0));
    let e = refused(&b, &[ask([one.clone(), one.clone()], 10.0)]);
    assert_eq!(e, BetweenError::BothSides { face: one[0] });
    assert_eq!(e.loci(), one[0].loci());

    // one above the other
    let apart = linked([15.0, 10.0], 35.0, [[0.0, 15.0], [15.0, 30.0]]);
    let sides = [
        walls(&apart, [0.0, 0.0], 15.0),
        walls(&apart, [35.0, 0.0], 10.0),
    ];
    assert_eq!(refused(&apart, &[ask(sides, 10.0)]), BetweenError::Apart);

    // a step on the boss itself
    let step = union(
        &cylinder([0.0; 3], UP, 15.0, 30.0),
        &cylinder([2.0, 0.0, 30.0], UP, 5.0, 10.0),
    );
    let sides = [
        walls(&step, [0.0, 0.0], 15.0),
        walls(&step, [2.0, 0.0], 5.0),
    ];
    assert_eq!(refused(&step, &[ask(sides, 10.0)]), BetweenError::NoBall);

    // a plane, and a bore beside the boss
    let top = b
        .faces()
        .find(|f| matches!(f.surface(), Surface::Plane(_)))
        .unwrap()
        .id();
    let e = refused(&b, &[ask([one, vec![top]], 10.0)]);
    assert_eq!(e, BetweenError::Wall { face: top });
    let bored = cut(&b, &cylinder([-40.0, 0.0, -20.0], UP, 5.0, 40.0));
    let bore = walls(&bored, [-40.0, 0.0], 5.0);
    let e = refused(
        &bored,
        &[ask([bore.clone(), walls(&bored, [0.0, 0.0], 15.0)], 10.0)],
    );
    assert_eq!(e, BetweenError::Wall { face: bore[0] });

    // a boss that leans
    let lean = union(&b, &cylinder([0.0, 40.0, -5.0], [0.1, 0.0, 1.0], 5.0, 30.0));
    let leaning = lean
        .faces()
        .find(|f| matches!(f.surface(), Surface::Cylinder(c) if c.frame().z().x.abs() > 0.01))
        .unwrap()
        .id();
    let e = refused(&lean, &[ask([two, vec![leaning]], 10.0)]);
    let BetweenError::AxesLean { angle } = e else {
        panic!("{e:?}");
    };
    assert!((fmath::tan(angle) - 0.1).abs() < 1e-9, "{angle}");
    assert_eq!(e.kind(), ErrorKind::Unsupported);

    // bosses that meet: the edge between them is what to round
    let near = bosses([15.0, 15.0], 28.0, [30.0, 30.0]);
    let sides = [
        walls(&near, [0.0, 0.0], 15.0),
        walls(&near, [28.0, 0.0], 15.0),
    ];
    let e = refused(&near, &[ask(sides, 10.0)]);
    assert!(matches!(e, BetweenError::SharedEdge { .. }), "{e:?}");
}

/// Another face in the filling is named, wherever it stands: a post inside the gap, one that
/// reaches in from outside, a part that touches nothing, a rib between the bosses, a shelf that
/// touches the filling's top.
#[test]
fn a_face_in_the_way_is_named() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let blocked: [(&str, Brep); 7] = [
        (
            "a part that floats in the gap",
            block([19.0, -1.0, 10.0], [21.0, 1.0, 12.0]),
        ),
        (
            "a post in the gap",
            cylinder([20.0, 0.0, 0.0], UP, 1.0, 12.0),
        ),
        (
            "a post through the gap",
            cylinder([20.0, 0.0, 0.0], UP, 1.0, 50.0),
        ),
        (
            "a post reaching in",
            cylinder([20.0, 5.0, 0.0], UP, 1.0, 12.0),
        ),
        (
            "a block as high as the bosses",
            block([18.0, -2.0, 0.0], [22.0, 2.0, 30.0]),
        ),
        ("a rib", block([10.0, -1.0, 0.0], [30.0, 1.0, 20.0])),
        (
            "a shelf at the bosses' tops",
            union(
                &block([18.0, 20.0, 0.0], [22.0, 24.0, 33.0]),
                &block([18.0, -2.0, 30.0], [22.0, 24.0, 33.0]),
            ),
        ),
    ];
    for (what, thing) in blocked {
        let b = union(&b, &thing);
        full_clean(&b, what);
        assert_eq!(shells(&b), if what.contains("floats") { 2 } else { 1 });
        let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
        let e = refused(&b, &[ask(sides.clone(), 10.0)]);
        match e {
            BetweenError::InTheWay { face } => {
                assert!(b.face(face).is_some(), "{what}");
                assert!(sides.iter().all(|s| !s.contains(&face)), "{what}");
            }
            BetweenError::WallCut { edge } => {
                assert!(b.edge(edge).is_some(), "{what}");
            }
            e => panic!("{what}: {e:?}"),
        }
    }
    // a post the ball would hit but the filling does not reach is no hindrance, as for `blend`
    let clear = union(&b, &cylinder([20.0, 12.0, 0.0], UP, 1.0, 12.0));
    let sides = [
        walls(&clear, [0.0, 0.0], 15.0),
        walls(&clear, [40.0, 0.0], 15.0),
    ];
    let out = run(&clear, &[ask(sides, 10.0)]).unwrap();
    full_clean(out.body(), "beside a post");
    assert!((vol(out.body()) - vol(&clear) - 3_748.963_723).abs() < 1e-6);
}

/// A post on a grid over the gap and round it: refused as in the way exactly where it and the
/// filling share material, and elsewhere the whole filling is added.
#[test]
fn a_post_is_in_the_way_exactly_where_it_meets_the_filling() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let arc = |c, s, e| Segment::arc(c, s, e, Sense::Reversed);
    let outline = vec![
        arc(p2(20.0, -15.0), p2(12.0, -9.0), p2(28.0, -9.0)),
        arc(p2(40.0, 0.0), p2(28.0, -9.0), p2(28.0, 9.0)),
        arc(p2(20.0, 15.0), p2(28.0, 9.0), p2(12.0, 9.0)),
        arc(p2(0.0, 0.0), p2(12.0, 9.0), p2(12.0, -9.0)),
    ];
    let filling = extrude_on(&plane_xy(), outline, Vec::new(), 0.0, 30.0);
    let (mut met, mut clear) = (0, 0);
    for x in [16.4, 20.0, 22.7] {
        for y in [-13.1, -7.7, -6.6, -4.0, 0.3, 5.2, 7.1, 11.0] {
            for top in [12.0, 41.0] {
                let what = format!("a post at {x} {y} up to {top}");
                let with = union(&b, &cylinder([x, y, 0.0], UP, 1.3, top));
                let room = vol(&with) + vol(&filling) - vol(&union(&with, &filling));
                let sides = [
                    walls(&with, [0.0, 0.0], 15.0),
                    walls(&with, [40.0, 0.0], 15.0),
                ];
                match run(&with, &[ask(sides.clone(), 10.0)]) {
                    Ok(out) => {
                        full_clean(out.body(), &what);
                        assert!(room.abs() < 1e-7, "{what}: {room} shared");
                        let added = vol(out.body()) - vol(&with);
                        assert!((added - 3_748.963_723).abs() < 1e-6, "{what}: {added}");
                        clear += 1;
                    }
                    Err(
                        BetweenError::InTheWay { face } | BetweenError::EndNotSquare { face, .. },
                    ) => {
                        assert!(room > 1e-7, "{what}: {room} shared");
                        assert!(sides.iter().all(|s| !s.contains(&face)), "{what}");
                        met += 1;
                    }
                    Err(e) => panic!("{what}: {e:?}"),
                }
            }
        }
    }
    assert!(met >= 20 && clear >= 8, "{met} met, {clear} clear");
}

/// The filling stands on the plate: a hole, a slot or the plate's end under it is refused, and
/// so is a second boss that stands on a step, or a bridge from top to top.
#[test]
fn a_filling_without_a_floor_is_refused() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let open: [(&str, Brep); 5] = [
        (
            "a bridge",
            union(&b, &block([0.0, -1.0, 30.0], [40.0, 1.0, 35.0])),
        ),
        ("the plate's end", {
            let short = block([-60.0, -60.0, -10.0], [100.0, 0.0, 0.0]);
            let one = union(&short, &cylinder([0.0; 3], UP, 15.0, 30.0));
            union(&one, &cylinder([40.0, 0.0, 0.0], UP, 15.0, 30.0))
        }),
        (
            "a hole",
            cut(&b, &cylinder([20.0, 0.0, -20.0], UP, 2.0, 25.0)),
        ),
        (
            "a slot",
            cut(&b, &block([19.0, -80.0, -4.0], [21.0, 80.0, 0.0])),
        ),
        ("a step", {
            let step = union(&plate(), &block([20.0, -60.0, 0.0], [100.0, 60.0, 5.0]));
            let one = union(&step, &cylinder([0.0; 3], UP, 15.0, 30.0));
            union(&one, &cylinder([40.0, 0.0, 5.0], UP, 15.0, 25.0))
        }),
    ];
    for (what, b) in open {
        full_clean(&b, what);
        let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
        let e = refused(&b, &[ask(sides, 10.0)]);
        let BetweenError::NoFloor { face } = e else {
            panic!("{what}: {e:?}");
        };
        assert!(b.face(face).is_some(), "{what}");
        assert_eq!(e.kind(), ErrorKind::Refused);
    }
}

/// Other bodies with two such walls: pillars between two plates, tubes, and bosses under a
/// plate.
#[test]
fn walls_that_end_otherwise_are_filled_too() {
    let (r, d) = ([15.0, 10.0], 35.0);
    let area = section_area(r, d, [10.0, 10.0]);
    let pair = bosses(r, d, [30.0, 30.0]);
    let bore = |x: f64, r: f64| cylinder([x, 0.0, -20.0], UP, r, 60.0);
    let bodies = [
        (
            "between two plates",
            union(&pair, &block([-60.0, -60.0, 30.0], [100.0, 60.0, 40.0])),
        ),
        ("tubes", cut(&cut(&pair, &bore(0.0, 14.0)), &bore(d, 9.5))),
        (
            "under a plate",
            moved(
                &pair,
                &Affine::rotation(p3(0.0, 0.0, 15.0), Vec3::new(1.0, 0.0, 0.0), PI).unwrap(),
            ),
        ),
    ];
    for (what, b) in bodies {
        full_clean(&b, what);
        let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [d, 0.0], 10.0)];
        let out = run(&b, &[ask(sides, 10.0)]).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        full_clean(out.body(), what);
        close(vol(out.body()) - vol(&b), 30.0 * area, 1e-9, what);
        assert_eq!(shells(out.body()), 1, "{what}");
        for m in &out.made {
            tangent_to_both(out.body(), m, 10.0, what);
        }
    }
}

/// Two posts over the heights `spans` with no plate: a bow joins them round their far sides,
/// between the heights 12 and 18.
fn linked(r: [f64; 2], d: f64, spans: [[f64; 2]; 2]) -> Brep {
    let post = |x: f64, r: f64, [lo, hi]: [f64; 2]| cylinder([x, 0.0, lo], UP, r, hi - lo);
    let (left, right) = (-r[0], d + r[1]);
    let bar = |x: [f64; 2], y: [f64; 2]| block([x[0], y[0], 12.0], [x[1], y[1], 18.0]);
    [
        post(d, r[1], spans[1]),
        bar([left - 10.0, left + 3.0], [-3.0, 3.0]),
        bar([left - 10.0, left - 4.0], [-60.0, 3.0]),
        bar([left - 10.0, right + 10.0], [-60.0, -54.0]),
        bar([right + 4.0, right + 10.0], [-60.0, 3.0]),
        bar([right - 3.0, right + 10.0], [-3.0, 3.0]),
    ]
    .iter()
    .fold(post(0.0, r[0], spans[0]), |b, part| union(&b, part))
}

/// The heights of the level faces of `b` that stand across the gap's middle, `(x, 0)`.
fn levels(b: &Brep, x: f64) -> Vec<f64> {
    let mut out: Vec<f64> = b
        .faces()
        .filter_map(|f| match f.surface() {
            Surface::Plane(p) if p.frame().z().z.abs() > 0.5 => {
                Some((f.id(), p.frame().origin().z))
            }
            _ => None,
        })
        .filter(|&(f, z)| {
            let near = scx_bodyq::closest_to_point(
                b,
                &[f],
                &[],
                p3(x, 0.0, z),
                &mut Budget::unlimited(),
                &Stop::new(),
            );
            near.unwrap().unwrap().distance.mm() < 1e-9
        })
        .map(|(_, z)| z)
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// No plate (issue 610, "Without a plate"): the rounds run over the heights both walls have,
/// and are closed flat in the plane of the rim that comes first at each end.
#[test]
fn without_a_plate_the_rounds_end_flat_at_the_first_rims() {
    let (r, d) = ([15.0, 15.0], 40.0);
    for (spans, ends, added, more) in [
        // both ends: one flat face across both posts and the filling
        ([[0.0, 30.0], [0.0, 30.0]], [0.0, 30.0], 3_748.963_723, 0),
        // each end carries on the flat end of one post and meets the other's wall
        ([[0.0, 30.0], [10.0, 40.0]], [10.0, 30.0], 2_499.309_149, 2),
        ([[10.0, 40.0], [0.0, 30.0]], [10.0, 30.0], 2_499.309_149, 2),
        // one post within the other's heights
        ([[0.0, 40.0], [10.0, 30.0]], [10.0, 30.0], 2_499.309_149, 2),
    ] {
        let what = format!("{spans:?}");
        let b = linked(r, d, spans);
        full_clean(&b, &what);
        assert_eq!(shells(&b), 1, "{what}");
        let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [d, 0.0], 15.0)];
        let out = run(&b, &[ask(sides, 10.0)]).unwrap();
        full_clean(out.body(), &what);
        let got = vol(out.body()) - vol(&b);
        assert!((got - added).abs() < 1e-6, "{what}: {got}");
        let [lower, upper] = ends;
        let formed = (upper - lower) * section_area(r, d, [10.0, 10.0]);
        close(got, formed, 1e-10, &what);
        assert_eq!(faces(out.body()), faces(&b) + more, "{what}");
        assert_eq!(levels(out.body(), d / 2.0), ends, "{what}");
        for m in &out.made {
            tangent_to_both(out.body(), m, 10.0, &what);
        }
    }
}

/// Two solids that touch nowhere are not joined, and a wall that ends on a slanting or a
/// curved face across the gap, an earlier chamfer or round among them, is refused with that
/// face.
#[test]
fn two_solids_and_ends_that_are_not_flat_are_refused() {
    let loose = union(
        &cylinder([0.0; 3], UP, 15.0, 30.0),
        &cylinder([40.0, 0.0, 0.0], UP, 15.0, 30.0),
    );
    assert_eq!(shells(&loose), 2);
    let sides = |b: &Brep| [walls(b, [0.0, 0.0], 15.0), walls(b, [40.0, 0.0], 15.0)];
    let e = refused(&loose, &[ask(sides(&loose), 10.0)]);
    assert_eq!(e, BetweenError::TwoSolids);
    assert_eq!(e.kind(), ErrorKind::Refused);

    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let slant = Affine::rotation(p3(0.0, 0.0, 25.0), Vec3::new(1.0, 0.0, 0.0), 0.1).unwrap();
    let slab = moved(&block([-20.0, -40.0, 25.0], [20.0, 40.0, 60.0]), &slant);
    let dome = cylinder([0.0, -60.0, 0.0], [0.0, 1.0, 0.0], 25.0, 120.0);
    let block_less_dome = cut(&block([-20.0, -40.0, 5.0], [20.0, 40.0, 60.0]), &dome);
    let (rim, foot) = (p3(0.0, 15.0, 30.0), p3(0.0, 15.0, 0.0));
    for (what, b) in [
        ("slanting", cut(&b, &slab)),
        ("curved", cut(&b, &block_less_dome)),
        ("a chamfered rim", chamfer(&b, &[rim], 1.0).unwrap()),
        ("a rounded rim", fillet(&b, &[rim], 2.0).unwrap()),
        ("a rounded foot", fillet(&b, &[foot], 2.0).unwrap()),
    ] {
        full_clean(&b, what);
        let e = refused(&b, &[ask(sides(&b), 10.0)]);
        let BetweenError::EndNotSquare { edge, face } = e else {
            panic!("{what}: {e:?}");
        };
        assert!(
            b.edge(edge).unwrap().fins().any(|f| f.face == face),
            "{what}"
        );
        assert_eq!(e.kind(), ErrorKind::Unsupported, "{what}");
    }
}

/// A wall made of several faces is one side when all of them are named that the filling
/// touches; a face left out is a refusal that names it.
#[test]
fn a_wall_of_several_faces_is_one_side() {
    // a boss whose outline is two arcs, split facing the gap
    let halves = |x: f64, r: f64| {
        let c = p2(x, 0.0);
        let (e, w) = (p2(x + r, 0.0), p2(x - r, 0.0));
        let arcs = vec![
            Segment::arc(c, e, w, Sense::Forward),
            Segment::arc(c, w, e, Sense::Forward),
        ];
        extrude_on(&plane_xy(), arcs, Vec::new(), 0.0, 30.0)
    };
    let b = union(&union(&plate(), &halves(0.0, 15.0)), &halves(40.0, 15.0));
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
    assert_eq!(sides.each_ref().map(Vec::len), [2, 2]);
    let out = run(&b, &[ask(sides.clone(), 10.0)]).unwrap();
    full_clean(out.body(), "halves");
    assert!((vol(out.body()) - vol(&b) - 3_748.963_723).abs() < 1e-6);
    // in front the round meets the faces in front
    let front = |f: FaceId| {
        let b = b.face(f).unwrap();
        let scx_brep::EdgeShape::Curve { curve, interval } = b
            .uses()
            .map(|u| u.edge().shape())
            .find(|e| {
                matches!(
                    e,
                    scx_brep::EdgeShape::Curve {
                        curve: scx_curve::Curve::Circle(_),
                        ..
                    }
                )
            })
            .unwrap()
        else {
            unreachable!()
        };
        curve.point(interval.mid()).y > 0.0
    };
    for (m, in_front) in out.made.iter().zip([true, false]) {
        for f in m.between() {
            assert_eq!(front(f), in_front, "{f:?}");
        }
    }
    let [one, two] = sides;
    let e = refused(&b, &[ask([vec![one[0]], two], 10.0)]);
    let BetweenError::RunsOn { face, .. } = e else {
        panic!("{e:?}");
    };
    assert_eq!(face, one[1]);
}

/// Three bosses: two gaps in one call, each with its rounds, named by its ask; where the
/// fillings would run into each other the later ask is refused.
#[test]
fn several_gaps_in_one_call() {
    let post = |x: f64, y: f64| cylinder([x, y, 0.0], UP, 15.0, 30.0);
    let row = union(&bosses([15.0, 15.0], 40.0, [30.0, 30.0]), &post(0.0, 40.0));
    let at = [[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]];
    let [a, b, c] = at.map(|p| walls(&row, p, 15.0));
    let asks = [
        ask([a.clone(), b.clone()], 6.0),
        ask([c.clone(), a.clone()], 7.0),
    ];
    let out = run(&row, &asks).unwrap();
    full_clean(out.body(), "two gaps");
    let area = |r: f64| section_area([15.0, 15.0], 40.0, [r, r]);
    close(
        vol(out.body()) - vol(&row),
        30.0 * (area(6.0) + area(7.0)),
        1e-9,
        "two gaps",
    );
    assert_eq!(
        out.made.iter().map(MadeBetween::ask).collect::<Vec<_>>(),
        [0, 0, 1, 1]
    );
    for m in &out.made {
        tangent_to_both(out.body(), m, [6.0, 7.0][m.ask()], "two gaps");
        for (f, side) in m.between().iter().zip(&asks[m.ask()].sides) {
            assert!(side.contains(f), "{f:?} is a face of the asked body");
        }
    }
    // balls so large that both fillings want the same corner of the first boss
    let asks = [ask([a.clone(), b], 60.0), ask([a, c], 60.0)];
    let e = refused(&row, &asks);
    assert_eq!(e, BetweenError::FillsMeet { ask: 1 });
}

/// What cannot be read as an ask is refused before anything is built, whatever the numbers.
#[test]
fn asks_that_say_nothing_are_refused() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
    assert_eq!(refused(&b, &[]), BetweenError::NoAsks);
    for r in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        -10.0,
        1e-300,
        1e-5,
    ] {
        let e = refused(&b, &[ask(sides.clone(), r)]);
        assert!(matches!(e, BetweenError::Size { .. }), "{r}: {e:?}");
    }
    // at 1e8 the round would be flat to the zone
    for r in [1e8, 1e12, 1e150, f64::MAX] {
        let e = refused(&b, &[ask(sides.clone(), r)]);
        assert_eq!(e, BetweenError::TooLarge { ask: 0 }, "{r}");
    }
    for bad in [f64::NAN, f64::INFINITY] {
        let e = refused(&b, &[ask_near(sides.clone(), 10.0, p3(20.0, bad, 0.0))]);
        assert_eq!(e, BetweenError::Near);
    }
    let on_the_plane = ask_near(sides.clone(), 10.0, p3(20.0, 0.0, 10.0));
    let e = refused(&b, &[on_the_plane]);
    assert!(matches!(e, BetweenError::NearBoth { .. }), "{e:?}");
    let [one, two] = sides.clone();
    let e = refused(&b, &[ask([one, Vec::new()], 10.0)]);
    assert_eq!(e, BetweenError::NoFaces);
    // a face of another body
    let other = union(&b, &cylinder([0.0, 40.0, 0.0], UP, 5.0, 10.0));
    let gone = walls(&other, [0.0, 40.0], 5.0);
    assert!(b.face(gone[0]).is_none());
    let e = refused(&b, &[ask([gone.clone(), two], 10.0)]);
    assert_eq!(e, BetweenError::NoFace { face: gone[0] });

    let near = |r: f64, y: f64| ask_near(sides.clone(), r, p3(20.0, y, 0.0));
    let e = refused(&b, &[near(10.0, 5.0)]);
    assert_eq!(e, BetweenError::OtherSideOpen { ask: 0 });
    let e = refused(&b, &[near(10.0, 5.0), near(9.0, -5.0), near(8.0, 9.0)]);
    assert_eq!(e, BetweenError::AskedTwice { asks: [0, 2] });
    let e = refused(&b, &[ask(sides.clone(), 10.0), ask(sides.clone(), 9.0)]);
    assert_eq!(e, BetweenError::AskedTwice { asks: [0, 1] });

    let chamfer = BetweenAsk {
        size: Size::Chamfer(Chamfer::Equal(mm(3.0))),
        ..ask(sides.clone(), 10.0)
    };
    assert_eq!(refused(&b, &[chamfer]), BetweenError::SizeKind { ask: 0 });
    let chord = BetweenAsk {
        section: Section::Chord,
        ..ask(sides, 10.0)
    };
    assert_eq!(refused(&b, &[chord]), BetweenError::Section { ask: 0 });
}

/// A set stop and a spent budget end the operation as what they are, at any point of it.
#[test]
fn a_stop_and_a_budget_end_it() {
    let b = bosses([15.0, 15.0], 40.0, [30.0, 30.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [40.0, 0.0], 15.0)];
    let asks = [ask(sides, 10.0)];
    let within = |settings: Settings, stop: &Stop| {
        let doc = Document::default();
        let mut scratch = Scratch::new();
        blend_between(
            &b,
            &asks,
            &mut Cx::new(&doc, &settings, &mut scratch, stop, &NoTrace),
        )
    };
    let stop = Stop::new();
    stop.set();
    assert_eq!(
        within(Settings::new(), &stop).unwrap_err().kind(),
        ErrorKind::Cancelled
    );
    let free = Stop::new();
    let mut spent = 0;
    for limit in (0..24).map(|i| 1_u64 << i) {
        match within(Settings::new().with_budget(limit), &free) {
            Ok(out) => full_clean(out.body(), "within a budget"),
            Err(e) => {
                assert_eq!(e.kind(), ErrorKind::Exhausted, "{limit}: {e:?}");
                spent += 1;
            }
        }
    }
    assert!((1..24).contains(&spent), "{spent}");
}

/// The same ask gives the same body and the same names.
#[test]
fn it_is_deterministic() {
    let b = bosses([15.0, 10.0], 35.0, [30.0, 20.0]);
    let sides = [walls(&b, [0.0, 0.0], 15.0), walls(&b, [35.0, 0.0], 10.0)];
    let mut turned = sides.clone().map(|mut s| {
        s.reverse();
        s
    });
    let first = turned[0].first().copied().unwrap();
    turned[0].push(first);
    let [one, two] = [sides, turned].map(|s| run(&b, &[ask(s, 10.0)]).unwrap());
    assert_eq!(one.made, two.made);
    assert_eq!(one.done.changes, two.done.changes);
    assert_eq!(
        scx_record::write_text(one.body()).unwrap(),
        scx_record::write_text(two.body()).unwrap()
    );
}

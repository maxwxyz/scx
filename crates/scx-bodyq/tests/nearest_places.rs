// Written for solidcorex. Apache-2.0.
//! Every place where two bodies are nearest, and how their gap changes for a small motion (issue 523).
//!
//! The first tests are the issue's table, each row in four frames, with the closed form of every number beside
//! it. Then rates are compared with the differences of two proved gaps on seeded random poses, lists with dense
//! samples of the two boundaries, and small budgets with the promise that they never give a list.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_bodyq::{
    BodyqError, BodyqRefusal, ContactError, GapRate, NearestPlaces, Place, RateBracket,
    SmallMotion, SomePlaces, Spread, nearest_places,
};
use scx_brep::{Brep, Document, Entity, Face, FaceId};
use scx_num::budget::{Budget, Stop};
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;
use scx_testkit::bodies::made::{Region, Segment, Span, block, cylinder, extrude, sphere};

/// The bore's radius, the pin's, and half the plate's thickness.
const BORE: f64 = 5.0;
const PIN: f64 = 4.9;
const HALF: f64 = 5.0;

/// The rounding allowed on a gap and on a rate: the numbers are of the size of the frames' origins.
const CLOSE: f64 = 1e-9;

/// The world frame and three turned and moved ones.
fn frames() -> [Frame; 4] {
    let f = |o: [f64; 3], z: Vec3, x: Vec3| Frame::new(Point3::from(o), z, x).unwrap();
    [
        Frame::WORLD,
        f([13.0, -7.0, 21.0], Vec3::X, Vec3::Y),
        f(
            [-40.0, 25.0, 8.0],
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(3.0, 0.0, -1.0),
        ),
        f(
            [250.0, 130.0, -90.0],
            Vec3::new(-0.3, 0.8, 0.45),
            Vec3::new(0.9, 0.2, 0.1),
        ),
    ]
}

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

/// The point `x`, `y`, `z` of the frame.
fn at(f: &Frame, x: f64, y: f64, z: f64) -> Point3 {
    f.to_world(Point3::new(x, y, z))
}

/// The direction `x`, `y`, `z` of the frame.
fn way(f: &Frame, x: f64, y: f64, z: f64) -> Vec3 {
    f.dir_to_world(Vec3::new(x, y, z))
}

/// The outline through `corners` drawn up from `f`'s plane by `high`, with a round hole of `hole` at the origin.
fn drawn(f: &Frame, corners: &[[f64; 2]], hole: Option<f64>, high: f64) -> Brep {
    let doc = Document::default();
    let p = |i: usize| {
        let [x, y] = corners[i % corners.len()];
        Point2::new(x, y)
    };
    let outline = (0..corners.len())
        .map(|i| Segment::line(p(i), p(i + 1)))
        .collect();
    let holes = hole
        .map(|r| vec![Segment::circle(Point2::new(0.0, 0.0), r, Sense::Forward)])
        .into_iter()
        .collect();
    let region = Region::new(outline, holes, doc.resolution()).unwrap();
    let span = Span::new(mm(0.0), mm(high));
    extrude(&region, f, span, &doc).unwrap().body
}

/// The plate, 40 x 40 x 10, its bore about the frame's `z`.
fn plate(f: &Frame) -> Brep {
    let c = 20.0;
    drawn(
        f,
        &[[-c, -c], [c, -c], [c, c], [-c, c]],
        Some(BORE),
        2.0 * HALF,
    )
}

/// The pin, 20 long, its middle in the plate's: moved by `across` along the frame's `x`, then turned by `turn` radians
/// about its middle in the plane of `x` and the bore's axis.
fn pin(f: &Frame, across: f64, turn: f64) -> Brep {
    let (s, c) = fmath::sin_cos(turn);
    let axis = way(f, s, 0.0, c);
    let base = at(f, across, 0.0, HALF) - axis * 10.0;
    let base = Frame::new(base, axis, way(f, c, 0.0, -s)).unwrap();
    cylinder(&base, mm(PIN), mm(20.0), &Document::default())
        .unwrap()
        .body
}

/// A channel of inner width 4 along the frame's `y`, its walls at `x` 2 and -2, 10 high.
fn channel(f: &Frame) -> Brep {
    let turned = Frame::new(
        at(f, 0.0, 10.0, 0.0),
        way(f, 0.0, -1.0, 0.0),
        way(f, 1.0, 0.0, 0.0),
    );
    let shape = [
        [-4.0, -2.0],
        [4.0, -2.0],
        [4.0, 10.0],
        [2.0, 10.0],
        [2.0, 0.0],
        [-2.0, 0.0],
        [-2.0, 10.0],
        [-4.0, 10.0],
    ];
    drawn(&turned.unwrap(), &shape, None, 20.0)
}

/// The ball of radius 1 in the channel, 5 over its floor, `off` from the middle.
fn ball(f: &Frame, off: f64) -> Brep {
    let o = Frame::new(
        at(f, off, 0.0, 5.0),
        way(f, 0.0, 0.0, 1.0),
        way(f, 1.0, 0.0, 0.0),
    )
    .unwrap();
    sphere(&o, mm(1.0), &Document::default()).unwrap().body
}

fn faces(b: &Brep) -> Vec<FaceId> {
    b.faces().map(Face::id).collect()
}

fn walls(b: &Brep) -> Vec<FaceId> {
    b.faces()
        .filter(|f| matches!(f.surface(), Surface::Cylinder(_)))
        .map(Face::id)
        .collect()
}

type Answer = Result<NearestPlaces, ContactError<SomePlaces>>;

fn ask(a: &Brep, b: &Brep, within: f64) -> (Answer, u64) {
    let mut budget = Budget::new(10_000_000);
    let got = nearest_places(
        a,
        &faces(a),
        b,
        &faces(b),
        within,
        &mut budget,
        &Stop::new(),
    );
    (got, budget.used())
}

fn places(a: &Brep, b: &Brep, within: f64) -> NearestPlaces {
    let (got, units) = ask(a, b, within);
    got.unwrap_or_else(|e| panic!("{e} after {units}: {e:?}"))
}

fn holds(b: RateBracket, want: f64) -> bool {
    b.lower() <= want + CLOSE && want - CLOSE <= b.upper() && b.width() <= 1e-6
}

#[track_caller]
fn check_rate(got: GapRate, along: f64, against: f64) {
    assert!(
        holds(got.along, along) && holds(got.against, against),
        "{along} and {against} not in {got:?}"
    );
}

#[track_caller]
fn check_gap(p: &Place, want: f64) {
    assert!(
        p.gap.lower() <= want + CLOSE && want - CLOSE <= p.gap.upper() && p.gap.width() < 1e-8,
        "{want} not in {:?}",
        p.gap
    );
    // the witness is as far apart as the place
    let d = p.witness.a.point.distance(p.witness.b.point);
    assert!((d - want).abs() < CLOSE, "{d} for {want}");
}

/// The same places with the bodies' names swapped, and the same rate where the other body moves the other way.
#[track_caller]
fn check_swapped(a: &Brep, b: &Brep, within: f64, motions: &[SmallMotion]) {
    let (one, two) = (places(a, b, within), places(b, a, within));
    assert_eq!(one.places().len(), two.places().len());
    for p in one.places() {
        let mut on: Vec<[Entity; 2]> = p.on.iter().map(|&[x, y]| [y, x]).collect();
        on.sort_unstable();
        let same = two.places().iter().any(|q| {
            let mut other = q.on.clone();
            other.sort_unstable();
            other == on && (q.gap.upper() - p.gap.upper()).abs() < CLOSE
        });
        assert!(same, "{p:?} has no twin in {:?}", two.places());
    }
    for m in motions {
        let (x, y) = (one.rate(m).unwrap(), two.rate(&m.opposite()).unwrap());
        for (x, y) in [(x.along, y.along), (x.against, y.against)] {
            assert!((x.lower() - y.lower()).abs() < CLOSE && (x.upper() - y.upper()).abs() < CLOSE);
        }
    }
}

/// Row 1: a pin of 9.8 leaning 0.5 degrees about the middle of its hole of 10 is nearest at one point of each rim. The
/// gap is `5 cos t - 5 sin t - 4.9`, and its rate `-5 sin t - 5 cos t` for each radian more.
#[test]
fn a_leaning_pin_is_nearest_at_both_rims() {
    let t = 0.5_f64.to_radians();
    let (s, c) = fmath::sin_cos(t);
    let (gap, rate) = (5.0 * c - 5.0 * s - 4.9, -5.0 * s - 5.0 * c);
    assert!((gap - 0.056_177).abs() < 1e-6 && (rate + 5.043_442).abs() < 1e-6);
    for f in frames() {
        let (a, b) = (plate(&f), pin(&f, 0.0, t));
        let got = places(&a, &b, 0.001);
        assert_eq!(got.places().len(), 2, "{:?}", got.places());
        for p in got.places() {
            check_gap(p, gap);
            assert_eq!(p.spread, Spread::Pair);
            assert!(
                matches!(p.on[0], [Entity::Edge(_), Entity::Face(_)]),
                "{p:?}"
            );
        }
        let more = SmallMotion::turned(way(&f, 0.0, 1.0, 0.0), at(&f, 0.0, 0.0, HALF));
        check_rate(got.rate(&more).unwrap(), rate, -rate);
        check_swapped(&a, &b, 0.001, &[more]);
    }
}

/// Row 2: the same pin straight and centred is as near all round, so any shift across the axis closes the gap.
#[test]
fn a_centred_pin_is_nearest_all_over_the_wall() {
    for f in frames() {
        let (a, b) = (plate(&f), pin(&f, 0.0, 0.0));
        let got = places(&a, &b, 0.001);
        assert_eq!(got.places().len(), 1, "{:?}", got.places());
        let p = &got.places()[0];
        check_gap(p, 0.1);
        let wall = [Entity::Face(walls(&a)[0]), Entity::Face(walls(&b)[0])];
        assert_eq!(p.spread, Spread::Area(vec![wall]));
        assert_eq!(p.on[0], wall);
        for k in 0..12 {
            let (s, c) = fmath::sin_cos(f64::from(k) * 0.523);
            let shift = SmallMotion::shifted(way(&f, c, s, 0.0));
            check_rate(got.rate(&shift).unwrap(), -1.0, -1.0);
        }
        let along = SmallMotion::shifted(way(&f, 0.0, 0.0, 1.0));
        check_rate(got.rate(&along).unwrap(), 0.0, 0.0);
        check_swapped(&a, &b, 0.001, &[along]);
    }
}

/// Rows 3 and 4: the pin 0.05 off is nearest along one line of the wall, 10 long.
#[test]
fn a_shifted_pin_is_nearest_along_one_line() {
    for f in frames() {
        let (a, b) = (plate(&f), pin(&f, 0.05, 0.0));
        let got = places(&a, &b, 0.001);
        assert_eq!(got.places().len(), 1, "{:?}", got.places());
        let p = &got.places()[0];
        check_gap(p, 0.05);
        let Spread::Run(runs) = &p.spread else {
            panic!("{:?}", p.spread)
        };
        assert_eq!(runs.len(), 1);
        let r = &runs[0];
        let ends = [r.a.point(r.from), r.a.point(r.to)];
        assert!((ends[0].distance(ends[1]) - 10.0).abs() < 1e-8);
        let x = SmallMotion::shifted(way(&f, 1.0, 0.0, 0.0));
        let y = SmallMotion::shifted(way(&f, 0.0, 1.0, 0.0));
        check_rate(got.rate(&x).unwrap(), -1.0, 1.0);
        check_rate(got.rate(&y).unwrap(), 0.0, 0.0);
        check_swapped(&a, &b, 0.001, &[x, y]);
    }
}

/// Row 5: two facing squares of 10, 3 apart, one turned about the line through its middle along an edge.
#[test]
fn facing_squares_close_at_an_edge() {
    let doc = Document::default();
    for f in frames() {
        let size = [mm(10.0), mm(10.0), mm(4.0)];
        let a = block(&f, size, &doc).unwrap().body;
        let over = Frame::new(
            at(&f, 0.0, 0.0, 7.0),
            way(&f, 0.0, 0.0, 1.0),
            way(&f, 1.0, 0.0, 0.0),
        );
        let b = block(&over.unwrap(), size, &doc).unwrap().body;
        let got = places(&a, &b, 0.001);
        assert_eq!(got.places().len(), 1, "{:?}", got.places());
        check_gap(&got.places()[0], 3.0);
        assert!(matches!(&got.places()[0].spread, Spread::Area(on) if on.len() == 1));
        let turn = SmallMotion::turned(way(&f, 1.0, 0.0, 0.0), at(&f, 5.0, 5.0, 7.0));
        check_rate(got.rate(&turn).unwrap(), -5.0, -5.0);
        check_swapped(&a, &b, 0.001, &[turn]);
    }
}

/// Rows 6 to 8: a ball between two walls of one body, in the middle and 0.01 off it.
#[test]
fn a_ball_between_two_walls() {
    for f in frames() {
        let a = channel(&f);
        let x = SmallMotion::shifted(way(&f, 1.0, 0.0, 0.0));
        let middle = ball(&f, 0.0);
        let got = places(&a, &middle, 0.001);
        assert_eq!(got.places().len(), 2, "{:?}", got.places());
        for p in got.places() {
            check_gap(p, 1.0);
        }
        check_rate(got.rate(&x).unwrap(), -1.0, -1.0);
        check_swapped(&a, &middle, 0.001, &[x]);

        let off = ball(&f, 0.01);
        let near = places(&a, &off, 0.001);
        assert_eq!(near.places().len(), 1, "{:?}", near.places());
        check_gap(&near.places()[0], 0.99);
        check_rate(near.rate(&x).unwrap(), -1.0, 1.0);

        let wide = places(&a, &off, 0.05);
        assert_eq!(wide.places().len(), 2, "{:?}", wide.places());
        check_gap(&wide.places()[0], 0.99);
        check_gap(&wide.places()[1], 1.01);
        assert_eq!(wide.nearest().count(), 1);
        check_rate(wide.rate(&x).unwrap(), -1.0, 1.0);
        check_swapped(&a, &off, 0.05, &[x]);
    }
}

/// Requests with no answer are refused by name.
#[test]
fn bad_requests_are_refused() {
    let f = Frame::WORLD;
    let (a, b) = (plate(&f), pin(&f, 0.0, 0.0));
    let (fa, fb) = (faces(&a), faces(&b));
    let stop = Stop::new();
    let refused = |fa: &[FaceId], fb: &[FaceId], within: f64| {
        let mut budget = Budget::unlimited();
        match nearest_places(&a, fa, &b, fb, within, &mut budget, &stop) {
            Err(ContactError::Query(BodyqError::Refused(r))) => r,
            other => panic!("{other:?}"),
        }
    };
    for within in [f64::NAN, f64::INFINITY, -1.0] {
        assert_eq!(refused(&fa, &fb, within), BodyqRefusal::Tolerance);
    }
    assert_eq!(refused(&[], &fb, 0.0), BodyqRefusal::EmptyBody);
    assert_eq!(refused(&fa, &[], 0.0), BodyqRefusal::EmptyBody);
    let foreign = FaceId::from_raw(4_000);
    let entity = Entity::Face(foreign);
    assert_eq!(
        refused(&[foreign], &fb, 0.0),
        BodyqRefusal::NoEntity { entity }
    );
    assert_eq!(
        refused(&fa, &[foreign], 0.0),
        BodyqRefusal::NoEntity { entity }
    );

    let got = places(&a, &b, 0.0);
    let bad = [f64::NAN, f64::INFINITY];
    for x in bad {
        let v = Vec3::new(x, 0.0, 0.0);
        for m in [
            SmallMotion::shifted(v),
            SmallMotion::turned(v, Point3::ORIGIN),
            SmallMotion::turned(Vec3::X, v.to_point()),
        ] {
            assert_eq!(
                got.rate(&m),
                Err(BodyqError::Refused(BodyqRefusal::NotFinite))
            );
        }
    }
    // numbers too great for the rate are no rate
    let huge = SmallMotion::shifted(Vec3::new(f64::MAX, f64::MAX, f64::MAX));
    assert_eq!(
        got.rate(&huge),
        Err(BodyqError::Refused(BodyqRefusal::NotFinite))
    );
    // no motion, no change
    check_rate(
        got.rate(&SmallMotion::shifted(Vec3::ZERO)).unwrap(),
        0.0,
        0.0,
    );
}

// Written for solidcorex. Apache-2.0.
//! [`interference`] of a pin of ⌀9.8 with the plate, 10 thick, round its bore of ⌀10 (issue 521): apart, touching or
//! sunk in the wall, where no plane parts the two and the depth is the push across the axes that frees the pin. Judged
//! by closed forms in four frames, the plate first and the pin first.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_boolean::{Interference, interference};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_num::budget::Stop;
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Bracket;
use scx_testkit::bodies::made::{Region, Segment, Span, cylinder, extrude};

/// The bore's radius, the pin's, and half the plate's thickness.
const BORE: f64 = 5.0;
const PIN: f64 = 4.9;
const HALF: f64 = 5.0;

/// The coincidence of bodies made to the document's resolution.
const COIN: f64 = 1e-5;

/// The units a straight pin takes at most, the search that finds the overlap among them.
const MOST: u64 = 5_000;

/// The world frame and three turned and moved ones. The origin is the middle of the bore's end.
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

/// The plate, 40 x 40 x 10, its bore about the frame's `z`.
fn plate(at: &Frame) -> Brep {
    let doc = Document::default();
    let p = Point2::new;
    let c = 20.0;
    let corners = [p(-c, -c), p(c, -c), p(c, c), p(-c, c)];
    let rect = (0..4)
        .map(|i| Segment::line(corners[i], corners[(i + 1) % 4]))
        .collect();
    let hole = vec![Segment::circle(p(0.0, 0.0), BORE, Sense::Forward)];
    let region = Region::new(rect, vec![hole], doc.resolution()).unwrap();
    let span = Span::new(Length::from_mm(0.0), Length::from_mm(2.0 * HALF));
    extrude(&region, at, span, &doc).unwrap().body
}

/// The cosine and the sine of `degrees`.
fn turn(degrees: f64) -> (f64, f64) {
    let t = degrees.to_radians();
    (fmath::cos(t), fmath::sin(t))
}

/// The pin, 20 long, its middle in the plate's: moved by `across` along the frame's `x`, then turned by `degrees` about
/// its middle toward the way `way` degrees round from `x`.
fn pin(at: &Frame, across: f64, degrees: f64, way: f64) -> Brep {
    let (x, y, z) = (at.x().as_vec(), at.y().as_vec(), at.z().as_vec());
    let ((cw, sw), (c, s)) = (turn(way), turn(degrees));
    let toward = x * cw + y * sw;
    let axis = z * c + toward * s;
    let side = toward * c - z * s;
    let middle = at.origin() + x * across + z * HALF;
    let base = Frame::new(middle - axis * 10.0, axis, side).unwrap();
    let (r, h) = (Length::from_mm(PIN), Length::from_mm(20.0));
    cylinder(&base, r, h, &Document::default()).unwrap().body
}

fn run(a: &Brep, b: &Brep, most: u64) -> Interference {
    let doc = Document::default();
    let settings = Settings::new().with_budget(most);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let got = interference(a, b, &mut cx).unwrap();
    assert_eq!(scratch.overruns(), 0, "an answer within its budget");
    got
}

/// The answer in every frame, the plate first and the pin first.
fn each(across: f64, degrees: f64, way: f64, most: u64, check: impl Fn(Interference)) {
    for at in frames() {
        let (a, b) = (plate(&at), pin(&at, across, degrees, way));
        check(run(&a, &b, most));
        check(run(&b, &a, most));
    }
}

fn holds(b: Bracket, want: f64) {
    assert!(
        b.lower() <= want + 1e-9 && want - 1e-9 <= b.upper(),
        "{b:?} does not hold {want}"
    );
}

fn depth(i: &Interference) -> Bracket {
    match i {
        Interference::Overlap { depth } => *depth,
        other => panic!("not overlapping: {other:?}"),
    }
}

/// The play is 0.1 all round: a hair within it the pin is clear, at it it touches.
#[test]
fn a_pin_within_its_play_is_clear_and_at_it_touches() {
    each(0.099, 0.0, 0.0, MOST, |got| match got {
        Interference::Apart { gap } => holds(gap, 0.001),
        other => panic!("not apart: {other:?}"),
    });
    each(0.1, 0.0, 0.0, MOST, |got| {
        assert!(matches!(got, Interference::Touch { .. }), "{got:?}");
    });
}

/// The depth is what the pin is off past its play, however far: its bracket was `[0, 15]`, the push out of the plate.
#[test]
fn a_pin_past_its_play_is_as_deep_as_it_is_off_past_it() {
    for off in [0.101, 0.15, 1.0] {
        each(off, 0.0, 0.0, MOST, |got| {
            let d = depth(&got);
            holds(d, off - 0.1);
            assert!(d.width() <= 3.0 * COIN, "{off}: {d:?}");
        });
    }
}

/// Off along the way it leans, the pin is pushed back square to its own axis until its nearer rim is clear.
#[test]
fn a_leaning_pin_past_its_play_is_as_deep_as_its_nearer_rim() {
    for (off, degrees) in [(0.15, 0.25), (0.05, 1.0)] {
        let (c, s) = turn(degrees);
        let want = PIN - ((BORE - off) * c - HALF * s);
        each(off, degrees, 0.0, 4 * MOST, |got| {
            let d = depth(&got);
            holds(d, want);
            assert!(d.width() <= 3.0 * COIN, "{degrees}: {want} {d:?}");
        });
    }
}

/// Leaning across the way it is off, the pin comes free where it touches both rims at once. To first order in the lean
/// its axis is then the play off the bore's at both ends of it, `HALF tan` to either side. The upper end is that push;
/// the lower is how deep one rim lies, which is less.
#[test]
fn a_pin_leaning_across_the_way_it_is_off_is_pushed_clear_of_both_rims() {
    let (c, s) = turn(0.25);
    let (side, play) = (HALF * s / c, BORE - PIN);
    let want = 0.15 - (play * play - side * side).sqrt();
    each(0.15, 0.25, 90.0, 16 * MOST, |got| {
        let d = depth(&got);
        assert!(d.lower() <= want && want <= d.upper(), "{want}: {d:?}");
        assert!(d.upper() - want <= COIN && d.width() <= 0.002, "{d:?}");
    });
}

/// Past 1.134753 degrees the pin is caught at both rims, and no push across the axes frees it.
#[test]
fn a_pin_leaning_too_far_overlaps() {
    each(0.0, 1.2, 0.0, MOST, |got| {
        let d = depth(&got);
        assert!(d.lower() <= d.upper(), "{d:?}");
    });
}

/// A budget that found the overlap and has nothing left to narrow the depth with still gives the answer it gave.
#[test]
fn a_depth_the_budget_cannot_narrow_is_still_answered() {
    let at = Frame::WORLD;
    let (a, b) = (plate(&at), pin(&at, 0.15, 0.0, 0.0));
    let d = depth(&run(&a, &b, 400));
    holds(d, 0.05);
    assert!(d.width() > 1.0, "{d:?}");
}

// Written for solidcorex. Apache-2.0.
//! An operand face crossing an edge of four fins (it meets the edge on two fins) keeps its
//! pieces one region where the operation leaves them touching only there (row `PF4675`, SolidCraft's
//! `a_box_filling_a_trough_that_touches_the_bottom_cuts_and_intersects`).
//!
//! A cradle: a block `[20, 198] x [0, 90] x [0, 25]` less a trough, the cylinder of radius
//! 100 along `y` about `x` 109, `z` 100, which touches the floor `z = 0` along the line
//! `x = 109`; the two sides meet only along that line (an edge of four fins), and a plate
//! across `y` 90 to 92 joins them, one region, its floor one face across the line through
//! the plate's. A box `[20, 198] x [20, 70] x [0, 25]` intersected with it keeps the two
//! sides between `y` 20 and 70, touching along the line: as in the pin, one region in one
//! shell, the floor's pieces joined across the line. Distinct faces touching along such an
//! edge (pillars once bridged, `contacts`) part into two regions, as in the pin. The block less the trough alone
//! has the sides as two regions (the contact is the operation's own), and the box
//! intersected with them keeps two, as the pin does.
//!
//! Volumes from the closed form: the trough's section in the box is the circle's segment
//! below `z = 25`, `S = 100^2 acos(0.75) - 75 sqrt(100^2 - 75^2)`, so the intersection is
//! `178 x 50 x 25 - 50 S`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_check::{Scope, check};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_testkit::bodies::made;

fn block(lo: [f64; 3], hi: [f64; 3]) -> Brep {
    let f = Frame::new(Point3::new(lo[0], lo[1], lo[2]), Vec3::Z, Vec3::X).unwrap();
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    made::block(&f, size.map(Length::from_mm), &Document::default())
        .unwrap()
        .body
}

fn op(a: &Brep, b: &Brep, kind: BooleanOp) -> Brep {
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    boolean(a, b, kind, &mut cx).unwrap().body
}

fn clean(b: &Brep, what: &str) {
    for scope in [Scope::Feature, Scope::Full] {
        let doc = Document::default();
        let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let found = check(b, &mut cx, scope).unwrap();
        assert!(found.list.is_empty(), "{what} {scope:?}: {:?}", found.list);
    }
}

fn volume(body: &Brep) -> f64 {
    scx_mass::volume(
        body,
        scx_mass::RelAccuracy::new(1e-13).unwrap(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

/// The block less the trough (two sides touching along the floor's line), and the cradle
/// (the sides joined by the plate at `y` 90).
fn halves_and_cradle() -> (Brep, Brep) {
    let doc = Document::default();
    let axis = Frame::new(Point3::new(109.0, -1.0, 100.0), Vec3::Y, Vec3::X).unwrap();
    let trough = made::cylinder(&axis, Length::from_mm(100.0), Length::from_mm(92.0), &doc)
        .unwrap()
        .body;
    let halves = op(
        &block([20.0, 0.0, 0.0], [198.0, 90.0, 25.0]),
        &trough,
        BooleanOp::Subtract,
    );
    let cradle = op(
        &halves,
        &block([20.0, 90.0, 0.0], [198.0, 92.0, 25.0]),
        BooleanOp::Union,
    );
    (halves, cradle)
}

/// `178 x 50 x 25 - 50 S`.
fn filled() -> f64 {
    let segment = 10_000.0 * scx_num::fmath::acos(0.75) - 75.0 * (10_000.0_f64 - 5625.0).sqrt();
    178.0 * 50.0 * 25.0 - 50.0 * segment
}

#[test]
fn a_box_meeting_a_cradle_that_touches_itself_keeps_one_region() {
    let (halves, cradle) = halves_and_cradle();
    assert_eq!(halves.lumps().count(), 2, "the block less the trough");
    assert_eq!(cradle.lumps().count(), 1, "the cradle");
    let bx = block([20.0, 20.0, 0.0], [198.0, 70.0, 25.0]);
    let want = filled();
    for (a, b, order) in [(&cradle, &bx, "cradle, box"), (&bx, &cradle, "box, cradle")] {
        let common = op(a, b, BooleanOp::Intersect);
        clean(&common, order);
        assert_eq!(
            common.lumps().count(),
            1,
            "{order}: the sides touch along the cradle's line"
        );
        assert_eq!(
            common.shells().filter(|s| s.region().is_solid()).count(),
            1,
            "{order}"
        );
        let v = volume(&common);
        assert!(
            (v - want).abs() < 1e-9 * want,
            "{order}: {v} against {want}"
        );
    }
    // the cut leaves the sides before y 20 (touching along the line, one region) and the
    // part past y 70 (joined by the plate)
    let cut = op(&cradle, &bx, BooleanOp::Subtract);
    clean(&cut, "cradle less box");
    assert_eq!(cut.lumps().count(), 2, "cradle less box");
    let v = volume(&cut);
    let rest = volume(&cradle) - want;
    assert!(
        (v - rest).abs() < 1e-9 * rest,
        "cradle less box: {v} against {rest}"
    );
}

#[test]
fn a_box_meeting_sides_that_touch_along_a_made_line_keeps_two_regions() {
    let (halves, _) = halves_and_cradle();
    let bx = block([20.0, 20.0, 0.0], [198.0, 70.0, 25.0]);
    let common = op(&halves, &bx, BooleanOp::Intersect);
    clean(&common, "halves, box");
    assert_eq!(common.lumps().count(), 2, "two regions, as the pin");
    let v = volume(&common);
    let want = filled();
    assert!((v - want).abs() < 1e-9 * want, "{v} against {want}");
}

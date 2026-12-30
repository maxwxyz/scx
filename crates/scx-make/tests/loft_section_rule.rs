// Written for solidcorex. Apache-2.0.
//! A loft depends on its sections' curves, not on how they are drawn (issue 1497): where a circle
//! starts and where it is cut change nothing, and [`SectionRule::Drawn`] makes the loft of before.

#![allow(clippy::unwrap_used)]

use core::f64::consts::PI;

use scx_brep::op::{PlainCx, Scratch};
use scx_brep::{Brep, Document};
use scx_curve::{Circle, Curve};
use scx_make::PatchSide;
use scx_make::loft::{
    Loft, Section, SectionRule, loft, loft_capped, loft_capped_with_rule, loft_uncapped,
};
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::extent1d::Extent1d;
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::Segment;

/// The volume through circles of radius 20, 40 and 41 at heights 0, 1 and 2, spaced by height: the
/// radius is the parabola `20 + 59 t - 38 t^2` through them at `t` 0, 1/2 and 1, and
/// `2 pi` times the integral of its square over `[0, 1]` is this times `pi`.
const BY_HEIGHT: f64 = 2.0 * (400.0 + 1180.0 + 1961.0 / 3.0 - 1121.0 + 1444.0 / 5.0);

fn volume_of(body: &Brep) -> f64 {
    let accuracy = RelAccuracy::new(1e-11).unwrap();
    let mut budget = Budget::unlimited();
    let v = volume(
        body,
        accuracy,
        &mut Scratch::new(),
        &mut budget,
        &Stop::new(),
    );
    v.unwrap().value
}

fn level(z: f64) -> Frame {
    Frame::new(Point3::new(0.0, 0.0, z), Vec3::Z, Vec3::X).unwrap()
}

/// The circle of radius `r` about the origin as arcs from each of `cuts` (degrees) to the next, or
/// whole from the only one.
fn circle(r: f64, cuts: &[f64]) -> Vec<Segment> {
    let c = Point2::ORIGIN;
    let way = |d: f64| {
        let (s, c) = fmath::sin_cos(d.to_radians());
        Vec2::new(c, s)
    };
    if let [from] = cuts {
        let from = way(*from).normalized().unwrap();
        return vec![Segment::circle_from(c, r, from, Sense::Forward)];
    }
    let next = cuts.iter().cycle().skip(1);
    cuts.iter()
        .zip(next)
        .map(|(&a, &b)| Segment::arc(c, c + way(a) * r, c + way(b) * r, Sense::Forward))
        .collect()
}

/// The three circles of the issue, each cut at its own angles.
fn three(cuts: [&[f64]; 3]) -> [Section; 3] {
    let [a, b, c] = cuts;
    [(20.0, 0.0, a), (40.0, 1.0, b), (41.0, 2.0, c)]
        .map(|(r, z, cuts)| Section::new(level(z), circle(r, cuts)))
}

fn lofted(sections: &[Section], how: &Loft) -> Brep {
    let doc = Document::default();
    loft(sections, how, &mut PlainCx::new().cx(&doc))
        .unwrap()
        .body
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want, "{got} is not {want}");
}

/// Where a circle starts turned the choice between the heights and the chord lengths: 12339.647
/// started at 37 or 45 degrees, 8805.675 at 0, 30 or 60.
#[test]
fn three_circles_make_one_loft_wherever_they_start() {
    for start in [0.0, 1.0, 22.5, 37.0, 45.0, 60.0, 90.0, 135.0, 217.0] {
        let first = three([&[start], &[0.0], &[0.0]]);
        near(volume_of(&lofted(&first, &Loft::new())), PI * BY_HEIGHT);
        let last = three([&[0.0], &[45.0], &[start]]);
        near(volume_of(&lofted(&last, &Loft::new())), PI * BY_HEIGHT);
    }
}

/// The same through the circles' walls alone and through the sections given curve by curve.
#[test]
fn every_loft_of_three_circles_is_the_one_through_their_curves() {
    let doc = Document::default();
    for start in [0.0, 13.0, 45.0] {
        let sections = three([&[start], &[0.0], &[0.0]]);
        let sheet = loft_uncapped(&sections, &Loft::new(), &mut PlainCx::new().cx(&doc)).unwrap();
        let solid = lofted(&sections, &Loft::new());
        let area = |b: &Brep| {
            let accuracy = RelAccuracy::new(1e-10).unwrap();
            let mut budget = Budget::unlimited();
            scx_mass::area(b, accuracy, &mut Scratch::new(), &mut budget, &Stop::new())
                .unwrap()
                .value
        };
        let caps = PI * (20.0 * 20.0 + 41.0 * 41.0);
        near(area(&sheet.body), area(&solid) - caps);
        let given = curve_by_curve(&[start, start + 360.0]);
        let capped = loft_capped(&given, 3, &mut PlainCx::new().cx(&doc)).unwrap();
        near(volume_of(&capped.body), PI * BY_HEIGHT);
    }
}

/// The issue's circles as `loft_capped` takes them, cut at `at` (degrees), its first and last one
/// turn apart.
fn curve_by_curve(at: &[f64]) -> Vec<Vec<PatchSide>> {
    [(20.0, 0.0), (40.0, 1.0), (41.0, 2.0)]
        .map(|(r, z)| {
            let circle = Circle::new(level(z), Length::from_mm(r), Sense::Forward).unwrap();
            at.windows(2)
                .map(|w| {
                    let turn = Extent1d::new(w[0].to_radians(), w[1].to_radians()).unwrap();
                    PatchSide::new(Curve::Circle(circle), turn)
                })
                .collect()
        })
        .to_vec()
}

/// A loft saved before the rule keeps its shape: by [`SectionRule::Drawn`] the circles drawn from 45
/// degrees are spaced by their chord lengths still.
#[test]
fn the_rule_of_before_gives_the_lofts_of_before() {
    let doc = Document::default();
    let drawn = Loft::new().with_section_rule(SectionRule::Drawn);
    let from = |start: f64| volume_of(&lofted(&three([&[start], &[0.0], &[0.0]]), &drawn));
    near(from(0.0), PI * BY_HEIGHT);
    near(from(45.0), 12_339.647_425_0);
    let given = curve_by_curve(&[45.0, 405.0]);
    let cx = &mut PlainCx::new();
    let made = loft_capped_with_rule(&given, 3, SectionRule::Drawn, &mut cx.cx(&doc)).unwrap();
    near(volume_of(&made.body), 12_555.794_013);
}

/// Curve by curve, a circle's quarters end at exact quarters of it wherever it starts: off by a
/// rounding in one section and not in the next, they left a sliver wall, and the loft was refused
/// at 186 of the 360 whole degrees.
#[test]
fn circles_given_curve_by_curve_may_start_anywhere() {
    let doc = Document::default();
    for start in [24.0, 33.0, 80.0, 102.0, 135.0, 217.0, 359.0] {
        let whole = curve_by_curve(&[start, start + 360.0]);
        let halves = curve_by_curve(&[start, start + 180.0, start + 360.0]);
        for given in [whole, halves] {
            let made = loft_capped(&given, 3, &mut PlainCx::new().cx(&doc)).unwrap();
            near(volume_of(&made.body), PI * BY_HEIGHT);
        }
    }
}

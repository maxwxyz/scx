// Written for solidcorex. Apache-2.0.
//! A loft depends on its sections' curves, not on how they are drawn (issue 1497): where a circle
//! starts and where it is cut change nothing, and [`SectionRule::Drawn`] makes the loft of before.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use core::f64::consts::PI;

use scx_brep::op::{PlainCx, Scratch};
use scx_brep::{Brep, Document};
use scx_curve::{Circle, Curve};
use scx_make::PatchSide;
use scx_make::loft::{
    Loft, LoftEnd, LoftError, LoftFaces, LoftRefusal, Section, SectionPoint, SectionRule, loft,
    loft_capped, loft_capped_with_rule, loft_to_point, loft_uncapped, matched_sections,
};
use scx_make::{Made, MakeError};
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

/// The side of a square of side 20 that starts at corner `k`: an arc 2 deep into it at its middle,
/// cut at `cuts`, shares of its sweep.
fn bent_side(k: u32, cuts: &[f64]) -> Vec<Segment> {
    // Chord 20, depth 2: radius (10^2 + 2^2) / 4 about a point as far past the side.
    let r = 26.0_f64;
    let half = fmath::asin(10.0 / r);
    let turn = |p: Vec2| (0..k).fold(p, |p, _| Vec2::new(-p.y, p.x));
    let c = turn(Vec2::new(0.0, -10.0 - 24.0));
    let at = |share: f64| {
        let (s, c1) = fmath::sin_cos(half * (2.0 * share - 1.0));
        Point2::ORIGIN + c + turn(Vec2::new(r * s, r * c1))
    };
    let ends: Vec<f64> = [0.0].iter().chain(cuts).chain(&[1.0]).copied().collect();
    let centre = Point2::ORIGIN + c;
    ends.windows(2)
        .map(|w| Segment::arc(centre, at(w[0]), at(w[1]), Sense::Reversed))
        .collect()
}

/// The square of [`bent_side`]s, started at its segment `start`.
fn bent_square(cuts: &[f64], start: usize) -> Section {
    let mut all: Vec<Segment> = (0..4).flat_map(|k| bent_side(k, cuts)).collect();
    all.rotate_left(start);
    Section::new(level(0.0), all)
}

/// The ruled skin of [`bent_square`]'s whole arcs to the circle of radius 5 at height 20,
/// integrated apart from the kernel (docs/12, `loft-changes-at-a-smooth-split`).
const BENT: f64 = 3_539.690_247_847;

fn made(sections: &[Section], how: &Loft) -> Result<Made<LoftFaces>, MakeError> {
    loft(sections, how, &mut PlainCx::new().cx(&Document::default()))
}

/// However an arc is cut, and wherever in it the section starts, the loft is the one of the whole
/// arcs. Each part keeps a face of its own, and the faces name the segments as given.
#[test]
fn arcs_drawn_in_parts_loft_as_the_whole_ones() {
    let top = || Section::new(level(20.0), circle(5.0, &[0.0]));
    for (cuts, start) in [
        (&[][..], 0),
        (&[0.5], 0),
        (&[0.5], 1),
        (&[0.3], 1),
        (&[0.2, 0.7], 0),
        (&[0.2, 0.7], 2),
    ] {
        let m = made(&[bent_square(cuts, start), top()], &Loft::new()).unwrap();
        near(volume_of(&m.body), BENT);
        let count = 4 * (cuts.len() + 1);
        assert_eq!(m.faces.walls.len(), count, "{cuts:?}");
        let mut own: Vec<usize> = m.faces.sources[0].concat();
        assert!(m.faces.sources[0].iter().all(|s| s.len() == 1));
        own.sort_unstable();
        assert_eq!(own, (0..count).collect::<Vec<_>>(), "{cuts:?} {start}");
        assert_eq!(m.faces.sources[1], vec![vec![0]; count]);
    }
    let drawn = Loft::new().with_section_rule(SectionRule::Drawn);
    let split = made(&[bent_square(&[0.5], 0), top()], &drawn).unwrap();
    near(volume_of(&split.body), 3_548.631_142);
}

/// Circles spaced by chord length, which the cuts moved before: as whole ones, for any cut of any.
/// A face ends at each cut.
#[test]
fn cut_circles_loft_as_whole_ones() {
    let rs = [(20.0, 0.0), (24.0, 10.0), (21.0, 25.0)];
    let sections = |cuts: [&[f64]; 3]| {
        let mut cuts = cuts.into_iter();
        rs.map(|(r, z)| Section::new(level(z), circle(r, cuts.next().unwrap())))
    };
    let whole = made(&sections([&[0.0], &[0.0], &[0.0]]), &Loft::new()).unwrap();
    let whole = volume_of(&whole.body);
    let (none, halves, uneven): (&[f64], &[f64], &[f64]) =
        (&[0.0], &[45.0, 225.0], &[10.0, 50.0, 200.0]);
    for (cuts, walls) in [
        ([halves, none, none], 2),
        ([halves, halves, halves], 2),
        ([uneven, none, none], 3),
        ([uneven, uneven, uneven], 3),
        // The first circle starts at 0, where its seam stays an edge.
        ([none, halves, none], 3),
        ([none, none, uneven], 4),
        ([halves, uneven, none], 5),
    ] {
        let m = made(&sections(cuts), &Loft::new()).unwrap();
        near(volume_of(&m.body), whole);
        assert_eq!(m.faces.walls.len(), walls, "{cuts:?}");
        for (k, (own, cuts)) in m.faces.sources.iter().zip(cuts).enumerate() {
            let mut named: Vec<usize> = own.concat();
            named.sort_unstable();
            named.dedup();
            assert_eq!(named, (0..cuts.len()).collect::<Vec<_>>(), "section {k}");
            assert!(own.iter().all(|f| f.len() == 1), "section {k}: {own:?}");
        }
    }
}

/// A connector on a part of an arc is at the same place of the whole one.
#[test]
fn a_connector_on_a_part_of_an_arc_stays_where_it_is() {
    let on = |segment: usize, fraction: f64| SectionPoint { segment, fraction };
    let top = || Section::new(level(20.0), circle(5.0, &[0.0]));
    let with = |cuts: &[f64], at: SectionPoint| {
        let how = Loft::new().with_connectors(vec![vec![at, on(0, 0.7)]]);
        volume_of(&made(&[bent_square(cuts, 0), top()], &how).unwrap().body)
    };
    let whole = with(&[], on(0, 0.65));
    assert!((whole - BENT).abs() > 1.0, "the connector moves the loft");
    near(with(&[0.5], on(1, 0.3)), whole);
    near(with(&[0.2, 0.7], on(1, 0.9)), whole);
    near(with(&[0.65], on(0, 1.0)), whole);
    near(with(&[0.65], on(1, 0.0)), whole);
}

/// Arcs of two circles stay two, smooth as they meet: an oval of four arcs is the loft of before.
#[test]
fn arcs_of_different_circles_stay_apart() {
    // Ends of radius 5 about (+-15, 0) and sides of radius 25 about (0, -+15): 15^2 + 15^2 is not
    // 20^2, so the sides are centred where the circles touch, 20 from each end's centre.
    let h = 175.0_f64.sqrt();
    let oval = |r: f64, z: f64| {
        let ends = [Point2::new(15.0, 0.0), Point2::new(-15.0, 0.0)];
        let sides = [Point2::new(0.0, -h), Point2::new(0.0, h)];
        let touch = |e: Point2, s: Point2| e + (e - s) * (r / 20.0);
        let [e, w] = ends;
        let [below, above] = sides;
        let [ne, nw, sw, se] = [
            touch(e, below),
            touch(w, below),
            touch(w, above),
            touch(e, above),
        ];
        Section::new(
            level(z),
            vec![
                Segment::arc(e, se, ne, Sense::Forward),
                Segment::arc(below, ne, nw, Sense::Forward),
                Segment::arc(w, nw, sw, Sense::Forward),
                Segment::arc(above, sw, se, Sense::Forward),
            ],
        )
    };
    let sections = [oval(5.0, 0.0), oval(3.0, 12.0)];
    let new = made(&sections, &Loft::new()).unwrap();
    let old = made(
        &sections,
        &Loft::new().with_section_rule(SectionRule::Drawn),
    );
    let old = old.unwrap();
    assert_eq!(
        volume_of(&new.body).to_bits(),
        volume_of(&old.body).to_bits()
    );
    assert_eq!(new.faces, old.faces);
}

/// To a point, the arcs of a circle and of half an ellipse may be cut anywhere: the volume is a
/// third of the section's area times the height.
#[test]
fn sections_in_parts_loft_to_a_point_as_whole_ones() {
    let doc = Document::default();
    let apex = Point3::new(0.0, 0.0, 9.0);
    let half_ellipse = |cuts: &[f64]| {
        let at = |t: f64| {
            let (s, c) = fmath::sin_cos(PI * t);
            Point2::new(6.0 * c, 4.0 * s)
        };
        let ends: Vec<f64> = [0.0].iter().chain(cuts).chain(&[1.0]).copied().collect();
        let major = Vec2::new(6.0, 0.0);
        let mut out: Vec<Segment> = ends
            .windows(2)
            .map(|w| {
                let ends = [at(w[0]), at(w[1])];
                Segment::ellipse(Point2::ORIGIN, major, 4.0 / 6.0, ends, Sense::Forward)
            })
            .collect();
        out.push(Segment::line(at(1.0), at(0.0)));
        out
    };
    for (of, walls, area) in [
        (circle(5.0, &[30.0, 100.0, 290.0]), 3, PI * 25.0),
        (half_ellipse(&[]), 2, PI * 12.0),
        (half_ellipse(&[0.35]), 3, PI * 12.0),
    ] {
        let of = Section::new(level(0.0), of);
        let m = loft_to_point(&[of], apex, LoftEnd::Free, &mut PlainCx::new().cx(&doc)).unwrap();
        near(volume_of(&m.body), 3.0 * area);
        assert_eq!(m.faces.walls.len(), walls);
        let own = &m.faces.sources[0];
        assert_eq!(own.concat(), (0..walls).collect::<Vec<_>>());
    }
}

/// The match gives the whole arcs, each with the segments it was drawn in.
#[test]
fn matched_sections_run_along_whole_arcs() {
    let sections = [
        bent_square(&[0.3], 0),
        Section::new(level(20.0), circle(5.0, &[0.0])),
    ];
    let doc = Document::default();
    let of = |how: &Loft| {
        let m = matched_sections(&sections, how, &[], &mut PlainCx::new().cx(&doc)).unwrap();
        m[0].sources.clone()
    };
    let whole = vec![vec![0, 1], vec![2, 3], vec![4, 5], vec![6, 7]];
    assert_eq!(of(&Loft::new()), whole);
    let drawn = of(&Loft::new().with_section_rule(SectionRule::Drawn));
    assert_eq!(drawn, (0..8).map(|i| vec![i]).collect::<Vec<_>>());
}

/// What is wrong with a section names its segment as given, past arcs drawn in parts.
#[test]
fn a_gap_past_an_arc_in_parts_is_named_as_given() {
    let mut open = bent_square(&[0.5], 0);
    let Some(Segment::Arc { start, .. }) = open.segments.get_mut(6) else {
        panic!("no arc");
    };
    start.y += 1.0;
    let sections = [open, Section::new(level(20.0), circle(5.0, &[0.0]))];
    let refused = made(&sections, &Loft::new());
    assert!(
        matches!(
            refused,
            Err(MakeError::Loft(LoftError::Refused(LoftRefusal::Open {
                section: 0,
                segment: 5
            })))
        ),
        "{refused:?}"
    );
}

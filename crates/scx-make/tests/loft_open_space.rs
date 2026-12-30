// Written for solidcorex. Apache-2.0.
//! Sheets lofted through open sections in planes and in space together (`KC-20`, SolidCraft's
//! `open_space_sections`): planar sections matched as [`loft_open`] matches them, sections in
//! space halved at their parameter and turned to run as the one before, each sheet held to the
//! sheet [`loft_sheet`] makes through the sections so matched.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use scx_brep::op::{PlainCx, Scratch};
use scx_brep::{Brep, Document, EdgeShape};
use scx_check::{Class, Scope};
use scx_curve::{Curve, Line};
use scx_make::loft::{
    LoftError, LoftRefusal, LoftSheet, OpenSection, Section, SectionCurve, SpaceSection, loft_open,
    loft_open_space, loft_sheet,
};
use scx_make::{Made, MakeError, PatchSide};
use scx_mass::{RelAccuracy, area};
use scx_num::budget::{Budget, Stop};
use scx_num::extent1d::Extent1d;
use scx_num::frame::Frame;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{KnotVector, NurbsCurve};
use scx_planar::Segment;
use scx_surface::Surface;

type P = [f64; 3];

fn line(a: P, b: P) -> PatchSide {
    let (a, b) = (Point3::from_array(a), Point3::from_array(b));
    PatchSide::new(
        Curve::Line(Line::new(a, b - a).unwrap()),
        Extent1d::new(0.0, 1.0).unwrap(),
    )
}

/// The lines through the points, one curve from each to the next.
fn open(at: &[P]) -> Vec<PatchSide> {
    at.windows(2).map(|w| line(w[0], w[1])).collect()
}

fn space(at: &[P]) -> OpenSection {
    OpenSection::Space(SpaceSection::new(open(at)))
}

/// The section through `points` in the plane `z`, one segment from each to the next.
fn level(z: f64, points: &[[f64; 2]]) -> Section {
    let frame = Frame::new(Point3::new(0.0, 0.0, z), Vec3::Z, Vec3::X).unwrap();
    let at = |p: [f64; 2]| Point2::new(p[0], p[1]);
    let sides = points.windows(2).map(|w| Segment::line(at(w[0]), at(w[1])));
    Section::new(frame, sides.collect())
}

fn cx_doc() -> Document {
    Document::default()
}

#[track_caller]
fn made(sections: &[OpenSection]) -> Made<LoftSheet> {
    let m = loft_open_space(sections, &mut PlainCx::new().cx(&cx_doc())).unwrap();
    clean(&m.body);
    m
}

#[track_caller]
fn skinned(sections: &[Vec<PatchSide>], degree: usize) -> Made<LoftSheet> {
    let free = [scx_make::loft::Leave::default(); 2];
    let m = loft_sheet(sections, degree, free, &mut PlainCx::new().cx(&cx_doc())).unwrap();
    clean(&m.body);
    m
}

#[track_caller]
fn clean(b: &Brep) {
    let found = scx_check::check(b, &mut PlainCx::new().cx(&cx_doc()), Scope::Full).unwrap();
    assert!(found.is_clean(), "{found:?}");
    assert_eq!(found.class, Class::Sheet);
}

fn refused(sections: &[OpenSection]) -> LoftRefusal {
    match loft_open_space(sections, &mut PlainCx::new().cx(&cx_doc())) {
        Err(MakeError::Loft(LoftError::Refused(r))) => r,
        other => panic!("not refused: {other:?}"),
    }
}

/// Faces, edges that bound something and vertices, and the free edges.
fn counts(b: &Brep) -> ([usize; 3], usize) {
    let edges = b
        .edges()
        .filter(|e| !matches!(e.shape(), EdgeShape::Collapsed));
    let free = edges.clone().filter(|e| e.uses().len() == 1).count();
    ([b.faces().len(), edges.count(), b.vertices().len()], free)
}

fn area_of(b: &Brep) -> f64 {
    area(
        b,
        RelAccuracy::new(1e-11).unwrap(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

#[track_caller]
fn near(got: f64, want: f64, rel: f64) {
    assert!((got - want).abs() <= rel * want, "{got} vs {want}");
}

fn sources(m: &Made<LoftSheet>) -> Vec<Vec<(usize, usize)>> {
    let faces = m.faces.faces.iter();
    faces
        .map(|f| f.sources.iter().map(|s| (s.section, s.curve)).collect())
        .collect()
}

/// Planar sections only are matched exactly as `loft_open` matches them: the same sheet, faces
/// and sources (its tests `matched_open_sections_are_the_sheet_through_them` and
/// `open_sections_with_fewer_segments_are_halved`).
#[test]
fn planar_sections_only_are_loft_open() {
    let cases = [
        vec![
            level(0.0, &[[0.0, 0.0], [5.0, 0.0], [10.0, 0.0]]),
            level(5.0, &[[0.0, 1.0], [5.0, 6.0], [10.0, 3.0]]),
            level(10.0, &[[0.0, 0.0], [5.0, 2.0], [10.0, 0.0]]),
        ],
        vec![
            level(0.0, &[[0.0, 0.0], [10.0, 0.0]]),
            level(12.0, &[[0.0, 0.0], [5.0, 5.0], [10.0, 0.0]]),
        ],
        // The second runs against the first and is turned.
        vec![
            level(0.0, &[[0.0, 0.0], [4.0, 0.0], [10.0, 0.0]]),
            level(12.0, &[[10.0, 0.0], [0.0, 3.0]]),
        ],
    ];
    for sections in cases {
        let given: Vec<OpenSection> = sections.iter().cloned().map(OpenSection::Flat).collect();
        let m = made(&given);
        let want = loft_open(&sections, &[], &mut PlainCx::new().cx(&cx_doc())).unwrap();
        assert_eq!(counts(&m.body), counts(&want.body));
        assert_eq!(m.faces.faces.len(), want.faces.faces.len());
        for (a, b) in m.faces.faces.iter().zip(&want.faces.faces) {
            assert_eq!(a.sources, b.sources);
        }
        assert_eq!(area_of(&m.body), area_of(&want.body));
    }
    let m = made(&[
        OpenSection::Flat(level(0.0, &[[0.0, 0.0], [5.0, 0.0], [10.0, 0.0]])),
        OpenSection::Flat(level(5.0, &[[0.0, 1.0], [5.0, 6.0], [10.0, 3.0]])),
        OpenSection::Flat(level(10.0, &[[0.0, 0.0], [5.0, 2.0], [10.0, 0.0]])),
    ]);
    near(area_of(&m.body), 144.9825342005579, 1e-9);
}

/// A planar line and a section in space of two lines: the line is cut in half by length, and the
/// sheet is the ruled one through the halves and the lines in space.
#[test]
fn a_planar_section_with_fewer_pieces_is_halved_against_one_in_space() {
    let bent = [[0.0, 0.0, 12.0], [5.0, 5.0, 14.0], [10.0, 0.0, 12.0]];
    let m = made(&[
        OpenSection::Flat(level(0.0, &[[0.0, 0.0], [10.0, 0.0]])),
        space(&bent),
    ]);
    let want = skinned(
        &[
            open(&[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0]]),
            open(&bent),
        ],
        1,
    );
    assert_eq!(counts(&m.body), ([2, 7, 6], 6));
    assert_eq!(sources(&m), [vec![(0, 0), (1, 0)], vec![(0, 0), (1, 1)]]);
    near(area_of(&m.body), area_of(&want.body), 1e-12);
    // The half point is a vertex of the sheet.
    let half = Point3::new(5.0, 0.0, 0.0);
    assert!(m.body.vertices().any(|v| v.point().distance(half) < 1e-12));
}

/// A section in space with fewer pieces has its longest cut at the middle of its parameter (the
/// last of equal ones first), and one that runs against the section before it is turned: its
/// pieces keep their given numbers.
#[test]
fn a_section_in_space_is_halved_and_turned() {
    let flat = OpenSection::Flat(level(
        0.0,
        &[[0.0, 0.0], [3.0, 1.0], [6.0, 0.0], [10.0, 0.0]],
    ));
    // Two lines in space: the second the longer, so it is halved; given from x = 10 back to 0.
    let back = [[10.0, 0.0, 9.0], [6.0, 2.0, 10.0], [0.0, 0.0, 8.0]];
    let m = made(&[flat, space(&back)]);
    let want = skinned(
        &[
            open(&[
                [0.0, 0.0, 0.0],
                [3.0, 1.0, 0.0],
                [6.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
            ]),
            open(&[
                [0.0, 0.0, 8.0],
                [3.0, 1.0, 9.0],
                [6.0, 2.0, 10.0],
                [10.0, 0.0, 9.0],
            ]),
        ],
        1,
    );
    assert_eq!(counts(&m.body).0[0], 3);
    assert_eq!(
        sources(&m),
        [
            vec![(0, 0), (1, 1)],
            vec![(0, 1), (1, 1)],
            vec![(0, 2), (1, 0)]
        ]
    );
    near(area_of(&m.body), area_of(&want.body), 1e-12);
}

/// Where a section knows its curves, the spans of one drawn curve in space are one wall against a
/// planar section's one segment.
#[test]
fn the_spans_of_one_curve_in_space_are_one_wall() {
    let knots = KnotVector::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]).unwrap();
    let pts = vec![
        [0.0, 0.0, 10.0],
        [3.0, 4.0, 12.0],
        [7.0, -4.0, 12.0],
        [10.0, 0.0, 10.0],
    ];
    let c = NurbsCurve::new(knots, pts, None).unwrap();
    let (a, b) = c.split(0.4).unwrap();
    let side = |c: NurbsCurve<3>| {
        let d = c.domain();
        PatchSide::new(
            Curve::Nurbs(c.into()),
            Extent1d::new(d.min(), d.max()).unwrap(),
        )
    };
    let curved =
        OpenSection::Space(SpaceSection::new(vec![side(a), side(b)]).with_joins(vec![false, true]));
    let flat = OpenSection::Flat(level(0.0, &[[0.0, 0.0], [10.0, 0.0]]).with_joins(vec![false]));
    let m = made(&[flat, curved]);
    assert_eq!(counts(&m.body), ([1, 4, 4], 4));
    assert_eq!(sources(&m), [vec![(0, 0), (1, 0), (1, 1)]]);
    let one = m.faces.faces[0].sources[2];
    assert_eq!(
        one,
        SectionCurve {
            section: 1,
            curve: 1
        }
    );
    // Without the joins, the line is halved against the two spans: two faces.
    let curved = OpenSection::Space(SpaceSection::new(vec![
        side(c.split(0.4).unwrap().0),
        side(c.split(0.4).unwrap().1),
    ]));
    let m = made(&[
        OpenSection::Flat(level(0.0, &[[0.0, 0.0], [10.0, 0.0]])),
        curved,
    ]);
    assert_eq!(counts(&m.body).0[0], 2);
}

/// Fewer than two sections, a section in space with no curves, and a closed one are refused by
/// name, as the application refuses a closed section.
#[test]
fn closed_empty_or_lone_sections_are_refused() {
    let flat = OpenSection::Flat(level(0.0, &[[0.0, 0.0], [10.0, 0.0]]));
    assert_eq!(
        refused(core::slice::from_ref(&flat)),
        LoftRefusal::TooFewSections { count: 1 }
    );
    assert_eq!(
        refused(&[
            flat.clone(),
            OpenSection::Space(SpaceSection::new(Vec::new()))
        ]),
        LoftRefusal::Count {
            section: 1,
            count: 0
        }
    );
    let ring = space(&[
        [0.0, 0.0, 5.0],
        [10.0, 0.0, 5.0],
        [5.0, 5.0, 6.0],
        [0.0, 0.0, 5.0],
    ]);
    assert_eq!(
        refused(&[flat.clone(), ring]),
        LoftRefusal::SectionClosed { section: 1 }
    );
    let gap = OpenSection::Space(SpaceSection::new(vec![
        line([0.0, 0.0, 5.0], [5.0, 0.0, 5.0]),
        line([5.0, 1.0, 5.0], [10.0, 0.0, 5.0]),
    ]));
    assert_eq!(
        refused(&[flat, gap]),
        LoftRefusal::Gap {
            section: 1,
            curve: 0
        }
    );
}

/// A curve of a section in space that is one point within the resolution is left out (PF5494,
/// SolidCraft's Surface Loft test `..._without_rails_follows_them_exactly`, "Stepped"): a line
/// in y = 100 along x from 0 to 10, a piece 1e-6 long rising at x = 10, and a line falling back
/// to z = 0 at x = 20, lofted to the line 30 higher drawn the other way. The piece's ends are
/// one place at the resolution (1e-5), so the section runs on from the first line to the last
/// as two lines meeting within it do, and the loft is the one through those two lines: flat
/// walls in y = 100, one plane, of the 20 · 30 rectangle less at most what the fall leaves
/// under it (the triangle 10 · 1e-6 / 2, the pin's 599.999995; the fall's start is one place
/// with the first line's end, so scx's wall is the whole rectangle, 600, within 5e-6 of it).
/// Before, the piece was refused as degenerate (the pin skins it as a strip of its own,
/// narrower than the resolution).
#[test]
fn a_curve_in_space_that_is_one_point_within_the_resolution_is_left_out() {
    let step = [
        [0.0, 100.0, 0.0],
        [10.0, 100.0, 0.0],
        [10.0, 100.0, 1e-6],
        [20.0, 100.0, 0.0],
    ];
    let back = [[20.0, 100.0, 30.0], [0.0, 100.0, 30.0]];
    let m = made(&[space(&step), space(&back)]);
    // The walls run on into each other: one face, a plane in y = 100; the piece (curve 1)
    // is the source of none.
    assert_eq!(counts(&m.body).0[0], 1);
    for f in m.body.faces() {
        let Surface::Plane(p) = f.surface() else {
            panic!("not a plane: {:?}", f.surface());
        };
        let n: Vec3 = *p.frame().z();
        assert!(n.y.abs() > 1.0 - 1e-12, "{n:?}");
        assert!((p.frame().origin().y - 100.0).abs() < 1e-9);
    }
    let named: Vec<(usize, usize)> = sources(&m).concat();
    assert!(
        named.contains(&(0, 0)) && named.contains(&(0, 2)),
        "{named:?}"
    );
    assert!(!named.contains(&(0, 1)), "{named:?}");
    // The same sheet as the section given without the piece: the lines meet within 1e-6.
    let without = OpenSection::Space(SpaceSection::new(vec![
        line(step[0], step[1]),
        line(step[2], step[3]),
    ]));
    let want = made(&[without, space(&back)]);
    near(area_of(&m.body), area_of(&want.body), 1e-12);
    // The rectangle 20 · 30 less at most the triangle under the fall, 10 · 1e-6 / 2.
    let a = area_of(&m.body);
    assert!(
        (600.0 - 5e-6 * (1.0 + 1e-6)..=600.0 * (1.0 + 1e-12)).contains(&a),
        "{a}"
    );

    // Every curve one point, the section not: nothing is left to loft.
    let dust = OpenSection::Space(SpaceSection::new(
        (0..4)
            .map(|i| {
                let x = f64::from(i) * 8e-6;
                line([x, 0.0, 5.0], [x + 8e-6, 0.0, 5.0])
            })
            .collect(),
    ));
    let flat = OpenSection::Flat(level(0.0, &[[0.0, 0.0], [10.0, 0.0]]));
    assert_eq!(
        refused(&[flat, dust]),
        LoftRefusal::Degenerate {
            section: 1,
            segment: 0
        }
    );
}

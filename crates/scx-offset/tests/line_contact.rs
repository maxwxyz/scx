// Written for solidcorex. Apache-2.0.
//! A plane cut that stops exactly at a hole's edge or along its wall (row PF8542): the material
//! ends in two sharp edges that meet along a line. Joined elsewhere, each gets an edge of its own,
//! recorded and warned; where the line alone holds the two parts, it stays.

#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic
)]

use scx_boolean::{BooleanOp, NoItems, boolean, uncontacted};
use scx_brep::op::{Cx, Done, NoTrace, Removal, Scratch, Settings, WarningKind};
use scx_brep::{Brep, Document};
use scx_check::Scope;
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::{Region, Segment};

fn block(lo: [f64; 3], hi: [f64; 3], cx: &mut Cx<'_>) -> Brep {
    let at = Frame::new(Point3::new(0., 0., lo[2]), Vec3::Z, Vec3::X).unwrap();
    let p = [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [hi[0], hi[1]],
        [lo[0], hi[1]],
    ];
    prism(polygon(&p), &at, hi[2] - lo[2], cx)
}

fn prism(outline: Vec<Segment>, at: &Frame, long: f64, cx: &mut Cx<'_>) -> Brep {
    let region = Region::new(outline, vec![], cx.doc.resolution()).unwrap();
    let span = scx_make::Span::new(Length::from_mm(0.), Length::from_mm(long));
    scx_make::extrude(&region, at, span, cx).unwrap().body
}

fn polygon(p: &[[f64; 2]]) -> Vec<Segment> {
    let at = |i: usize| Point2::new(p[i % p.len()][0], p[i % p.len()][1]);
    (0..p.len())
        .map(|i| Segment::line(at(i), at(i + 1)))
        .collect()
}

/// The ellipse of half axes `a` along x and `b`, about the origin.
fn oval(a: f64, b: f64) -> Vec<Segment> {
    let (l, r) = (Point2::new(-a, 0.), Point2::new(a, 0.));
    let arc = |ends| {
        Segment::ellipse(
            Point2::new(0., 0.),
            Vec2::new(a, 0.),
            b / a,
            ends,
            Sense::Forward,
        )
    };
    vec![arc([r, l]), arc([l, r])]
}

fn volume(b: &Brep) -> f64 {
    let to = scx_mass::RelAccuracy::new(1e-11).unwrap();
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    scx_mass::volume(b, to, &mut scratch, &mut Budget::unlimited(), &stop)
        .unwrap()
        .value
}

fn each(ask: impl Fn(Proofs, &mut Cx<'_>)) {
    let doc = Document::default();
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let settings = Settings::new().with_proofs(proofs);
        let (mut scratch, stop) = (Scratch::new(), Stop::new());
        ask(
            proofs,
            &mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace),
        );
    }
}

/// The most faces at one edge, the solids, and the edges' openings recorded and warned, of a body
/// the full check finds nothing in; the same read back from its record.
fn seen(done: &Done<NoItems>, cx: &mut Cx<'_>) -> (usize, usize, bool) {
    let b = &done.body;
    let c = scx_check::check(b, cx, Scope::Full).unwrap();
    assert!(
        c.list.is_empty() && c.undecided.is_empty(),
        "{:?} {:?}",
        c.list,
        c.undecided
    );
    let counts = |b: &Brep| {
        (
            b.edges().map(|e| e.fins().len()).max().unwrap(),
            b.regions().filter(|r| r.is_solid()).count(),
            b.vertices().len(),
        )
    };
    // a caller that takes no line contact is still told of it, opened or not
    assert!(uncontacted(done).is_err());
    let bytes = scx_record::encode(b).unwrap();
    let limits = scx_record::Limits::default();
    let back = scx_record::decode(&bytes, &Document::default(), limits).unwrap();
    assert_eq!(counts(&back), counts(b));
    let kind = WarningKind::FeatureRemoved {
        how: Removal::Opened,
    };
    let opened = done.report.warnings.iter().any(|w| w.kind == kind);
    (counts(b).0, counts(b).1, opened)
}

/// Triangles with a corner at the origin that point along -x.
const TIPS: [[[f64; 2]; 3]; 4] = [
    [[0., 0.], [4., -2.], [4., 2.]],
    [[0., 0.], [4., 0.], [4., 3.]],
    [[0., 0.], [3., 1.], [2., 4.]],
    [[0., 0.], [0.5, -2.], [0.5, 2.]],
];

/// Row `PF8542`: a pocket's side at the tip of a triangular hole, or along the end of an oval
/// one, anywhere the two are one place (to 1e-5): each part gets an edge of its own there, in
/// both orders. The volume by hand: the plate less the pocket and the hole.
#[test]
fn a_pocket_that_ends_at_a_holes_tip_leaves_two_edges() {
    each(|proofs, cx| {
        let stock = block([0., 0., 0.], [30., 20., 5.], cx);
        let at = |x: f64| Frame::new(Point3::new(x, 10., -1.), Vec3::Z, Vec3::X).unwrap();
        let mut cases = Vec::new();
        for p in TIPS {
            let area = 0.5 * (p[1][0] * p[2][1] - p[1][1] * p[2][0]);
            let offs = &[1e-6, 0., -1e-6, -9e-6][..];
            cases.push((prism(polygon(&p), &at(20.), 7., cx), area, offs));
        }
        // short of an oval's end the wall between is refused as thinner than the resolution
        let hole = prism(oval(2.5, 2.), &at(22.5), 7., cx);
        cases.push((hole, 5. * std::f64::consts::PI, &[0.][..]));
        for (i, (tool, area, offs)) in cases.iter().enumerate() {
            let holed = boolean(&stock, tool, BooleanOp::Subtract, cx).unwrap().body;
            for &off in *offs {
                let pocket = block([14., 7., -1.], [20. + off, 13., 6.], cx);
                let pocketed = boolean(&stock, &pocket, BooleanOp::Subtract, cx)
                    .unwrap()
                    .body;
                let truth = 3000. - 30. * (6. + off) - 5. * area;
                for (order, a, b) in [(0, &holed, &pocket), (1, &pocketed, tool)] {
                    let case = format!("{proofs:?} hole {i} off {off:e} order {order}");
                    let done = boolean(a, b, BooleanOp::Subtract, cx).expect(&case);
                    assert_eq!(seen(&done, cx), (2, 1, true), "{case}");
                    let v = volume(&done.body);
                    assert!((v - truth).abs() < 1e-7, "{case}: {v} for {truth}");
                }
            }
        }
    });
}

/// Two posts that meet only along the top of the trough cut under them: the line alone holds
/// them, so it stays one edge, unwarned, in both orders.
#[test]
fn two_posts_joined_only_along_a_line_stay_joined() {
    each(|proofs, cx| {
        let along = Frame::new(Point3::new(0., 9., 0.), -Vec3::Y, Vec3::X).unwrap();
        let wedge = polygon(&[[-3., -1.], [3., -1.], [0., 3.]]);
        let disc = vec![Segment::circle(Point2::new(0., 0.), 2., Sense::Forward)];
        let pi = std::f64::consts::PI;
        for (i, (outline, top, truth)) in [
            (wedge, 3., 234.),
            (disc, 2., 192. - 16. * pi),
            (oval(2., 1.5), 1.5, 144. - 12. * pi),
        ]
        .into_iter()
        .enumerate()
        {
            let tool = prism(outline, &along, 10., cx);
            let whole = block([-6., 0., 0.], [6., 8., 6.], cx);
            let low = block([-6., 0., 0.], [6., 8., top], cx);
            let lid = block([-7., -1., top], [7., 9., 9.], cx);
            let trough = boolean(&whole, &tool, BooleanOp::Subtract, cx)
                .unwrap()
                .body;
            for (order, a, b) in [(0, &trough, &lid), (1, &low, &tool)] {
                let case = format!("{proofs:?} trough {i} order {order}");
                let done = boolean(a, b, BooleanOp::Subtract, cx).expect(&case);
                assert_eq!(seen(&done, cx), (4, 2, false), "{case}");
                let v = volume(&done.body);
                assert!((v - truth).abs() < 1e-9, "{case}: {v} for {truth}");
            }
        }
    });
}

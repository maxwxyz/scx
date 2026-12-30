// Written for solidcorex. Apache-2.0.
//! A round pocket debossed into a cylinder by the exact wrap, its floor chamfered as deep as
//! the pocket (row PF6410, SolidCraft #29753's sleeve before its band is cut).
//!
//! The cylinder has radius 30 and height 2. The pocket is a circle of radius 0.36 about
//! (0, 1), sunk 0.2 with radial walls; its floor's edge gets an equal chamfer of 0.2 with a
//! chord section.
//!
//! Truth: the chamfer's spine lies 0.2 off the wall and 0.2 off the floor, so it is at radius
//! 30, and its foot on the wall is at radius `(30^2 - (0.2 n)^2)^(1/2)`, `n` the wall's normal
//! round the axis there. The foot is on the rim at the pocket's top and bottom (`n = 0`) and
//! `30 - (30^2 - 0.2^2)^(1/2)` = 6.667e-4 under it at its sides (`n = 1`), so the wall keeps a
//! strip that tapers to nothing at the top and the bottom. The pocket's volume,
//! 0.044571833959, and the strip's area, 7.5399166e-4, are integrals of that model (Fourier
//! derivatives round the outline, Gauss-Legendre along the chords; 32 x 8 and 128 x 16 agree
//! to 1e-15). The insert's reach, 9.5e-4 from one span's loose bound, took the strip for
//! nothing and joined the chamfer to the rim: two edges 6.7e-4 off their faces.

#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::f64::consts::PI;

use scx_blend::{BlendAsk, Chamfer, Size, blend};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeShape, Face};
use scx_check::{Class, Scope, Undecided, Why, check};
use scx_mass::{MassSpec, RelAccuracy, face_area, mass};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::{Region, Segment};
use scx_plastic::emboss::{CylinderEmboss, emboss_cylinder};
use scx_surface::Surface;
use scx_surface::blend::Section;
use scx_testkit::bodies::made::cylinder;

const R: f64 = 30.0;
const DEPTH: f64 = 0.2;
const RADIUS: f64 = 0.36;
const HEIGHT: f64 = 2.0;
/// The chamfered pocket's volume (module doc).
const POCKET: f64 = 0.044_571_833_959_194;
/// The area of the wall left under the rim (module doc).
const STRIP: f64 = 7.539_916_6e-4;
/// The same two, by the same integrals, under a chamfer of `SHORT` (the spine at radius
/// `30 - 0.2 + SHORT`): a strip 5e-4 high at the top and the bottom, 1.163e-3 at the sides.
const SHORT: f64 = 0.1995;
const POCKET_SHORT: f64 = 0.044_733_587_063_911;
const STRIP_SHORT: f64 = 1.881_210_642_366e-3;

fn doc() -> Document {
    Document::default()
}

fn frame(o: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
    Frame::new(
        Point3::new(o[0], o[1], o[2]),
        Vec3::new(z[0], z[1], z[2]),
        Vec3::new(x[0], x[1], x[2]),
    )
    .unwrap()
}

fn with_cx<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let d = doc();
    let settings = Settings::default();
    let mut scratch = Scratch::new();
    let stop = Stop::new();
    let mut cx = Cx::new(&d, &settings, &mut scratch, &stop, &NoTrace);
    f(&mut cx)
}

fn volume(b: &Brep) -> f64 {
    let spec = MassSpec::new(RelAccuracy::new(1e-12).unwrap()).with_about(Point3::ORIGIN);
    mass(
        b,
        &spec,
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .volume
}

/// The cylinder with the pocket sunk into it, its outline split at `a` and the point across.
fn pocket(a: [f64; 2]) -> Brep {
    let base = cylinder(
        &frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        Length::from_mm(R),
        Length::from_mm(HEIGHT),
        &doc(),
    )
    .unwrap()
    .body;
    let c = Point2::new(0.0, 0.5 * HEIGHT);
    let at = |s: f64| Point2::new(c.x + s * RADIUS * a[0], c.y + s * RADIUS * a[1]);
    let segs = vec![
        Segment::arc(c, at(1.0), at(-1.0), Sense::Forward),
        Segment::arc(c, at(-1.0), at(1.0), Sense::Forward),
    ];
    let region = Region::new(segs, vec![], doc().resolution()).unwrap();
    let e = CylinderEmboss {
        regions: &[region],
        plane: frame([0.0, R, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
        at: None,
        depth: -DEPTH,
    };
    with_cx(|cx| emboss_cylinder(&base, &e, cx))
        .unwrap()
        .body
        .body()
        .clone()
}

/// The floor's edges: every point at radius `R - DEPTH`, on the pocket's side.
fn floor_edges(b: &Brep) -> Vec<scx_brep::EdgeId> {
    b.edges()
        .filter(|e| {
            let EdgeShape::Curve { curve, interval } = e.shape() else {
                return false;
            };
            (0..=8).all(|k| {
                let t = interval.min() + (interval.max() - interval.min()) * f64::from(k) / 8.0;
                let q = curve.point(t);
                ((q.x * q.x + q.y * q.y).sqrt() - (R - DEPTH)).abs() < 1e-5 && q.y > 0.0
            })
        })
        .map(scx_brep::Edge::id)
        .collect()
}

/// The pocket split at `a`, its floor chamfered by `size`: the volume `want` removed, the wall
/// kept in strips of area `left`, and no finding of the Full check.
fn keeps_the_strip(a: [f64; 2], size: f64, [want, left]: [f64; 2], faces: usize) {
    let pocket = pocket(a);
    let edges = floor_edges(&pocket);
    assert_eq!(edges.len(), 2, "{a:?}");
    let ask = BlendAsk {
        edges,
        size: Size::Chamfer(Chamfer::Equal(Length::from_mm(size))),
        section: Section::Chord,
    };
    let body = with_cx(|cx| blend(&pocket, &[ask], cx))
        .unwrap()
        .done
        .body
        .clone();
    let found = with_cx(|cx| check(&body, cx, Scope::Full)).unwrap();
    assert!(found.list.is_empty(), "{a:?}: {:?}", found.list);
    assert_eq!(found.class, Class::Solid, "{a:?}");
    // two things the check does not decide on a procedural face (the wrapped walls and the
    // traced chamfer): its crossing with another face, and the order of the faces round an
    // edge of it over a piece it cannot enclose. Nothing else may stay undecided
    let procedural = |f: Face<'_>| matches!(f.surface(), Surface::Procedural(_));
    let of = |f| procedural(body.face(f).unwrap());
    let beside = |e| {
        let mut faces = body
            .faces()
            .filter(|f| f.loops().any(|l| l.uses().any(|u| u.edge().id() == e)));
        faces.any(procedural)
    };
    for u in &found.undecided {
        let known = match u {
            Undecided::SsiRefused { a, b, cause } => {
                cause.name() == "ssi_procedural" && (of(*a) || of(*b))
            }
            Undecided::RadialOrder { edge, why, .. } => {
                matches!(why, Why::Enclosure) && beside(*edge)
            }
            _ => false,
        };
        assert!(known, "{a:?}: {u:?}");
    }
    let whole = PI * R * R * HEIGHT;
    let removed = whole - volume(&body);
    // the mass's own accuracy, 1e-12 of the whole cylinder
    assert!(
        (removed - want).abs() <= 1e-12 * whole,
        "{a:?}: pocket {removed}, want {want}"
    );
    let acc = RelAccuracy::new(1e-9).unwrap();
    let strip: f64 = body
        .faces()
        .map(|f| {
            face_area(
                f,
                acc,
                &mut Scratch::new(),
                &mut Budget::unlimited(),
                &Stop::new(),
            )
            .unwrap()
            .value
        })
        .filter(|a| *a < 0.01)
        .sum();
    // the rail stands within the blend's tolerance, 5e-6, of its place all along the outline;
    // the wall merged into the rim would be 67 times that short
    assert!(
        (strip - left).abs() <= 5e-6 * 2.0 * PI * RADIUS,
        "{a:?}: strip {strip}, want {left}"
    );
    assert_eq!(body.faces().len(), faces, "{a:?}");
}

/// PF6410: the outline split at the pocket's sides, where the strip is highest. Each half of
/// the wall touches the rim inside it and is two strips.
/// The Full check has no finding and leaves two kinds of question undecided, counted apart: 14
/// crossings of a procedural face with another face, and the order of the faces round 10 edges of
/// one. The pocket before its chamfer already leaves six of the second kind.
/// Row PF1992 will change this answer: with the size measured along the wall the chamfer uses the
/// wall up, and no strip is left.
#[test]
fn a_round_pocket_split_at_its_sides_keeps_its_wall_under_a_chamfer_as_deep() {
    keeps_the_strip([1.0, 0.0], DEPTH, [POCKET, STRIP], 10);
}

/// PF6410: the outline split at the pocket's top and bottom, where the chamfer meets the rim.
/// Each half of the wall ends in a point at both, and is one strip between two edges.
/// Row PF1992 will change this answer: with the size measured along the wall the chamfer uses the
/// wall up, and no strip is left.
#[test]
fn a_round_pocket_split_where_the_chamfer_meets_its_rim_keeps_its_wall() {
    keeps_the_strip([0.0, 1.0], DEPTH, [POCKET, STRIP], 8);
}

/// PF6410: a chamfer 5e-4 short of the pocket's depth leaves a wall all round, whichever way
/// its size is measured. The wall is lower than one span's loose bound, not than the rail's own
/// error, so it stays, one strip to each half of the outline.
#[test]
fn a_chamfer_just_short_of_a_round_pockets_depth_keeps_the_wall_all_round() {
    keeps_the_strip([1.0, 0.0], SHORT, [POCKET_SHORT, STRIP_SHORT], 8);
}

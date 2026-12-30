// Written for solidcorex. Apache-2.0.
//! A slot debossed into a cylinder by the exact wrap, its floor chamfered as deep as the slot
//! (row PF4220, SolidCraft #28719's sleeve before its band is cut).
//!
//! The cylinder has radius 22 and height 20. The slot is a stadium: lines at s = +-0.5 for
//! z in 6..8, and half circles of radius 0.5 about (0, 6) and (0, 8). It is sunk 0.2 with
//! radial walls, and its four floor edges get an equal chamfer of 0.2 with a chord section.
//!
//! Truth: the chamfer's spine lies 0.2 off the wall and 0.2 off the floor, so on a radial
//! wall it is at radius 22. Its foot on a straight wall is then `22 - (22^2 - 0.2^2)^(1/2)`
//! (9.091e-4) under the rim, and it reaches the rim only at each half circle's apex. The
//! pocket's volume, 0.421860006046, comes from an independent quadrature of that model. The
//! straight part is exact in each cross-section. The round ends integrate the radius at
//! which each radial line meets the chord surface between the spine's feet, over the half
//! disc. Two Gauss-Legendre orders agree to 1e-12. On main the insert merged the strip's
//! ends with the rim's corners within its whole reach (9.83e-4, widened by one loose span at
//! an apex), and the rim then had no pcurve on the round end's chamfer: `Loop { face 10 }`.
//! Row PF3143 then splits each round wall where the rail touches the rim, at its apex.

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
use scx_brep::{Brep, Document, EdgeShape};
use scx_check::{Scope, Undecided, check};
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

const R: f64 = 22.0;
const DEPTH: f64 = 0.2;
/// The chamfered pocket's volume (module doc).
const POCKET: f64 = 0.421_860_006_046;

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

/// The cylinder with the slot sunk into it.
fn pocket() -> Brep {
    let base = cylinder(
        &frame([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        Length::from_mm(R),
        Length::from_mm(20.0),
        &doc(),
    )
    .unwrap()
    .body;
    let p = Point2::new;
    let segs = vec![
        Segment::line(p(-0.5, 6.0), p(-0.5, 8.0)),
        Segment::arc(p(0.0, 8.0), p(-0.5, 8.0), p(0.5, 8.0), Sense::Reversed),
        Segment::line(p(0.5, 8.0), p(0.5, 6.0)),
        Segment::arc(p(0.0, 6.0), p(0.5, 6.0), p(-0.5, 6.0), Sense::Reversed),
    ];
    let region = Region::new(segs, vec![], doc().resolution()).unwrap();
    let plane = frame([0.0, R, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
    let e = CylinderEmboss {
        regions: &[region],
        plane,
        at: None,
        depth: -DEPTH,
    };
    with_cx(|cx| emboss_cylinder(&base, &e, cx))
        .unwrap()
        .body
        .body()
        .clone()
}

/// The floor's four edges: every point at radius `R - DEPTH`, on the slot's side.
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

/// PF4220: the chamfer as deep as the slot builds, removing the pocket's exact volume and
/// leaving each straight wall a strip `22 - (22^2 - 0.2^2)^(1/2)` high under the rim.
#[test]
fn a_wrapped_slot_takes_a_chamfer_as_deep_as_the_slot() {
    let pocket = pocket();
    let edges = floor_edges(&pocket);
    assert_eq!(edges.len(), 4);
    let ask = BlendAsk {
        edges,
        size: Size::Chamfer(Chamfer::Equal(Length::from_mm(DEPTH))),
        section: Section::Chord,
    };
    let body = with_cx(|cx| blend(&pocket, &[ask], cx))
        .expect("PF4220: the chamfer as deep as the slot builds")
        .done
        .body
        .clone();
    // row PF3143 splits each round wall where the rail touches the rim, at its apex
    assert_eq!(
        (
            body.faces().len(),
            body.edges().len(),
            body.vertices().len()
        ),
        (14, 27, 16)
    );
    let whole = PI * R * R * 20.0;
    let removed = whole - volume(&body);
    // the mass's own accuracy, 1e-12 of the whole cylinder, is 1e-9 of the pocket
    assert!(
        (removed - POCKET).abs() <= 1e-12 * whole,
        "pocket {removed}, want {POCKET}"
    );
    // each straight wall keeps a strip the slot's length (2) long under its rim
    let strip = R - (R * R - DEPTH * DEPTH).sqrt();
    let acc = RelAccuracy::new(1e-12).unwrap();
    let mut strips = 0;
    for f in body.faces() {
        if !matches!(f.surface(), Surface::Plane(_)) {
            continue;
        }
        let a = face_area(
            f,
            acc,
            &mut Scratch::new(),
            &mut Budget::unlimited(),
            &Stop::new(),
        )
        .unwrap()
        .value;
        if a < 0.01 {
            assert!(
                (a - 2.0 * strip).abs() <= 1e-12,
                "strip area {a}, want {}",
                2.0 * strip
            );
            strips += 1;
        }
    }
    assert_eq!(strips, 2);
    // Full check: no finding, and nothing undecided past the wrap's own (on the pocket before
    // the chamfer: SsiRefused, RadialOrder). Row PF4228: the round ends' rails reach the rim's
    // v = 0.2 at the apex, a few roundings past the wrapped wall's net box; their gap is read
    // from the wall's definition there, so neither the rail's gap (PcurveOffEdge) nor the
    // edge's face gap (Procedural) is left open.
    let found = with_cx(|cx| check(&body, cx, Scope::Full)).unwrap();
    assert!(found.list.is_empty(), "{:?}", found.list);
    for u in &found.undecided {
        assert!(
            matches!(
                u,
                Undecided::SsiRefused { .. } | Undecided::RadialOrder { .. }
            ),
            "undecided past the wrap's own: {u:?}"
        );
    }
}

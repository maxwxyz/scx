// Written for solidcorex. Apache-2.0.
//! Row PF5970 (Brett's user case 32, via SolidCraft; with PF1992): a sphere of radius 10 cut
//! by a triangle-section coil groove (axis z, base z -16, diameter 20, pitch 8, 4 turns,
//! side 3), one groove rim chamfered by 0.2, each foot held its distance from the rim along
//! its face's section at every station (ruling D59, D70 = B).
//!
//! `data/coil_groove_sphere_g1066.step` is SolidCraft g1066's body before the chamfer (as in
//! `coil_groove_tip_chamfer`): the sphere and the two flanks, each rim three edges ending at
//! the groove's two tips, where the chamfer is cut by the other flank.
//!
//! The chamfer's rails are rows of its fitted net, which stand off their faces by the net's
//! bound. Each end face's cut was solved through the rails' ends and ended at their feet on
//! it; at a groove tip the flank rail meets the other flank at a shallow angle, the cut passed
//! its end 3.65e-6 off, and the vertex the two share stood that far from the cut's end: the
//! end face's boundary doubled back inside the corner check's inner disc (3.6e-6) and Prove's
//! Full check left one cell undecided there. Now each rail and the cut end where their
//! pcurves on the net cross, one point by construction.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::collections::BTreeMap;

use scx_blend::{BlendAsk, BlendOptions, Chamfer, Size, blend_with};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId, FaceId};
use scx_check::{Class, Scope};
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::units::Length;
use scx_surface::Surface;
use scx_surface::blend::Section;

/// SolidCraft's volume of the body before the chamfer.
const V0: f64 = 3985.359534850086;

fn vol(b: &Brep) -> f64 {
    volume(
        b,
        RelAccuracy::new(1e-12).unwrap(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

/// The body before the chamfer, as SolidCraft wrote it.
fn body() -> Brep {
    let text = include_str!("data/coil_groove_sphere_g1066.step");
    let ex = scx_p21::parse(text).unwrap().exchange;
    let doc = Document::default();
    let got = scx_step::import(
        &ex,
        &scx_step::ReadOptions::default(),
        &mut PlainCx::new().cx(&doc),
    )
    .unwrap();
    assert_eq!(got.built.len(), 1);
    got.built[0].body.clone()
}

/// Each rim's edges (those between the sphere and one flank), by flank.
fn rims(body: &Brep) -> Vec<Vec<EdgeId>> {
    let sphere = |f: FaceId| {
        body.face(f)
            .is_some_and(|f| matches!(f.surface(), Surface::Sphere(_)))
    };
    let mut by: BTreeMap<FaceId, Vec<EdgeId>> = BTreeMap::new();
    for e in body.edges() {
        let fs: Vec<FaceId> = e.fins().map(|f| f.face).collect();
        if fs.len() == 2 && sphere(fs[0]) != sphere(fs[1]) {
            let flank = if sphere(fs[0]) { fs[1] } else { fs[0] };
            by.entry(flank).or_default().push(e.id());
        }
    }
    by.into_values().collect()
}

/// Every edge of the chamfer's faces (those `body` did not have) ends on its vertices: a
/// rail at its end vertex to the rounding of evaluating its curve there, a cut across the
/// round within its own recorded accuracy (it is traced: its pcurve on the round stands off
/// its curve by at most that, and the two meet the rail on the pcurve).
fn ends_on_vertices(body: &Brep, out: &Brep, what: &str) {
    let old: Vec<FaceId> = body.faces().map(scx_brep::Face::id).collect();
    for f in out.faces().filter(|f| !old.contains(&f.id())) {
        for u in f.loops().flat_map(scx_brep::Loop::uses) {
            let e = u.edge();
            let scx_brep::EdgeShape::Curve { curve, interval } = e.shape() else {
                continue;
            };
            let acc = e.accuracy().map_or(0.0, |r| r.acc.length().mm());
            for (k, t) in [interval.min(), interval.max()].into_iter().enumerate() {
                let v = out.vertex(e.ends()[k]).unwrap().point();
                let p = curve.point(t);
                // the rounding of the point's coordinates
                let rounding = 64.0 * f64::EPSILON * p.x.abs().max(p.y.abs()).max(p.z.abs());
                let gap = (p - v).length();
                assert!(
                    gap <= acc.max(rounding),
                    "{what}: edge {:?} end {k} stands {gap:e} off its vertex (accuracy {acc:e})",
                    e.id()
                );
            }
        }
    }
}

/// Each rim alone chamfered by `d` under `proofs`, checked Full.
fn chamfered(b: &Brep, rim: &[EdgeId], d: f64, proofs: Proofs) -> (Brep, scx_check::Findings) {
    let doc = Document::default();
    let mut settings = Settings::new();
    settings.proofs = proofs;
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let ask = [BlendAsk {
        edges: rim.to_vec(),
        size: Size::Chamfer(Chamfer::Equal(Length::from_mm(d))),
        section: Section::Chord,
    }];
    let out = blend_with(b, &ask, &BlendOptions::default(), &mut cx)
        .unwrap_or_else(|e| panic!("d {d} {proofs:?}: {e}"))
        .done
        .body;
    let found = scx_check::check(&out, &mut cx, Scope::Full).unwrap();
    (out, found)
}

/// Each rim alone chamfered by 0.2 under each proof mode (the groove tip where the end
/// face's cut ended 3.65e-6 off its vertex), and by 0.05, 0.1 and 0.3: its new edges end on
/// their vertices, and the body has four faces (the sphere, the two flanks, the chamfer).
/// Sample's Full check is clean and a solid; Prove's is
/// [`each_rims_chamfer_is_full_clean_under_prove`], the volume
/// [`each_rims_chamfer_takes_off_its_held_distances_volume`].
#[test]
fn each_rims_chamfer_ends_its_feet_on_their_vertices() {
    let b = body();
    for d in [0.2, 0.05, 0.1, 0.3] {
        for (i, rim) in rims(&b).iter().enumerate() {
            for proofs in [Proofs::Prove, Proofs::Sample] {
                let what = format!("d {d} rim {i} {proofs:?}");
                let (out, found) = chamfered(&b, rim, d, proofs);
                if proofs == Proofs::Sample {
                    assert!(
                        found.is_clean(),
                        "{what}: {:?} undecided {:?}",
                        found.list,
                        found.undecided
                    );
                    assert_eq!(found.class, Class::Solid, "{what}");
                }
                assert_eq!(out.faces().count(), 4, "{what}");
                ends_on_vertices(&b, &out, &what);
            }
        }
    }
}

/// The D59 removal of the same chamfers: `41.7373 d^2` (the integral of `d^2 sin(alpha) / 2`
/// along the rim, coord derivation `rim_laws.py`) plus the tips' closures, bounded by `6 d^3` as
/// in `coil_groove_tip_chamfer` (scx with its feet held along the faces at 0.2: 1.664302,
/// 41.6075 d^2; the pin tapers the setback, docs/12 `coil-groove-rim-chamfer-tapered-setback`).
#[test]
#[ignore = "PF1992: a chamfer's distances are not held at every station on this base: at 0.2 it takes off 2.309, the held truth is 1.669"]
fn each_rims_chamfer_takes_off_its_held_distances_volume() {
    let b = body();
    for d in [0.2, 0.05, 0.1, 0.3] {
        for (i, rim) in rims(&b).iter().enumerate() {
            let (out, _) = chamfered(&b, rim, d, Proofs::Sample);
            let r = V0 - vol(&out);
            assert!(
                (r - 41.7373 * d * d).abs() <= 6.0 * d * d * d,
                "d {d} rim {i}: removal {r}"
            );
        }
    }
}

/// Each rim alone chamfered by 0.2 under Prove: a solid, its Full check clean, the groove tip's
/// corner decided since the cut and the rails meet on the round (PF5970).
#[test]
fn each_rims_chamfer_is_full_clean_under_prove() {
    let b = body();
    for (i, rim) in rims(&b).iter().enumerate() {
        let (_, found) = chamfered(&b, rim, 0.2, Proofs::Prove);
        assert!(
            found.is_clean(),
            "rim {i}: {:?} undecided {:?}",
            found.list,
            found.undecided
        );
        assert_eq!(found.class, Class::Solid, "rim {i}");
    }
}

// Written for solidcorex. Apache-2.0.
//! Shells of a cup with a notch in its rim beside the wall's seam (row `PF9303`, the cup of the
//! pin's #38484). The inset moves the notch's corner past the seam, so the seam's end goes on
//! from the rim to the notch's floor, or back to the rim where a shell outward shrinks the
//! notch. Every volume is worked out here from discs and a rounded bottom.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use core::f64::consts::PI;

use scx_brep::op::{Cx, NoTrace, Proofs, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_check::{Class, Scope};
use scx_num::budget::Stop;
use scx_num::fmath;
use scx_num::math::{Affine, Point3, Vec3};
use scx_offset::{Join, shell};

use crate::sc_b11::{cut, face_at, fillet, frame, mm, vol, with_cx};

/// Where the cup's seam stands, in radians.
const SEAM: f64 = 0.6131;

/// A notch in the rim, its axis on the wall: its angle off the seam in degrees, its radius and
/// its depth.
type Notch = (f64, f64, f64);

/// The area two discs share, radii `big` and `r`, their centres `d` apart.
fn discs_overlap(big: f64, r: f64, d: f64) -> f64 {
    let a = r * r * fmath::acos((d * d + r * r - big * big) / (2.0 * d * r));
    let b = big * big * fmath::acos((d * d + big * big - r * r) / (2.0 * d * big));
    let c = ((-d + r + big) * (d + r - big) * (d - r + big) * (d + r + big)).sqrt();
    a + b - 0.5 * c
}

/// The cup r 10 x 50 with its walls moved in by `t`: the open top stays, the bottom round of 1.5
/// keeps its centre while it is thicker than the wall, and the notches grow.
fn solid(notches: &[Notch], t: f64) -> f64 {
    let (big, s) = (10.0 - t, (1.5 - t).max(0.0));
    let off_the_rim = 2.0 * PI * ((big - s) * (1.0 - PI / 4.0) * s * s + s * s * s / 6.0);
    let cut: f64 = notches
        .iter()
        .map(|&(_, r, deep)| (deep + t) * discs_overlap(big, r + t, 10.0))
        .sum();
    PI * big * big * (50.0 - t) - off_the_rim - cut
}

fn turned_cylinder(at: [f64; 3], r: f64, h: f64) -> Brep {
    let x = [fmath::cos(SEAM), fmath::sin(SEAM), 0.0];
    let f = frame(at, [0.0, 0.0, 1.0], x);
    with_cx(|cx| scx_make::cylinder(&f, mm(r), mm(h), cx).unwrap().body)
}

fn cup(notches: &[Notch]) -> Brep {
    let whole = turned_cylinder([0.0; 3], 10.0, 50.0);
    let notched = notches.iter().fold(whole, |b, &(at, r, deep)| {
        let a = SEAM + at.to_radians();
        let foot = [10.0 * fmath::cos(a), 10.0 * fmath::sin(a), 50.0 - deep];
        cut(&b, &turned_cylinder(foot, r, deep))
    });
    fillet(&notched, &[[-6.0, -8.0, 0.0]], 1.5)
}

/// The degrees between the axis of a notch of radius `r` and its corners on the rim, the walls
/// moved in by `t`.
fn corner(r: f64, t: f64) -> f64 {
    let (big, r) = (10.0 - t, r + t);
    fmath::acos((100.0 + big * big - r * r) / (20.0 * big)).to_degrees()
}

/// Shells each cup, open at the top, as it lies and turned in space, in both proof modes with
/// geometry promotion on and off: a clean solid of the volume worked out here.
fn all_hold(cases: &[(Vec<Notch>, f64)]) {
    let axis = Vec3::new(1.0, 2.0, 0.5) * (1.0 / 5.25_f64.sqrt());
    let turn = Affine::rotation(Point3::new(1.0, 2.0, 3.0), axis, 0.7).unwrap();
    let mut misses = Vec::new();
    for (notches, t) in cases {
        let want = (solid(notches, 0.0) - solid(notches, *t)).abs();
        let b = cup(notches);
        let open = face_at(&b, [0.0, 0.0, 50.0]);
        let turned = with_cx(|cx| {
            let mut d = b.edit();
            d.transform(&turn, cx.doc).unwrap();
            d.finish(cx.doc).unwrap().0
        });
        for (how, b) in [("upright", &b), ("turned", &turned)] {
            for (proofs, off) in [
                (Proofs::Prove, false),
                (Proofs::Prove, true),
                (Proofs::Sample, false),
                (Proofs::Sample, true),
            ] {
                let settings = Settings::new()
                    .with_proofs(proofs)
                    .with_geometry_promotion_disabled(off);
                let (doc, stop) = (Document::default(), Stop::new());
                let mut scratch = Scratch::new();
                let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
                let case = format!("{notches:?} wall {t} {how} {proofs:?} {off}");
                let made = match shell(b, &[open], mm(-t), Join::Extend, &mut cx) {
                    Ok(d) => d.body,
                    Err(e) => {
                        misses.push(format!("{case}: {e:?}"));
                        continue;
                    }
                };
                let got = vol(&made);
                let r = scx_check::check(&made, &mut cx, Scope::Full).unwrap();
                if (got - want).abs() > 1e-9 * want || !r.is_clean() || r.class != Class::Solid {
                    misses.push(format!("{case}: {got} for {want}, {r:?}"));
                }
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// The four walls asked: the notch at 25 and at 45 degrees, the seam at 35.13, walls 1 and 1.3.
/// The pin's figures are 3224.729870 and 4113.977160.
#[test]
fn a_notch_grown_past_the_seam_takes_the_seams_end_to_its_floor() {
    let cases: Vec<_> = [25.0_f64, 45.0]
        .into_iter()
        .flat_map(|deg| [1.0, 1.3].map(|t| (vec![(deg - SEAM.to_degrees(), 1.2, 10.0)], t)))
        .collect();
    assert!((solid(&cases[0].0, 0.0) - solid(&cases[0].0, 1.0) - 3224.729870).abs() < 1e-6);
    assert!((solid(&cases[1].0, 0.0) - solid(&cases[1].0, 1.3) - 4113.977160).abs() < 1e-6);
    all_hold(&cases);
}

/// The seam at the notch's corner before the move, and after it.
#[test]
fn a_seam_at_a_notchs_corner_leaves_it_or_meets_it() {
    let cases: Vec<_> = [corner(1.2, 0.0), corner(1.2, 1.0)]
        .into_iter()
        .flat_map(|at| [at, -at])
        .map(|at| (vec![(at, 1.2, 10.0)], 1.0))
        .collect();
    all_hold(&cases);
}

/// A shell outward shrinks the notch: a seam that ended on its floor, or at its corner, ends on
/// the rim.
#[test]
fn a_notch_shrunk_past_the_seam_gives_its_end_back_to_the_rim() {
    let between = 0.5 * (corner(1.2, 0.0) + corner(1.2, -0.3));
    let cases: Vec<_> = [between, -between, corner(1.2, 0.0)]
        .into_iter()
        .map(|at| (vec![(at, 1.2, 10.0)], -0.3))
        .collect();
    all_hold(&cases);
}

/// A shell outward that brings the notch's corner onto the seam, from either side: the stretch of
/// floor between them closes to nothing, and the seam ends at the corner.
#[test]
fn a_notch_shrunk_onto_the_seam_ends_it_at_the_corner() {
    let at = corner(1.2, -0.2);
    all_hold(&[
        (vec![(at, 1.2, 10.0)], -0.2),
        (vec![(-at, 1.2, 10.0)], -0.2),
    ]);
}

/// Another notch across the rim, and one close by on the seam's other side.
#[test]
fn a_second_notch_leaves_the_seams_end_to_the_first() {
    let at = 0.5 * (corner(1.2, 0.0) + corner(1.2, 1.0));
    all_hold(&[
        (vec![(at, 1.2, 10.0), (at + 180.0, 1.2, 20.0)], 1.0),
        (vec![(at, 1.2, 10.0), (at - 27.0, 1.2, 20.0)], 1.0),
    ]);
}

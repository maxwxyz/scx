// Written for solidcorex. Apache-2.0.
//! A bar's rim blended under a boss that holds the bar's axis and hangs over the blend (row
//! `PF9317`): the space under the overhang is filled down to the blend, or the blend is refused by
//! name. It is never left open, which the body's volume shows.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;

use scx_blend::{
    BlendAsk, BlendOptions, Chamfer, InsertError, KeepError, Size, WallFoot, blend_with,
};
use scx_brep::op::{Cx, NoTrace, Proofs, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId};
use scx_num::budget::Stop;
use scx_num::fmath;
use scx_surface::blend::Section;

use crate::sc::{block, cut, cylinder, edge_at, mm, union, vol};

/// The integral of `f` over `[a, b]`, smooth but for square roots at its ends. The rule's own error is
/// under 1e-7 here: it goes with the square of the step.
fn integral(a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let n = 200_000_u32;
    let step = PI / f64::from(n);
    (0..n)
        .map(|i| {
            let t = (f64::from(i) + 0.5) * step;
            f(0.5 * (a + b) - 0.5 * (b - a) * fmath::cos(t)) * fmath::sin(t)
        })
        .sum::<f64>()
        * 0.5
        * (b - a)
        * step
}

/// The bar of radius 12 and height 24 with its boss `foot` wide at `off`, 3 high, its rim blended
/// by `r`: its volume with the overhang filled, and the space under the overhang.
fn truth(off: f64, foot: f64, r: f64, bevel: bool) -> (f64, f64) {
    let contact = 12.0 - r;
    let down = |rho: f64| {
        let t = rho - contact;
        if bevel {
            t
        } else {
            r - (r * r - t * t).max(0.0).sqrt()
        }
    };
    let taken = integral(contact, 12.0, |rho| 2.0 * PI * rho * down(rho));
    let part = |rho: f64| {
        let c = (rho * rho + off * off - foot * foot) / (2.0 * rho * off);
        2.0 * fmath::acos(c.clamp(-1.0, 1.0)) * rho * down(rho)
    };
    let near = foot - off;
    let gap = if contact < near {
        integral(contact, near, |rho| 2.0 * PI * rho * down(rho)) + integral(near, foot + off, part)
    } else {
        integral(contact, foot + off, part)
    };
    (PI * (144.0 * 24.0 + 3.0 * foot * foot) - taken + gap, gap)
}

fn blended(
    b: &Brep,
    edge: EdgeId,
    (r, bevel): (f64, bool),
    under: WallFoot,
    proofs: Proofs,
) -> Result<Brep, InsertError> {
    let ask = BlendAsk {
        edges: vec![edge],
        size: if bevel {
            Size::Chamfer(Chamfer::Equal(mm(r)))
        } else {
            Size::Radius(mm(r))
        },
        section: if bevel {
            Section::Chord
        } else {
            Section::Circle
        },
    };
    let options = BlendOptions {
        wall_foot: under,
        ..BlendOptions::default()
    };
    let (doc, settings) = (Document::default(), Settings::new().with_proofs(proofs));
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let cx = &mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    blend_with(b, &[ask], &options, cx).map(|d| d.done.body)
}

/// No gap under the boss, at any place round the axis, on planes and on nets. The boss at 0 is
/// built; the refusal elsewhere is this one.
#[test]
fn a_boss_over_a_rims_blend_never_hangs_over_a_gap() {
    let mut wrong = Vec::new();
    let bar = cylinder([0.0; 3], [0.0, 0.0, 1.0], 12.0, 24.0);
    for (off, foot, sizes) in [
        (0.5, 1.0, [10.9, 11.4]),
        (0.5, 3.0, [9.0, 9.4]),
        (0.5, 7.0, [4.6, 5.4]),
        (2.0, 7.0, [5.0, 6.5]),
        (0.5, 10.0, [1.6, 2.4]),
    ] {
        for angle in [0.0, 1.6, 3.1, PI] {
            let at = [off * fmath::cos(angle), off * fmath::sin(angle), 21.0];
            let made = union(&bar, &cylinder(at, [0.0, 0.0, 1.0], foot, 6.0));
            let net = scx_bodyq::nurbs_twin(&made, &[]).unwrap().body;
            for (r, bevel) in sizes.iter().flat_map(|r| [(*r, false), (*r, true)]) {
                let (want, gap) = truth(off, foot, r, bevel);
                assert!(gap > 1e-5, "{foot} at {off}, {r}: no overhang");
                for (kind, b, proofs) in [
                    ("planes", &made, Proofs::Prove),
                    ("planes", &made, Proofs::Sample),
                    ("nets", &net, Proofs::Sample),
                ] {
                    if kind == "nets" && angle < 3.12 {
                        continue;
                    }
                    let what =
                        format!("{kind} {foot} at {off} {angle}, {r}, bevel {bevel}, {proofs:?}");
                    let edge = edge_at(b, [-12.0, 0.0, 24.0]);
                    match blended(b, edge, (r, bevel), WallFoot::Stop, proofs) {
                        Ok(o) => {
                            let short = want - vol(&o);
                            println!("built {what}: short by {short:e}, the gap {gap}");
                            if short.abs() > 1e-6 {
                                wrong.push(format!("{what}: short by {short}, the gap {gap}"));
                            }
                        }
                        Err(InsertError::Kept {
                            cause: KeepError::GapUnder { .. },
                            ..
                        }) => {
                            println!("refused {what}");
                            if angle == 0.0 && kind == "planes" {
                                wrong.push(format!("{what}: refused"));
                            }
                        }
                        Err(e) => println!("refused otherwise {what}: {e:.200}"),
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Asked to cut under the foot ([`WallFoot::CutUnder`]), a chamfer still does.
#[test]
fn a_chamfer_asked_to_cut_under_the_boss_still_does() {
    let bar = cylinder([0.0; 3], [0.0, 0.0, 1.0], 12.0, 24.0);
    let made = union(
        &bar,
        &cylinder([-2.0, 0.0, 21.0], [0.0, 0.0, 1.0], 7.0, 6.0),
    );
    let (want, gap) = truth(2.0, 7.0, 5.5, true);
    let edge = edge_at(&made, [-12.0, 0.0, 24.0]);
    let o = blended(&made, edge, (5.5, true), WallFoot::CutUnder, Proofs::Prove).unwrap();
    let got = vol(&o);
    assert!(
        (got - (want - gap)).abs() < 1e-6,
        "{got}, not {}",
        want - gap
    );
}

/// Whether `r` is the refusal of a gap the blend would leave.
fn gap_refused(r: &Result<Brep, InsertError>) -> bool {
    matches!(
        r,
        Err(InsertError::Kept {
            cause: KeepError::GapUnder { .. },
            ..
        })
    )
}

/// A body with an underside on the flat's plane before the blend is not refused for it: an arm that
/// runs out past the rim, and a boss an earlier chamfer was asked to cut under.
#[test]
fn an_underside_that_was_there_before_the_blend_is_no_gap_of_its_own() {
    let bar = cylinder([0.0; 3], [0.0, 0.0, 1.0], 12.0, 24.0);
    let armed = union(&bar, &block([0.0, -2.0, 24.0], [20.0, 4.0, 3.0]));
    let gapped = {
        let made = union(
            &bar,
            &cylinder([-2.0, 0.0, 21.0], [0.0, 0.0, 1.0], 7.0, 6.0),
        );
        let edge = edge_at(&made, [12.0, 0.0, 24.0]);
        blended(&made, edge, (5.5, true), WallFoot::CutUnder, Proofs::Prove).unwrap()
    };
    // the round of the arc the arm leaves, which ends on the arm's walls
    let taken = integral(10.0, 12.0, |rho| {
        let t = rho - 10.0;
        let turn = 2.0 * PI - 2.0 * fmath::asin(2.0 / rho);
        turn * rho * (2.0 - (4.0 - t * t).max(0.0).sqrt())
    });
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let got = blended(
            &armed,
            edge_at(&armed, [-12.0, 0.0, 24.0]),
            (2.0, false),
            WallFoot::Stop,
            proofs,
        );
        println!(
            "arm {proofs:?}: {:?}, not {}",
            got.as_ref().map(vol),
            vol(&armed) - taken
        );
        assert!((vol(&got.unwrap()) - (vol(&armed) - taken)).abs() < 1e-6);
        // where the flat meets the first chamfer, clear of the boss
        for bevel in [false, true] {
            let got = blended(
                &gapped,
                edge_at(&gapped, [6.5, 0.0, 24.0]),
                (0.2, bevel),
                WallFoot::Stop,
                proofs,
            );
            println!(
                "gapped {proofs:?} bevel {bevel}: {:?}",
                got.as_ref().map(vol)
            );
            assert!(!gap_refused(&got));
        }
    }
}

/// An underside that was there before hides no new gap: the same boss with a sealed hollow below it, its
/// roof on the flat's plane, clear of the chamfer.
#[test]
fn a_hollow_under_the_boss_hides_no_gap() {
    let hollow = block([-6.0, -1.0, 22.0], [2.0, 2.0, 2.0]);
    let bar = cut(&cylinder([0.0; 3], [0.0, 0.0, 1.0], 12.0, 24.0), &hollow);
    let made = union(
        &bar,
        &cylinder([-2.0, 0.0, 24.0], [0.0, 0.0, 1.0], 7.0, 3.0),
    );
    let edge = edge_at(&made, [-12.0, 0.0, 24.0]);
    let (filled, gap) = truth(2.0, 7.0, 5.0, true);
    assert!((vol(&made) - (PI * (144.0 * 24.0 + 147.0) - 8.0)).abs() < 1e-6);
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let got = blended(&made, edge, (5.0, true), WallFoot::Stop, proofs);
        println!("hollow {proofs:?}: {:?}, gap {gap}", got.as_ref().map(vol));
        assert!(gap_refused(&got) || (vol(&got.unwrap()) - (filled - 8.0)).abs() < 1e-6);
    }
}

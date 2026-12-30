// Written for solidcorex. Apache-2.0.
//! A blend of a hole's or a boss's rim that leaves the body through a side beside a rounded edge,
//! wide enough that its foot goes over the round, and is back on the flat top before that side
//! (#3416): from `a - r`, where the foot only touches the round's edge, to `hypot(a, h) - r`, where
//! it crosses that edge on the side and #2724 begins ([`crate::rim_foot_past_corner`], whose block,
//! hole and boss these are).
//!
//! The volumes are integrated without a kernel, the chamfer in the planes through the axis and the
//! round as the balls that roll between the wall and the top, each cut at the side `y = 0`.

#![allow(clippy::unwrap_used, clippy::panic)]

use scx_blend::{InsertError, RollWhy};
use scx_num::cert::Proofs;
use scx_num::fmath;
use scx_surface::blend::Section;

use crate::rim_foot_past_corner::{Of, Rim, SECTIONS, TOP, blended, edges, moved, part};

/// The shape of the issue.
const HOLE: Rim = Rim {
    of: Of::Hole,
    big: 10.0,
    r: 2.5,
    a: 4.5,
    h: 2.4,
};

/// A hole of ten beside the same round.
const LARGE: Rim = Rim {
    of: Of::Hole,
    big: 10.0,
    r: 10.0,
    a: 10.3,
    h: 9.0,
};

/// How far a face of the blend may be fitted from what it stands for: half the zone.
const FITTED: f64 = 5e-6;

/// Asserts that `rim`, its seam turned `seam` degrees, takes `truths` (the chamfer's, the round's)
/// at `size`, within what faces fitted that close may be off: the blend goes round more than half
/// of the rim, so its area is more than `size * r`.
fn takes(rim: Rim, seam: f64, size: f64, truths: [f64; 2]) {
    let (body, ring) = part(rim, seam);
    for (section, truth) in SECTIONS.into_iter().zip(truths) {
        let out = blended(&body, ring.clone(), (size, section), Proofs::Prove)
            .unwrap_or_else(|e| panic!("{rim:?} {section:?} {size}, seam at {seam}: {e:?}"));
        let got = moved(rim.of, &body, &out);
        assert!(
            (got - truth).abs() < FITTED * size * rim.r,
            "{rim:?} {section:?} {size}, seam at {seam}: {got}, not {truth}"
        );
    }
}

/// The sizes of the issue, and one near either end of the range they are in; other corners, and a
/// hole of ten.
#[test]
fn a_rims_foot_is_back_on_the_top_before_the_side() {
    type Case = ((f64, f64, f64, f64), f64, [f64; 4]);
    let own = (10.0, 2.5, 4.5, 2.4);
    let wide = (15.0, 2.5, 4.5, 2.4);
    let large = (10.0, 10.0, 12.0, 9.0);
    let small = (20.0, 2.0, 3.0, 1.7);
    // by corner and shape, and size: the hole's chamfer and round, the boss's chamfer and round
    let cases: [Case; 9] = [
        (own, 2.05, [32.708_766, 13.549_858, 32.708_612, 13.549_562]),
        (own, 2.1, [34.421_294, 14.245_493, 34.420_412, 14.243_786]),
        (own, 2.3, [41.767_944, 17.230_145, 41.753_556, 17.201_351]),
        (own, 2.5, [49.931_540, 20.557_636, 49.877_657, 20.446_170]),
        (own, 2.59, [53.879_518, 22.174_066, 53.796_460, 21.999_665]),
        (wide, 2.5, [49.922_805, 20.529_199, 49.886_881, 20.457_834]),
        (
            large,
            2.3,
            [146.100_775, 62.142_469, 146.074_861, 62.087_126],
        ),
        (
            large,
            3.5,
            [344.867_465, 148.706_473, 343.066_531, 143.920_143],
        ),
        (small, 1.4, [11.311_688, 4.684_672, 11.304_745, 4.670_470]),
    ];
    for ((big, r, a, h), size, [hole, hole_round, boss, boss_round]) in cases {
        for (of, truths) in [
            (Of::Hole, [hole, hole_round]),
            (Of::Boss, [boss, boss_round]),
        ] {
            takes(Rim { of, big, r, a, h }, 90.0, size, truths);
        }
    }
}

/// The round's edge comes near a large hole or boss far from the side: the foot is over the round for a
/// short way there, or, at the largest size, for most of the rim up to the side. The ball run on over
/// the round's surface past the edge would leave the wall over the rim itself, or have no section.
#[test]
fn a_large_rims_foot_is_back_far_from_the_side() {
    type Case = ((f64, f64), f64, [f64; 4]);
    // by the corner, and size: the hole's chamfer and round, the boss's chamfer and round
    let cases: [Case; 7] = [
        (
            (10.3, 9.0),
            0.31,
            [2.592_464, 1.111_689, 2.592_463, 1.111_687],
        ),
        (
            (10.3, 9.0),
            0.38,
            [3.898_057, 1.671_289, 3.897_912, 1.670_981],
        ),
        (
            (10.3, 9.0),
            0.4,
            [4.320_048, 1.852_186, 4.319_788, 1.851_625],
        ),
        (
            (10.3, 9.0),
            0.6,
            [9.741_570, 4.178_526, 9.736_507, 4.166_407],
        ),
        (
            (10.3, 9.0),
            1.3,
            [46.160_912, 19.970_137, 45.986_823, 19.476_742],
        ),
        (
            (10.3, 9.0),
            3.5,
            [346.918_152, 166.532_838, 339.670_011, 137.795_974],
        ),
        (
            (10.2, 7.0),
            0.25,
            [1.473_530, 0.631_457, 1.473_501, 0.631_394],
        ),
    ];
    for ((a, h), size, [hole, hole_round, boss, boss_round]) in cases {
        // the seam within the stretch over the round, and either side of it, at one size
        let seams: &[f64] = if size == 0.6 {
            &[0.0, 90.0, 165.0, 180.0, 195.0]
        } else {
            &[90.0]
        };
        for (of, truths) in [
            (Of::Hole, [hole, hole_round]),
            (Of::Boss, [boss, boss_round]),
        ] {
            for &seam in seams {
                takes(Rim { of, a, h, ..LARGE }, seam, size, truths);
            }
        }
    }
}

/// Just past the touch the foot is over the round for a tenth of a millimetre of the rim and less,
/// between two of the evenly spaced sections the rim is read on.
#[test]
fn a_rims_foot_just_over_the_rounds_edge_is_seen() {
    for (size, chamfer, round) in [
        (2.0001, 31.048_180, 12.874_901),
        (2.001, 31.077_705, 12.886_907),
        (2.005, 31.209_114, 12.940_342),
        (2.01, 31.373_808, 13.007_304),
    ] {
        for of in [Of::Hole, Of::Boss] {
            takes(Rim { of, ..HOLE }, 90.0, size, [chamfer, round]);
        }
    }
}

/// Up to the size at which the foot crosses the round's edge on the side, on it and past it. A
/// hundred thousandth short of it the blend's edge from there to the side is no longer than a
/// vertex: right, or refused by name.
#[test]
fn a_rims_foot_comes_back_up_to_the_side() {
    let on = fmath::hypot(HOLE.a, HOLE.h) - HOLE.r;
    for (size, truth, hair) in [
        (on - 1e-3, 54.283_844, false),
        (on - 1e-4, 54.324_373, false),
        (on - 1e-5, 54.328_426, true),
        (on, 54.328_877, false),
        (on + 1e-4, 54.333_381, false),
    ] {
        let (body, ring) = part(HOLE, 90.0);
        match blended(&body, ring, (size, Section::Chord), Proofs::Prove) {
            Err(InsertError::Unrolled {
                why: RollWhy::PartedEnd { .. },
                ..
            }) if hair => {}
            Err(e) => panic!("{size}: {e:?}"),
            Ok(out) => {
                let got = moved(HOLE.of, &body, &out);
                assert!((got - truth).abs() < 3e-5, "{size}: {got}, not {truth}");
            }
        }
    }
}

/// The hole's or boss's seam off the body, near an end of the rim, and before, within and after the
/// stretch its foot is over the round.
#[test]
fn a_rims_foot_is_back_wherever_the_seam_is() {
    for (of, truths) in [
        (Of::Hole, [41.767_944, 17.230_145]),
        (Of::Boss, [41.753_556, 17.201_351]),
    ] {
        for seam in [0.0, 130.0, 160.0, 180.0, 195.0, 250.0, 270.0] {
            takes(Rim { of, ..HOLE }, seam, 2.3, truths);
        }
    }
}

/// The rim asked with the far top edge, 50 long, before it and after it: each takes what it takes
/// alone.
#[test]
fn a_rims_foot_is_back_with_another_edge_asked() {
    let corner = 1.0 - core::f64::consts::FRAC_PI_4;
    for (rim, size, truths) in [
        (HOLE, 2.3, [41.767_944, 17.230_145]),
        (LARGE, 0.6, [9.741_570, 4.178_526]),
    ] {
        let (body, ring) = part(rim, 90.0);
        let far = edges(&body, |q| {
            (q.x - 60.0).abs() < 1e-9 && (q.z - TOP).abs() < 1e-9
        });
        assert_eq!(far.len(), 1);
        for ((section, alone), along) in SECTIONS.into_iter().zip(truths).zip([0.5, corner]) {
            for asked in [[ring.clone(), far.clone()], [far.clone(), ring.clone()]] {
                let out = blended(&body, asked.concat(), (size, section), Proofs::Prove)
                    .unwrap_or_else(|e| panic!("{rim:?} {section:?}: {e:?}"));
                let got = moved(rim.of, &body, &out);
                let truth = alone + 50.0 * along * size * size;
                assert!(
                    (got - truth).abs() < FITTED * size * rim.r,
                    "{rim:?} {section:?}: {got}, not {truth}"
                );
            }
        }
    }
}

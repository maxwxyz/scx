// Written for solidcorex. Apache-2.0.
//! The side wall under a lip thinner than the wall, below an opening that leans (row `PF9220`): a
//! bar 20 long between two end blocks, a lip 0.25 wide and 2.4 high along its foot, the side over
//! the lip open and leaning by the slope `s`. Every volume and thickness is worked out here from the section.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_brep::op::{Cx, NoTrace, Proofs, Scratch, Settings, Warning, WarningKind};
use scx_brep::{Brep, Document, Entity};
use scx_num::budget::Stop;
use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};
use scx_offset::{Join, OffsetError, shell};

use crate::sc_b11::{
    block, chamfer, extrude_xy, face_at, fillet, inside, mm, polygon, sound, union, vol,
};

/// The lip's width and height, and the bar's.
const LIP: f64 = 0.25;
const FOOT: f64 = 2.4;

#[derive(Clone, Copy, Debug)]
enum Rim {
    Sharp,
    Round(f64),
    Bevel(f64),
}

/// The part, all of it `k` times the size: the bar's top at `top`, its opening's slope `s`, the
/// lip's outer edge as `rim`.
#[derive(Clone, Copy, Debug)]
struct Lip {
    k: f64,
    top: f64,
    s: f64,
    rim: Rim,
}

const fn lip(s: f64) -> Lip {
    Lip {
        k: 1.0,
        top: 5.0,
        s,
        rim: Rim::Sharp,
    }
}

impl Lip {
    fn body(self) -> Brep {
        let Self { k, top, s, rim } = self;
        let outline = [
            [0.0, 0.0],
            [3.0, 0.0],
            [3.0, top],
            [LIP + (top - FOOT) * s, top],
            [LIP, FOOT],
            [0.0, FOOT],
        ];
        let bar = extrude_xy(polygon(&outline.map(|p| p.map(|x| x * k))), 0.0, 20.0 * k);
        let b = [-4.0, 20.0].iter().fold(bar, |b, &z| {
            let end = block([0.0, 0.0, z * k], [3.0 * k, 8.0 * k, 4.0 * k]);
            union(&b, &end)
        });
        let edge = [[0.0, FOOT * k, 10.0 * k]];
        match rim {
            Rim::Sharp => b,
            Rim::Round(r) => fillet(&b, &edge, r * k),
            Rim::Bevel(c) => chamfer(&b, &edge, c * k),
        }
    }

    /// The volume shelled `t` (all for `k` 1) where the lip is kept, and where the wall ends on the opening.
    fn left(self, t: f64) -> [f64; 2] {
        let Self { top, s, rim, .. } = self;
        let over = top - FOOT;
        let off = match rim {
            Rim::Sharp => 0.0,
            Rim::Round(r) => (1.0 - core::f64::consts::FRAC_PI_4) * r * r,
            Rim::Bevel(c) => 0.5 * c * c,
        };
        let stock = 3.0 * 28.0 * top + 2.0 * 3.0 * 4.0 * (8.0 - top)
            - 20.0 * (LIP * over + 0.5 * s * over * over + off);
        let cavity = (3.0 - 2.0 * t) * (28.0 - 2.0 * t) * (top - 2.0 * t)
            + 2.0 * (3.0 - 2.0 * t) * (4.0 - 2.0 * t) * (8.0 - top);
        // between the wall's inset and the opening's line, from the lip's top moved in to the bar's
        let beside = over * (t - LIP) - 0.5 * s * ((over - t) * (over - t) - t * t);
        let past = (over - t - (t - LIP) / s).max(0.0);
        let long = 20.0 + 2.0 * t;
        [
            stock - cavity - long * beside,
            stock - cavity + long * 0.5 * s * past * past,
        ]
    }

    /// The slope at which the wall's inset meets the opening just at the cavity's far end.
    fn limit(self, t: f64) -> f64 {
        (t - LIP) / (self.top - FOOT - t)
    }
}

#[derive(Clone, Copy, Debug)]
struct Way {
    spun: bool,
    net: bool,
    proofs: Proofs,
}

const PLAIN: Way = Way {
    spun: false,
    net: false,
    proofs: Proofs::Prove,
};

const WAYS: [Way; 4] = [
    PLAIN,
    Way {
        spun: true,
        proofs: Proofs::Sample,
        ..PLAIN
    },
    Way { net: true, ..PLAIN },
    Way {
        spun: true,
        net: true,
        proofs: Proofs::Sample,
    },
];

/// What a shell came to: the body, turned back, its volume for `k` 1, and what is said of a thin wall.
struct Made {
    body: Brep,
    volume: f64,
    thin: Vec<[Option<f64>; 2]>,
}

fn turned(b: &Brep, back: bool) -> Brep {
    let [x, y, z] = [
        [0.6, 0.8, 0.0],
        [-0.224, 0.168, 0.96],
        [0.768, -0.576, 0.28],
    ];
    let axes = if back {
        [0, 1, 2].map(|i| Vec3::new(x[i], y[i], z[i]))
    } else {
        [x, y, z].map(|a| Vec3::new(a[0], a[1], a[2]))
    };
    let doc = Document::with_resolution(b.resolution());
    let mut d = b.edit();
    let [x, y, z] = axes;
    d.transform(&Affine::from_axes(x, y, z, Point3::ORIGIN), &doc)
        .unwrap();
    d.finish(&doc).map(|(b, _)| b).unwrap()
}

/// `p` shelled `t` (for `k` 1), its leaning side open.
fn made(p: Lip, t: f64, way: Way) -> Result<Made, OffsetError> {
    let name = format!("{p:?} wall {t} {way:?}");
    let b = p.body();
    let mid = 0.5 * (p.top - FOOT);
    let open = face_at(&b, [LIP + mid * p.s, FOOT + mid, 10.0].map(|x| x * p.k));
    // on what the rim leaves of the lip's top
    let top = face_at(&b, [0.24, FOOT, 10.0].map(|x| x * p.k));
    let b = if way.spun { turned(&b, false) } else { b };
    let b = if way.net {
        scx_bodyq::nurbs_twin(&b, &[]).unwrap().body
    } else {
        b
    };
    let doc = Document::with_resolution(b.resolution());
    let settings = Settings::new().with_proofs(way.proofs);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let done = shell(&b, &[open], mm(-t * p.k), Join::Extend, &mut cx)?;
    let body = if way.spun {
        turned(&done.body, true)
    } else {
        done.body
    };
    sound(&name, &body);
    let thin = done
        .report
        .warnings
        .iter()
        .filter_map(|w: &Warning| match w.kind {
            WarningKind::ThinBesideOpening { thinnest, largest } => {
                assert_eq!(w.entity, Entity::Face(top), "{name}");
                Some([thinnest.map(|x| x.mm() / p.k), Some(largest.mm() / p.k)])
            }
            _ => None,
        })
        .collect();
    Ok(Made {
        volume: vol(&body) / (p.k * p.k * p.k),
        body,
        thin,
    })
}

fn near(a: f64, b: f64, what: &str) {
    assert!(
        (a - b).abs() <= 1e-8 * b.abs().max(1.0),
        "{what}: {a} for {b}"
    );
}

/// The lip is kept, and what is said is `thinnest` and `largest`.
fn kept(p: Lip, t: f64, way: Way, thinnest: f64, largest: f64) {
    let name = format!("{p:?} wall {t} {way:?}");
    let m = made(p, t, way).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    near(m.volume, p.left(t)[0], &name);
    let [[Some(a), Some(b)]] = m.thin.as_slice() else {
        panic!("{name}: {:?}", m.thin);
    };
    near(*a, thinnest, &name);
    near(*b, largest, &name);
    // that thin beside the lip's top moved in, or at its foot, and no thinner
    let y = if p.s > 0.0 {
        FOOT - t + 1e-3
    } else {
        FOOT - 1e-3
    };
    for (x, material) in [(thinnest - 2e-3, true), (thinnest + 2e-3, false)] {
        let q = [x, y, 10.0].map(|x| x * p.k);
        assert_eq!(inside(&m.body, q), material, "{name}: {q:?}");
    }
}

/// Every lean at which the wall's inset misses the opening, none and the other way too, keeps the
/// lip and says how thin the wall beside it is, on planes and on nets, up to the very lean at
/// which the two meet at the cavity's far end. From there on the wall ends on the opening, whole, and
/// nothing is said, or the shell is refused by the lip's name.
#[test]
fn a_wall_that_misses_a_leaning_opening_is_said_to_be_thin() {
    for t in [0.3, 0.4, 0.5] {
        let limit = lip(0.0).limit(t);
        for s in [-0.09, -0.02, 0.0, 1e-3, 0.5 * limit, 0.99 * limit] {
            for way in WAYS {
                kept(
                    lip(s),
                    t,
                    way,
                    LIP - s.max(0.0) * t,
                    LIP / (1.0 + s.max(0.0)),
                );
            }
        }
        for s in [1.01 * limit, 0.5 * (limit + 0.1), 0.12, 0.2, 0.4] {
            for way in WAYS {
                let name = format!("slope {s} wall {t} {way:?}");
                // the lip's side meets the opening under the bar's foot
                let closes = LIP / s < FOOT;
                match made(lip(s), t, way) {
                    Ok(m) if closes && s > limit => {
                        near(m.volume, lip(s).left(t)[1], &name);
                        assert!(m.thin.is_empty(), "{name}: {:?}", m.thin);
                    }
                    Err(OffsetError::FaceCloses { largest, .. }) if !closes && s > limit => {
                        near(largest.mm(), LIP / (1.0 + s), &name);
                    }
                    Ok(m) if s < limit => near(m.volume, lip(s).left(t)[0], &name),
                    other => panic!("{name}: {:?}", other.map(|m| m.volume)),
                }
            }
        }
    }
}

/// A part ten times the size, walls 3 and 4: the same shells, the same words.
#[test]
fn a_thick_wall_is_said_to_be_thin_by_the_same_rule() {
    for (s, t) in [(-0.05_f64, 0.4), (0.0, 0.4), (0.05, 0.4), (0.02, 0.3)] {
        let p = Lip { k: 10.0, ..lip(s) };
        kept(
            p,
            t,
            WAYS[1],
            LIP - s.max(0.0) * t,
            LIP / (1.0 + s.max(0.0)),
        );
    }
}

/// An opening that leans out far over a thin lip: the lip's top, moved in, still faces the right way,
/// and the wall is as thin as the lip at its foot all the same.
#[test]
fn a_wall_under_an_opening_leaning_out_is_as_thin_as_the_lip() {
    for t in [0.3, 0.4] {
        let p = Lip {
            top: 3.0,
            ..lip(-0.4)
        };
        kept(p, t, PLAIN, LIP, LIP);
    }
}

/// The largest wall that is said fits: nothing is thin there, and a hair over it something is.
#[test]
fn the_largest_wall_beside_a_leaning_opening_fits() {
    for s in [-0.09_f64, 0.0, 0.03, 0.06] {
        let largest = LIP / (1.0 + s.max(0.0));
        let fits = made(lip(s), largest - 1e-4, PLAIN).unwrap();
        near(fits.volume, lip(s).left(largest - 1e-4)[0], "fits");
        assert!(fits.thin.is_empty(), "slope {s}: {:?}", fits.thin);
        let over = largest + 1e-3;
        if s <= lip(s).limit(over) {
            kept(lip(s), over, PLAIN, LIP - s.max(0.0) * over, largest);
        }
    }
}

/// A rounded or chamfered outer edge of the lip: a wall thinner than the lip is built, and
/// one thicker is refused, as it was. The chamfer is not moved in with a wall that thick, so where the
/// opening leans the wall square to it may be thinner than asked, and that is said.
#[test]
fn a_lip_with_its_edge_taken_off_is_whole_or_refused() {
    for rim in [Rim::Round(0.1), Rim::Round(0.2), Rim::Bevel(0.1)] {
        for s in [-0.05, 0.0, 0.05, 0.08, 0.2] {
            let p = Lip { rim, ..lip(s) };
            let name = format!("{p:?}");
            let m = made(p, 0.2, PLAIN).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            near(m.volume, p.left(0.2)[0], &name);
            // square to the chamfer from its top edge, 0.1 along the lip's top, to the opening's line
            let square = match rim {
                Rim::Bevel(c) => (LIP - c) * core::f64::consts::SQRT_2 / (1.0 + s),
                _ => f64::INFINITY,
            };
            match m.thin.as_slice() {
                [] => assert!(square >= 0.2 - 1e-5, "{name}"),
                [[Some(a), Some(b)]] => {
                    near(*a, square, &name);
                    near(*b, square, &name);
                }
                _ => panic!("{name}: {:?}", m.thin),
            }
            for way in WAYS {
                assert!(made(p, 0.4, way).is_err(), "{name} {way:?}");
            }
        }
    }
}

/// An outward wall is whole beside the lip at every lean, and nothing is said.
#[test]
fn an_outward_wall_beside_a_leaning_opening_is_whole() {
    let t = 0.4;
    for s in [0.0, 0.05, 0.08, 0.2] {
        let m = made(lip(s), -t, PLAIN).unwrap();
        let grown = 3.8 * 28.8 * 5.8 + 2.0 * 3.8 * 4.8 * 3.0
            - 19.2 * (2.6 * (LIP + t) + 0.5 * s * (3.0 * 3.0 - t * t));
        let stock = 479.0 - 10.0 * s * 2.6 * 2.6;
        near(m.volume, grown - stock, &format!("slope {s}"));
        assert!(m.thin.is_empty(), "slope {s}: {:?}", m.thin);
    }
}

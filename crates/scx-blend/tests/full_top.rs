// Written for solidcorex. Apache-2.0.
//! A block's top rounded on all four sides by exactly half its narrower side (issue 1483): two
//! opposite rounds meet along the top's middle line, over a square top all four in one point.
//!
//! Truths are closed forms. Over a top `w` by `d` (`w <= d`) at `r = w / 2` the level `s` above
//! the rounds' foot is a rectangle `2 q` by `d - w + 2 q`, `q = sqrt(r^2 - s^2)`: what is left of
//! the slab of depth `r` is `8 r^3 / 3 + (d - w) pi r^2 / 2`, and the rounds' area is
//! `8 r^2 + (d - w) pi r`.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::expect_used
)]

use core::f64::consts::PI;

use scx_blend::{
    BlendAsk, BlendOptions, Blended, Chamfer, CornerChoice, InsertError, SetBack, Size, TurnChoice,
    blend, blend_with,
};
use scx_brep::op::{PlainCx, Scratch};
use scx_brep::{Brep, Document, EdgeId};
use scx_check::Scope;
use scx_mass::{RelAccuracy, area, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::blend::{Fullness, Section, SmoothOrder};

const H: f64 = 9.0;

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

/// Where the block stands: its foot's corner and its axes.
fn upright() -> Frame {
    Frame::new(Point3::ORIGIN, Vec3::Z, Vec3::X).unwrap()
}

fn leaning() -> Frame {
    let (z, x) = (Vec3::new(2.0, -1.0, 3.0), Vec3::new(1.0, 5.0, 1.0));
    Frame::new(Point3::new(7.0, -3.0, 11.0), z, x).unwrap()
}

fn block(at: &Frame, [w, d, h]: [f64; 3]) -> Brep {
    let doc = Document::default();
    scx_make::block(at, [mm(w), mm(d), mm(h)], &mut PlainCx::new().cx(&doc))
        .unwrap()
        .body
}

/// The edges both of whose ends stand `height` above the foot of `at`, in id order.
fn edges_at(b: &Brep, at: &Frame, height: f64) -> Vec<EdgeId> {
    let level = |p: Point3| ((p - at.origin()).dot(Vec3::from(at.z())) - height).abs() < 1e-7;
    b.edges()
        .filter(|e| level(e.start().point()) && level(e.end().point()))
        .map(scx_brep::Edge::id)
        .collect()
}

fn ask(edges: &[EdgeId], size: Size, section: Section) -> BlendAsk {
    BlendAsk {
        edges: edges.to_vec(),
        size,
        section,
    }
}

fn round(edges: &[EdgeId], r: f64) -> BlendAsk {
    ask(edges, Size::Radius(mm(r)), Section::Circle)
}

fn run(b: &Brep, asks: &[BlendAsk]) -> Result<Blended, InsertError> {
    let doc = Document::default();
    blend(b, asks, &mut PlainCx::new().cx(&doc))
}

/// The volume and area of `b`, which the full check finds nothing in.
fn measured(b: &Brep, what: &str) -> [f64; 2] {
    let doc = Document::default();
    let found = scx_check::check(b, &mut PlainCx::new().cx(&doc), Scope::Full).unwrap();
    assert!(found.is_clean(), "{what}: {:?}", found.list);
    let rel = RelAccuracy::new(1e-11).unwrap();
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let v = volume(b, rel, &mut scratch, &mut Budget::unlimited(), &stop).unwrap();
    let a = area(b, rel, &mut scratch, &mut Budget::unlimited(), &stop).unwrap();
    [v.value, a.value]
}

/// The volume and area of the block with its top so rounded.
fn truth(w: f64, d: f64) -> [f64; 2] {
    let (w, d) = (w.min(d), w.max(d));
    let r = w / 2.0;
    [
        w * d * (H - r) + 8.0 * r * r * r / 3.0 + (d - w) * PI * r * r / 2.0,
        w * d + 2.0 * (w + d) * (H - r) + 8.0 * r * r + (d - w) * PI * r,
    ]
}

fn near(got: [f64; 2], want: [f64; 2], by: f64, what: &str) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= by * w, "{what}: {got:?} against {want:?}");
    }
}

/// Oblong tops either way round, and square ones, upright and leaning: the closed form, nine faces
/// (the foot, four walls, four rounds), each round named by its ask.
#[test]
fn a_top_rounded_by_half_its_narrower_side_is_the_closed_form() {
    for at in [upright(), leaning()] {
        for (w, d) in [
            (6.0, 8.0),
            (8.0, 6.0),
            (6.0, 6.5),
            (6.0, 40.0),
            (6.0, 6.0),
            (10.0, 10.0),
        ] {
            let what = format!("{w} by {d}");
            let b = block(&at, [w, d, H]);
            let top = edges_at(&b, &at, H);
            assert_eq!(top.len(), 4);
            let made =
                run(&b, &[round(&top, w.min(d) / 2.0)]).unwrap_or_else(|e| panic!("{what}: {e}"));
            near(measured(&made.done.body, &what), truth(w, d), 1e-10, &what);
            assert_eq!(made.done.body.faces().count(), 9, "{what}");
            assert_eq!(made.made.len(), 4, "{what}");
            assert!(made.made.iter().all(|m| m.ask() == 0), "{what}");
        }
    }
}

/// The order the edges are picked in, and whether in one ask or in four, is no part of the shape.
#[test]
fn the_order_of_the_picks_changes_nothing() {
    for (w, d) in [(6.0, 8.0), (6.0, 6.0)] {
        let b = block(&upright(), [w, d, H]);
        let top = edges_at(&b, &upright(), H);
        for first in 0..4 {
            for back in [false, true] {
                let mut picks = top.clone();
                picks.rotate_left(first);
                if back {
                    picks.reverse();
                }
                let what = format!("{w} by {d} from {first}, back {back}");
                let one = run(&b, &[round(&picks, 3.0)]).unwrap();
                near(measured(&one.done.body, &what), truth(w, d), 1e-10, &what);
                let each: Vec<BlendAsk> = picks.iter().map(|&e| round(&[e], 3.0)).collect();
                let four = run(&b, &each).unwrap();
                near(measured(&four.done.body, &what), truth(w, d), 1e-10, &what);
                let mut asks: Vec<usize> = four.made.iter().map(scx_blend::MadeFace::ask).collect();
                asks.sort_unstable();
                assert_eq!(asks, [0, 1, 2, 3], "{what}");
            }
        }
    }
}

/// Within the resolution of the half the rounds meet: the same body to what the size moves. Past
/// it they are too large, and the size named builds.
#[test]
fn a_size_within_the_resolution_of_the_half_is_the_half_and_past_it_is_too_large() {
    for (w, d) in [(6.0, 8.0), (6.0, 6.0)] {
        let b = block(&upright(), [w, d, H]);
        let top = edges_at(&b, &upright(), H);
        for off in [-2e-6, -1e-7, -1e-9, 1e-9, 1e-7, 2e-6] {
            let what = format!("{w} by {d}, {off} off");
            let made = run(&b, &[round(&top, 3.0 + off)]).unwrap_or_else(|e| panic!("{what}: {e}"));
            near(measured(&made.done.body, &what), truth(w, d), 1e-6, &what);
        }
        for over in [0.001, 0.01, 0.5] {
            match run(&b, &[round(&top, 3.0 + over)]) {
                Err(InsertError::TooLarge { fits, .. }) => {
                    let made = run(&b, &[round(&top, fits)]).unwrap();
                    let [v, _] = measured(&made.done.body, "the size named");
                    assert!(fits < 3.0 && v > truth(w, d)[0], "{fits}: {v}");
                }
                other => panic!("{w} by {d}, {over} over: {:?}", other.map(|b| b.made.len())),
            }
        }
    }
}

/// A block no higher than the radius: the rounds run out past its walls into its foot, as they do
/// just short of the half, where the volume is this one's in the limit.
#[test]
fn a_block_lower_than_the_radius_is_cut_down_to_its_foot() {
    // the volume over the levels `s` from `from` to `r`, a rectangle `2 q` by `d - w + 2 q` each
    let over = |from: f64, d: f64| {
        let r: f64 = 3.0;
        let q = (r * r - from * from).sqrt();
        let square = 4.0 * (r * r * (r - from) - (r * r * r - from * from * from) / 3.0);
        square + (d - 6.0) * (r * r * scx_num::fmath::atan2(q, from) - from * q)
    };
    for d in [6.0, 8.0] {
        for h in [2.0, 2.9, 2.999_999, 3.0, 3.000_001, 3.01, 4.0] {
            let what = format!("6 by {d}, {h} high");
            let b = block(&upright(), [6.0, d, h]);
            let top = edges_at(&b, &upright(), h);
            let made = run(&b, &[round(&top, 3.0)]).unwrap_or_else(|e| panic!("{what}: {e}"));
            let [v, _] = measured(&made.done.body, &what);
            let want = over((3.0 - h).max(0.0), d) + 6.0 * d * (h - 3.0).max(0.0);
            assert!(
                (v - want).abs() < 1e-10 * want,
                "{what}: {v} against {want}"
            );
        }
    }
}

/// The top and the foot at once.
#[test]
fn the_foot_may_be_rounded_so_in_the_same_blend() {
    for (w, d) in [(6.0, 8.0), (6.0, 6.0)] {
        let what = format!("{w} by {d}");
        let b = block(&upright(), [w, d, H]);
        let (top, foot) = (edges_at(&b, &upright(), H), edges_at(&b, &upright(), 0.0));
        let made = run(&b, &[round(&top, 3.0), round(&foot, 3.0)])
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let [v, a] = truth(w, d);
        let r = 3.0;
        let both = [
            2.0 * v - w * d * H,
            2.0 * a - 2.0 * w * d - 2.0 * (w + d) * H,
        ];
        assert!(
            (both[1] - (2.0 * (8.0 * r * r + (d - w) * PI * r) + 2.0 * (w + d) * (H - 2.0 * r)))
                .abs()
                < 1e-9
        );
        near(measured(&made.done.body, &what), both, 1e-10, &what);
        assert_eq!(made.done.body.faces().count(), 12, "{what}");
        assert_eq!(
            made.made.iter().filter(|m| m.ask() == 1).count(),
            4,
            "{what}"
        );
    }
}

/// What the rule does not take answers as before: smooth rounds and chamfers, one round of the
/// four of another size, an upright asked too (its corner is a ball's), a corner the caller
/// closes another way. An asked mitre is what the rule builds.
#[test]
fn what_is_no_mitred_full_top_is_left_as_it_was() {
    let name = |r: Result<Blended, InsertError>| r.map(|b| b.made.len()).map_err(|e| e.name());
    let smooth = Section::Smooth {
        order: SmoothOrder::G2,
        fullness: Fullness::EqualArea,
    };
    let chamfer = || Size::Chamfer(Chamfer::Equal(mm(3.0)));
    for (d, refused) in [(6.0, "blend_too_large"), (8.0, "blend_corner_solve")] {
        let b = block(&upright(), [6.0, d, H]);
        let top = edges_at(&b, &upright(), H);
        let by = |asks: &[BlendAsk]| name(run(&b, asks));
        let g2 = ask(&top, Size::Radius(mm(3.0)), smooth);
        assert_eq!(by(&[g2]), Err(refused), "smooth, 6 by {d}");
        let cut = ask(&top, chamfer(), Section::Chord);
        assert_eq!(by(&[cut]), Err(refused), "chamfer, 6 by {d}");
        let mixed = [round(&top[..3], 3.0), round(&top[3..], 2.0)];
        assert_eq!(by(&mixed), Err("blend_corner_solve"), "mixed, 6 by {d}");

        let own = |opts: BlendOptions| {
            let doc = Document::default();
            blend_with(&b, &[round(&top, 3.0)], &opts, &mut PlainCx::new().cx(&doc))
        };
        let set_back = BlendOptions {
            setbacks: vec![SetBack {
                edge: top[0],
                vertex: None,
                distance: mm(1.0),
            }],
            ..BlendOptions::default()
        };
        let style = BlendOptions {
            corner: CornerChoice::Setback,
            ..BlendOptions::default()
        };
        let turn = |turn| BlendOptions {
            turn,
            ..BlendOptions::default()
        };
        assert!(own(set_back).is_err(), "setback, 6 by {d}");
        assert!(own(style).is_err(), "corner style, 6 by {d}");
        assert!(own(turn(TurnChoice::Swept)).is_err(), "swept, 6 by {d}");
        let mitre = own(turn(TurnChoice::Mitre)).unwrap();
        near(
            measured(&mitre.done.body, "mitre"),
            truth(6.0, d),
            1e-10,
            "mitre",
        );
    }

    // every edge but the foot's: balls at the corners, not mitres
    let long = block(&upright(), [6.0, 8.0, H]);
    let foot = edges_at(&long, &upright(), 0.0);
    let all: Vec<EdgeId> = long
        .edges()
        .map(scx_brep::Edge::id)
        .filter(|e| !foot.contains(e))
        .collect();
    let made = run(&long, &[round(&all, 3.0)]).unwrap();
    // a half cylinder 2 long between two quarter balls, on their outline drawn 6 up
    let want = (9.0 * PI + 12.0) * 6.0 + 18.0 * PI + 9.0 * PI;
    let [v, _] = measured(&made.done.body, "uprights too");
    assert!((v - want).abs() < 1e-9 * want, "{v} against {want}");
}

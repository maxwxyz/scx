// Written for solidcorex. Apache-2.0.
//! Row `PF9553`: the inside upright of an L filled and the top edge beside it cut, both by
//! chamfers, in one call: the corner is the fill's with the cut through it at every width of the
//! cut, whether the two edges are asked in one ask or in two, in either order.
//!
//! **The volume.** The L's arms are 10 thick and 20 long past the inside corner, 20 high. The fill
//! `f` adds the triangle `f^2 / 2` over the height. The cut `c` takes at `t` in from the arm's side
//! the depth `c - t` over the length from the fill's plane, carried on into the arm, to the
//! arm's end, `20 - f - t`: to the far side of the arm, 10 in, where it is wider than the arm.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use scx_blend::{BlendAsk, BlendOptions, Chamfer, Size, blend_with};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_num::budget::Stop;
use scx_num::cert::Proofs;
use scx_surface::blend::Section;

use crate::sc::{edge_at, extrude_xy, mm, polygon, sound, vol};

fn bracket() -> Brep {
    let outline = [
        [0.0, 0.0],
        [30.0, 0.0],
        [30.0, 10.0],
        [10.0, 10.0],
        [10.0, 30.0],
        [0.0, 30.0],
    ];
    extrude_xy(polygon(&outline), Vec::new(), 0.0, 20.0)
}

fn chamfer(b: &Brep, picks: &[[f64; 3]], d: f64) -> BlendAsk {
    BlendAsk {
        edges: picks.iter().map(|p| edge_at(b, *p)).collect(),
        size: Size::Chamfer(Chamfer::Equal(mm(d))),
        section: Section::Chord,
    }
}

const UPRIGHT: [f64; 3] = [10.0, 10.0, 10.0];
const TOP: [f64; 3] = [25.0, 10.0, 20.0];

/// The volume of the module docs.
fn want(f: f64, c: f64) -> f64 {
    let (l, m) = (20.0 - f, c.min(10.0).min(20.0 - f));
    // the integral of (c - t)(l - t) from 0 to m
    let cut = c * l * m - (c + l) * m * m / 2.0 + m * m * m / 3.0;
    10_000.0 + 10.0 * f * f - cut
}

fn holds(case: &str, b: &Brep, asks: &[BlendAsk], want: f64) -> [usize; 3] {
    let mut counts = [0; 3];
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let doc = Document::default();
        let settings = Settings::new().with_proofs(proofs);
        let (mut scratch, stop) = (Scratch::new(), Stop::new());
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let o = blend_with(b, asks, &BlendOptions::default(), &mut cx)
            .unwrap_or_else(|e| panic!("{case} {proofs:?}: {e}"))
            .done
            .body;
        let v = vol(&o);
        assert!(
            (v - want).abs() < 1e-7,
            "{case} {proofs:?}: {v}, not {want}"
        );
        sound(case, &o);
        counts = [o.faces().count(), o.edges().count(), o.vertices().count()];
    }
    counts
}

/// From 10 on the cut is as wide as the arm it runs along. In two asks it was made first there, and
/// the fill had no top left to end on (refused), or, narrower than the cut, ended on the cut.
#[test]
fn a_cut_as_wide_as_its_arm_meets_the_fill_alike_in_one_ask_and_in_two() {
    let b = bracket();
    for (f, c) in [
        (3.0, 3.0),
        (9.99, 9.99),
        (10.0, 10.0),
        (10.000_01, 10.000_01),
        (10.5, 10.5),
        (12.0, 12.0),
        (15.0, 15.0),
        (3.0, 9.0),
        (3.0, 10.0),
        (3.0, 11.0),
        (3.0, 15.0),
        (10.0, 11.0),
        (11.0, 10.0),
        (12.0, 11.0),
        (12.0, 3.0),
    ] {
        let want = want(f, c);
        let mut asks = vec![chamfer(&b, &[UPRIGHT], f), chamfer(&b, &[TOP], c)];
        let fill_first = holds(&format!("{f}, {c}"), &b, &asks, want);
        asks.reverse();
        let cut_first = holds(&format!("{c}, {f} asked the other way"), &b, &asks, want);
        assert_eq!(fill_first, cut_first, "{f}, {c}");
        if f == c {
            let one = [chamfer(&b, &[UPRIGHT, TOP], f)];
            let one = holds(&format!("{f} in one ask"), &b, &one, want);
            assert_eq!(fill_first, one, "{f}");
        }
    }
}

/// A third chamfer, clear of the corner, waits for the two: whatever its place among the asks.
#[test]
fn a_chamfer_clear_of_the_corner_is_made_beside_the_two() {
    let b = bracket();
    let mut asks = vec![
        chamfer(&b, &[UPRIGHT], 11.0),
        chamfer(&b, &[TOP], 11.0),
        chamfer(&b, &[[15.0, 0.0, 0.0]], 2.0),
    ];
    for turn in 0..3 {
        holds(&format!("{turn}"), &b, &asks, want(11.0, 11.0) - 60.0);
        asks.rotate_left(1);
    }
}

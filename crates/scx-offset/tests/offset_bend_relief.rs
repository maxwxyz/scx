// Written for solidcorex. Apache-2.0.
//! A face of a bent sheet moved beside a relief, a notch cut in from the bend's end (row
//! `PF9490`). The relief's wall runs along the round, and the round was read as none for it: the
//! face moved alone and left a step at the bend, a clean solid with nothing said. The round
//! follows its face whatever cuts it, or the move is refused by name.
//!
//! The volumes are closed forms: a face and its round move together, so every line square to the
//! face gains or loses the move's distance, over the sheet's outline less the relief's.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use crate::sc_b12::{
    block, counts, cut, cylinder, extrude_in, fillet, frame, offset_at, p2, sound, union, vol,
};
use scx_brep::Brep;
use scx_num::error::ErrorKind;
use scx_num::frame::Sense;
use scx_offset::{BlendWhy, OffsetError, OffsetUnsupported};
use scx_planar::Segment;

/// A sheet `t` thick, 60 x 50 x 30, bent square about y with the inside round `r`.
fn bent(t: f64, r: f64) -> Brep {
    let b = union(
        &block([0.0; 3], [60.0, 50.0, t]),
        &block([60.0 - t, 0.0, 0.0], [t, 50.0, 30.0]),
    );
    let b = fillet(&b, &[[60.0 - t, 25.0, t]], r);
    fillet(&b, &[[60.0, 25.0, 0.0]], r + t)
}

/// An upright cut through the sheet over `x` and `y`.
fn upright(x: [f64; 2], y: [f64; 2]) -> Brep {
    block([x[0], y[0], -5.0], [x[1] - x[0], y[1] - y[0], 25.0])
}

/// The relief of the row, `x` 53 to 55.8 and 4 deep, over the line where the flat runs into the
/// rounds and into both of them.
fn relief(y: [f64; 2]) -> Brep {
    upright([53.0, 55.8], y)
}

/// Whether `got` is a refusal by name, not a defect and not a stop.
fn named(got: &Result<Brep, OffsetError>) -> bool {
    got.as_ref()
        .is_err_and(|e| matches!(e.kind(), ErrorKind::Refused | ErrorKind::Unsupported))
}

/// The body `got` is sound, its volume `want`, its counts those of the part moved first and cut
/// after, and a drill through the bend after it takes what it should.
fn holds(case: &str, got: &Brep, want: f64, like: &Brep) {
    sound(case, got);
    assert!(
        (vol(got) - want).abs() < 1e-6,
        "{case}: {} for {want}",
        vol(got)
    );
    assert_eq!(counts(got), counts(like), "{case}");
    let drill = cylinder([54.0, 35.0, -5.0], [0.0, 0.0, 1.0], 0.7, 25.0);
    let (a, b) = (cut(got, &drill), cut(like, &drill));
    sound(case, &a);
    assert!((vol(&a) - vol(&b)).abs() < 1e-6, "{case}, drilled");
}

/// The outside of the bend moved, out and in, beside a relief at one end, at both, and round-ended: the outside round follows and the relief's walls cut it where they stood.
#[test]
fn an_outside_face_moves_with_its_round_beside_a_relief() {
    let round = union(
        &upright([53.0, 55.8], [-1.0, 4.6]),
        &cylinder([54.4, 4.6, -5.0], [0.0, 0.0, 1.0], 1.4, 25.0),
    );
    let disc = core::f64::consts::PI * 1.4 * 1.4;
    for (name, tools, off) in [
        ("one end", vec![relief([-1.0, 4.0])], 2.8 * 4.0),
        (
            "both ends",
            vec![relief([-1.0, 4.0]), relief([46.0, 51.0])],
            2.0 * 2.8 * 4.0,
        ),
        ("round-ended", vec![round], 2.8 * 4.6 + 0.5 * disc),
    ] {
        let through = |b: Brep| tools.iter().fold(b, |b, t| cut(&b, t));
        let b = through(bent(3.0, 3.0));
        for d in [-2.4, -0.9, 0.9, 3.0] {
            let case = format!("{name} {d}");
            let got = offset_at(&b, &[([10.0, 25.0, 0.0], d)]).unwrap();
            // every upright line under the sheet, bend and all, gains `d`
            let want = vol(&b) + (60.0 * 50.0 - off) * d;
            let plain = offset_at(&bent(3.0, 3.0), &[([10.0, 25.0, 0.0], d)]).unwrap();
            holds(&case, &got, want, &through(plain));
        }
    }
}

/// The inside face beside the relief: the inside round comes off, and putting it back beside a
/// relief's wall is not built, so the move is refused by name. It was the row's silent step:
/// 128.52 mm3 too much at -0.9.
#[test]
fn an_inside_face_beside_a_relief_is_right_or_refused_by_name() {
    let b = cut(&bent(3.0, 3.0), &relief([-1.0, 4.0]));
    for d in [-2.4, -0.9, 0.9, 3.0] {
        let got = offset_at(&b, &[([10.0, 25.0, 3.0], d)]);
        match &got {
            // the inside face and its round reach to x 57
            Ok(m) => {
                let want = vol(&b) + (57.0 * 50.0 - 2.8 * 4.0) * d;
                assert!((vol(m) - want).abs() < 1e-6, "{d}: {} for {want}", vol(m));
            }
            Err(_) => assert!(named(&got), "{d}: {got:?}"),
        }
    }
}

/// The bend's outside round drawn with its arc off tangent by `off` radians at both ends, a relief
/// through it: within the resolution of a round it is refused by name; tangent, it follows.
#[test]
fn a_round_a_hair_off_tangent_beside_a_relief_is_refused_by_name() {
    let sheet = |off: f64| {
        let k = 6.0 * off;
        let line = |a: [f64; 2], b: [f64; 2]| Segment::line(p2(a[0], a[1]), p2(b[0], b[1]));
        let arc = Segment::arc(
            p2(54.0 - k, 6.0 + k),
            p2(54.0, 0.0),
            p2(60.0, 6.0),
            Sense::Forward,
        );
        let outline = vec![
            line([0.0, 0.0], [54.0, 0.0]),
            arc,
            line([60.0, 6.0], [60.0, 30.0]),
            line([60.0, 30.0], [57.0, 30.0]),
            line([57.0, 30.0], [57.0, 3.0]),
            line([57.0, 3.0], [0.0, 3.0]),
            line([0.0, 3.0], [0.0, 0.0]),
        ];
        let f = frame([0.0; 3], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        cut(
            &fillet(
                &extrude_in(&f, outline, Vec::new(), -50.0, 0.0),
                &[[57.0, 25.0, 3.0]],
                3.0,
            ),
            &relief([-1.0, 4.0]),
        )
    };
    for d in [-0.9, 0.9] {
        let b = sheet(0.0);
        let got = offset_at(&b, &[([10.0, 25.0, 0.0], d)]).unwrap();
        sound("tangent", &got);
        let want = vol(&b) + (60.0 * 50.0 - 2.8 * 4.0) * d;
        assert!((vol(&got) - want).abs() < 1e-6, "{d}: {}", vol(&got));
        let got = offset_at(&sheet(1e-7), &[([10.0, 25.0, 0.0], d)]);
        assert!(
            matches!(
                got,
                Err(OffsetError::Unsupported(OffsetUnsupported::Blend {
                    why: BlendWhy::NotTangent { .. },
                    ..
                }))
            ),
            "{d}: {got:?}"
        );
    }
}

/// A relief whose wall leaves the inside round `lean` radians off tangent, half way up it. Tangent,
/// it is a third face the round rolls on; leaning, a cut.
/// None of them moves the inside face alone.
#[test]
fn a_reliefs_wall_leaning_off_tangent_is_never_a_silent_step() {
    let h = 0.5_f64.sqrt();
    let from = [54.0 + 3.0 * h, 6.0 - 3.0 * h];
    let part = |lean: f64| {
        let (along, up) = ([h * (1.0 - lean), h * (1.0 + lean)], [-h, h]);
        let to = |a: f64, u: f64| {
            p2(
                from[0] + a * along[0] + u * up[0],
                from[1] + a * along[1] + u * up[1],
            )
        };
        let q = [to(0.0, 0.0), to(8.0, 0.0), to(8.0, 8.0), to(0.0, 8.0)];
        let sides = (0..4)
            .map(|i| Segment::line(q[i], q[(i + 1) % 4]))
            .collect();
        let f = frame([0.0; 3], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        cut(
            &bent(3.0, 3.0),
            &extrude_in(&f, sides, Vec::new(), -4.0, 1.0),
        )
    };
    for d in [-0.9, 0.9] {
        for lean in [0.0, 0.2, -0.2] {
            let got = offset_at(&part(lean), &[([10.0, 25.0, 3.0], d)]);
            assert!(named(&got), "{lean} {d}: {got:?}");
            if lean == 0.0 {
                assert!(
                    matches!(
                        got,
                        Err(OffsetError::Unsupported(OffsetUnsupported::Blend {
                            why: BlendWhy::Supports,
                            ..
                        }))
                    ),
                    "{lean} {d}: {got:?}"
                );
            }
        }
    }
}

// Written for solidcorex. Apache-2.0.
//! Whether a section is let run along a knot line ([`along`]).

use std::sync::Arc;

use scx_nurbs_surface::{Net, NurbsSurface};

use super::*;

/// Three unit vectors square to each other, and where their origin is.
type Frame = ([Vec3; 3], Vec3);

/// Both bounds of [`along`], [`off_row`] and [`way_across`], on the flat sheet `x = z` over `[1, 2]`, `y = v / (2 k)`, its spans `2 k` wide, for its line
/// `v = k` at `y = 1/2`. The section is the sheet's by the plane square to `d` through `(-m, y, -m)`,
/// which is `y` constant for every `d` here, and the stretch its whole.
fn runs_along(frame: Frame, (y, d): (f64, Vec3), m: f64, k: f64) -> [bool; 2] {
    from_place(frame, (y, y, d), m, k)
}

/// [`runs_along`] with the stretch's first place at `y`, off the plane through `on`.
fn from_place((frame, moved): Frame, (on, y, d): (f64, f64, Vec3), m: f64, k: f64) -> [bool; 2] {
    let turned = |p: Vec3| frame[0] * p.x + frame[1] * p.y + frame[2] * p.z;
    let place = |x: f64, y: f64| turned(Vec3::new(x, y, x)) + moved;
    let us = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
    let vs = KnotVector::new(1, vec![-k, -k, k, 3.0 * k, 3.0 * k]).unwrap();
    let rows = [1.0, 2.0]
        .into_iter()
        .flat_map(|x| [-0.5, 0.5, 1.5].map(|y| place(x, y)));
    let net = Net::new(2, 3, rows.map(Vec3::to_array).collect()).unwrap();
    let s = Surface::Nurbs(Arc::new(NurbsSurface::new(us, vs, net, None).unwrap()));
    let v = 2.0 * k * y;
    let uv = Point2::new(1.0, v);
    let g = Graph::new(&s, (place(-m, on), turned(d)), place(1.0, y), uv).unwrap();
    let cut = Cut::of(&s).unwrap();
    let a = (1.0, uv, g.read(uv, 1.0, ABOVE).unwrap());
    let held = [Ivl::new(-0.25, 1.25), Ivl::new(v.min(0.0) - k, v + 1.5 * k)];
    let read = |s: &Surface| match s {
        Surface::Nurbs(n) => {
            super::super::alone(|w| off_row(&g, &cut, n, (ParamAxis::V, k), &a, held, w))
        }
        _ => None,
    };
    let row = read(&s);
    let way = super::super::alone(|w| way_across(&g, &cut, (1, k), (&a, 1.0), held, w));
    let asked = super::super::alone(|w| along(&g, &cut, (1, k), (&a, 1.0), held, w));
    let said = [row, way].map(|off| off.is_some_and(|off| off <= WALKED));
    assert_eq!(asked, said[0], "the line is a row of the net");
    said
}

/// As it is, and turned about all three axes, each at the origin and far from it.
fn frames() -> Vec<Frame> {
    let own = [Vec3::X, Vec3::Y, Vec3::Z];
    let x = Vec3::new(2.0, 3.0, 6.0) / 7.0;
    let y = Vec3::new(3.0, -6.0, 2.0) / 7.0;
    let turned = [x, y, x.cross(y)];
    let far = Vec3::new(1000.0, -700.0, 300.0);
    [own, turned]
        .into_iter()
        .flat_map(|f| [Vec3::ZERO, far].map(|by| (f, by)))
        .collect()
}

/// t2 1292R: the section `y = 0` is half a millimetre from the line `y = 1/2`, whose spans are `2^-43`
/// wide in the parameter, and its plane leans by as little off the sheet. Neither how far out the
/// plane's point lies nor where the whole stands makes that nothing.
#[test]
fn a_section_half_a_millimetre_from_a_narrow_spans_line_does_not_run_along_it() {
    let k = scx_num::fmath::powi(2.0, -44);
    let d = Vec3::new(1.0, 2.0 * k, -1.0);
    for (i, frame) in frames().into_iter().enumerate() {
        for m in [0.0, 1.0, 128.0, 512.0, 1024.0, 2048.0, 4096.0] {
            for (y, name) in [(0.0, "half off"), (0.499, "1e-3 off")] {
                assert_eq!(
                    runs_along(frame, (y, d), m, k),
                    [false; 2],
                    "frame {i}, {m}: {name}"
                );
                assert_eq!(
                    runs_along(frame, (y, Vec3::Y), m, k),
                    [false; 2],
                    "frame {i}, {m}: {name}, square"
                );
            }
        }
    }
}

/// The line is in the plane, and the place half a millimetre from it is off the plane by `2^-44` alone:
/// as near as any node's place is asked to stand, and no place of a section along the line.
#[test]
fn a_place_a_rounding_off_the_plane_may_be_far_from_the_line() {
    let k = scx_num::fmath::powi(2.0, -44);
    let d = Vec3::new(1.0, 2.0 * k, -1.0);
    for (i, frame) in frames().into_iter().enumerate() {
        for m in [0.0, 1.0, 4096.0] {
            let said = from_place(frame, (0.5, 0.0, d), m, k);
            assert_eq!(said, [false; 2], "frame {i}, {m}");
        }
    }
}

/// A section on the line itself, or a rounding beside it, runs along it, far out as well; one farther
/// off than a node may stand off its planes does not.
#[test]
fn a_section_on_a_knot_line_runs_along_it() {
    for (i, frame) in frames().into_iter().enumerate() {
        for m in [0.0, 1.0, 512.0, 4096.0] {
            for off in [-1e-13, 0.0, 1e-13] {
                let at = (0.5 + off, Vec3::Y);
                assert_eq!(
                    runs_along(frame, at, m, 0.5),
                    [true; 2],
                    "frame {i}, {m}: {off:e} off"
                );
            }
            for off in [-2e-9, 2e-9] {
                let at = (0.5 + off, Vec3::Y);
                assert_eq!(
                    runs_along(frame, at, m, 0.5),
                    [false; 2],
                    "frame {i}, {m}: {off:e} off"
                );
            }
        }
    }
}

/// t2 1292R: where the surface comes to the plane on one side of the line and leaves it on the other,
/// the two ways would cancel, and the line's distance says nothing.
#[test]
fn a_line_the_surface_turns_back_at_is_not_bounded_by_its_distance() {
    let us = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
    let vs = KnotVector::new(1, vec![-0.5, -0.5, 0.5, 1.5, 1.5]).unwrap();
    for (last, bounded) in [(1.0, true), (-1.0, false)] {
        // `y` up to the line, and on or back; `z` on
        let rows = [[-1.0, 0.0], [0.0, 1.0], [last, 2.0]];
        let net = [0.0, 1.0]
            .into_iter()
            .flat_map(|x| rows.map(|[y, z]| [x, y, z]));
        let net = Net::new(2, 3, net.collect()).unwrap();
        let n = Arc::new(NurbsSurface::new(us.clone(), vs.clone(), net, None).unwrap());
        let s = Surface::Nurbs(Arc::clone(&n));
        let c = Vec3::new(0.0, 0.0, 1.0);
        let g = Graph::new(&s, (c, Vec3::Y), c, Point2::new(1.0, 0.5)).unwrap();
        let cut = Cut::of(&s).unwrap();
        let held = [Ivl::new(-0.25, 1.25), Ivl::new(0.25, 0.75)];
        let uv = Point2::new(1.0, 0.5);
        let a = (1.0, uv, g.read(uv, 1.0, ABOVE).unwrap());
        let off = super::super::alone(|w| off_row(&g, &cut, &n, (ParamAxis::V, 0.5), &a, held, w));
        assert_eq!(off.is_some_and(|off| off <= WALKED), bounded, "{last}");
    }
}

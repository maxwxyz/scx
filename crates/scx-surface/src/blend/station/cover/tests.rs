// Written for solidcorex. Apache-2.0.
//! Whether a section is let run along a knot line ([`along`]).

use std::sync::Arc;

use scx_curve::Curve;
use scx_num::vector3d::UnitVec3;
use scx_nurbs_surface::{Net, NurbsSurface};

use super::*;

/// Three unit vectors square to each other, and where their origin is.
type Frame = ([Vec3; 3], Vec3);

/// Both bounds of [`along`], [`Reach::off`] and [`Reach::way`], on the flat sheet `x = z` over `[1, 2]`, `y = v / (2 k)`, its spans `2 k` wide, for its line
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
    let (row, way) = super::super::alone(|w| {
        let reach = Reach::of(&g, &cut, (1, k), (&a, 1.0), held, w);
        reach.map_or((None, None), |r| (r.off(&g, &s, (1, k), w), Some(r.way)))
    });
    let asked = super::super::alone(|w| along(&g, &cut, (1, k), (&a, 1.0), held, w));
    let said = [row, way].map(|off| off.is_some_and(|off| off <= WALKED));
    assert_eq!(asked, said[0], "the line is a net's");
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
        let off = super::super::alone(|w| {
            let reach = Reach::of(&g, &cut, (1, 0.5), (&a, 1.0), held, w)?;
            reach.off(&g, &s, (1, 0.5), w)
        });
        assert_eq!(off.is_some_and(|off| off <= WALKED), bounded, "{last}");
    }
}

/// t2 1300U: past the net's knots its end spans go on, and so does a line of it, off the plane by more
/// than its row's points are. The line's height is `8e-10 u (u - 1/2)`, in the plane at `u = 0` and `1/2`
/// and 2.4e-9 mm over it at `u = 2`, where the section starts.
#[test]
fn a_line_going_on_past_the_knots_is_bounded_where_it_goes() {
    let us = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap();
    let vs = KnotVector::new(1, vec![-0.5, -0.5, 0.5, 1.5, 1.5]).unwrap();
    let rows = [(0.0, 0.0), (0.5, -2e-10), (1.0, 4e-10)];
    let net = rows
        .into_iter()
        .flat_map(|(x, h)| [-1e-4, 0.0, 1e-4].map(|y| [x, y + h, 0.0]));
    let net = Net::new(3, 3, net.collect()).unwrap();
    let s = Surface::Nurbs(Arc::new(NurbsSurface::new(us, vs, net, None).unwrap()));
    let uv = Point2::new(0.0, 0.5);
    let g = Graph::new(&s, (Vec3::ZERO, Vec3::Y), Vec3::new(2.0, 0.0, 0.0), uv).unwrap();
    let cut = Cut::of(&s).unwrap();
    let whole = [Ivl::new(-0.5, 2.5), Ivl::new(0.4, 0.6)];
    let high = super::super::alone(|w| height(&g, &s, (1, 0.5), whole, w)).unwrap();
    // at 5/2 it is `8e-10 * 5/2 * 2`
    assert!(high.lo <= -5e-11 && high.hi >= 4e-9, "{high:?}");
    assert!(high.hi < 8e-9, "{high:?}");
    let a = (1.0, uv, g.read(uv, 1.0, ABOVE).unwrap());
    assert!(!super::super::alone(|w| along(
        &g,
        &cut,
        (1, 0.5),
        (&a, 1.0),
        whole,
        w
    )));
    // so the stretch over it all is not passed as on one side of the line
    let b = g.settled(Point2::new(2.0, 0.499976), 0.0).unwrap();
    let passed = super::super::alone(|w| stretch(&g, &cut, &a, &b, w));
    assert!(passed.is_none(), "{passed:?}");
}

/// t2 1300U: an axis is a unit vector to a rounding, and the turn of a point far along it goes along the
/// axis by that much of the way: here `8 eps * 10` for each `4 2^(1/2)` the cosine falls by.
#[test]
fn a_turn_goes_along_an_axis_that_is_a_rounding_long() {
    let long = 1.0 + 4.0 * f64::EPSILON;
    let axis = UnitVec3::checked(Vec3::new(0.0, 0.0, long)).unwrap();
    let kv = KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap();
    let points = [8.0, 9.0, 10.0].map(|z| [1.0, 0.0, z]).to_vec();
    let line = scx_nurbs::NurbsCurve::<3>::new(kv, points, None).unwrap();
    let over = scx_num::extent1d::Extent1d::new(0.0, 1.0).unwrap();
    // as a record states it, its axis to the bit
    let line = Generator::Nurbs(Arc::new(line));
    let r = crate::Revolution::from_generator(&line, over, Point3::ORIGIN, axis).unwrap();
    assert_eq!(r.axis().as_vec().z, long, "kept as given");
    let at = Point2::new(0.25, 1.0);
    let read = r.turn_along((Ivl::from(at.x), Ivl::from(at.y)), at, Vec3::Z);
    let want = 8.0 * f64::EPSILON * 10.0 * 4.0 * 2.0_f64.sqrt();
    // held, with no more about it than the arithmetic's own rounding of the reach
    assert!(read.lo <= want && want <= read.hi, "{read:?} for {want:e}");
    assert!(read.hi <= 2.0 * want, "{read:?} for {want:e}");
}

/// A quarter round the edge a turned line's corner makes is as long as its arc, however the whole is
/// turned and however far out it is: its box there is wide, and the section still stays on the edge.
#[test]
fn a_section_along_a_revolved_corner_is_read_turned_too() {
    let kv = KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap();
    let over = scx_num::extent1d::Extent1d::new(0.0, 1.0).unwrap();
    for (i, (f, moved)) in frames().into_iter().enumerate() {
        let points = [[5.0, 0.0], [6.0, 1.0], [5.0, 2.0]];
        let points = points.map(|[x, z]| (f[0] * x + f[2] * z + moved).to_array());
        let line = scx_nurbs::NurbsCurve::<3>::new(kv.clone(), points.to_vec(), None).unwrap();
        let line = Curve::Nurbs(Arc::new(line));
        let r = crate::Revolution::new(&line, over, Point3::ORIGIN + moved, f[2]).unwrap();
        let s = Surface::Procedural(Arc::new(crate::Procedural::new(r).unwrap()));
        // from an eighth of the turn to three: across the arcs' joint at a quarter
        let from = s
            .jet::<0>(Point2::new(0.125, 0.5), ABOVE)
            .get(0, 0)
            .unwrap();
        let to = Point2::new(0.375, 0.5);
        let len = super::super::alone(|w| super::super::section_arc(&s, from, f[2], from, to, w));
        let len = len.unwrap_or_else(|| panic!("frame {i}: not read"));
        let want = 3.0 * core::f64::consts::PI;
        // what the nodes read a quarter turn on one span to
        assert!((len - want).abs() < 1e-5, "frame {i}: {len} for {want}");
    }
}

/// t2 1304W: a part one or two steps of `f64` wide beside a crease has the slope of its own side, not
/// the next one's, on a turned line and on a straight sweep of it. The turn's joint at a quarter is
/// cut as finely, and what the turn does to a direction is read on the same parts.
#[test]
fn a_part_a_step_wide_beside_a_crease_has_its_own_slope() {
    let kv = KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0]).unwrap();
    let points = vec![[5.0, 0.0, 0.0], [6.0, 0.0, 1.0], [5.0, 0.0, 2.0]];
    let line = scx_nurbs::NurbsCurve::<3>::new(kv, points, None).unwrap();
    let line = Curve::Nurbs(Arc::new(line));
    let range = scx_num::extent1d::Extent1d::new(0.0, 1.0).unwrap();
    let turned = crate::Revolution::new(&line, range, Point3::ORIGIN, Vec3::Z).unwrap();
    let swept = crate::Extrusion::new(&line, range, Vec3::Y, range).unwrap();
    let [turned, swept] = [
        crate::Procedural::new(turned),
        crate::Procedural::new(swept),
    ]
    .map(|p| Surface::Procedural(Arc::new(p.unwrap())));
    let steps = |x: f64| {
        let (down, up) = (x.next_down(), x.next_up());
        [
            (down, x + 0.01),
            (down.next_down(), x + 0.01),
            (x - 0.01, up),
            (x - 0.01, up.next_up()),
            (down, up),
        ]
    };
    for (lo, hi) in steps(0.5) {
        // the turn, its joint at 1/4 as near either end; there `S_v` is along `y` by the radius's slope,
        // to what 1/100 of a turn's parameter takes from it
        for (from, to) in steps(0.25) {
            let over = Extent2d::from_bounds(from, lo, to, hi).unwrap();
            let cut = Cut::of(&turned).unwrap();
            let parts = cut.parts(&turned, over).unwrap();
            let read = super::super::alone(|w| cut.partials(&turned, over, w)).unwrap();
            let turns = cut.turns(&turned, over, Vec3::X).unwrap();
            assert_eq!([parts.len(), read.len(), turns.len()], [4; 3]);
            for (((u, v), (su, sv)), turn) in parts.into_iter().zip(read).zip(turns) {
                let slope = if v.hi <= 0.5 { 2.0 } else { -2.0 };
                assert!((sv.y - Ivl::from(slope)).mag() < 0.2, "{u:?} {v:?}: {sv:?}");
                // by the turn `x` falls by `4 2^(1/2)` for each millimetre of the radius, near 6
                let falls = -24.0 * 2.0_f64.sqrt();
                for x in [su.x, turn] {
                    assert!((x - Ivl::from(falls)).mag() < 3.0, "{u:?} {v:?}: {x:?}");
                }
            }
        }
        let over = Extent2d::from_bounds(lo, 0.25, hi, 0.75).unwrap();
        let cut = Cut::of(&swept).unwrap();
        let parts = cut.parts(&swept, over).unwrap();
        let read = super::super::alone(|w| cut.partials(&swept, over, w)).unwrap();
        assert_eq!([parts.len(), read.len()], [2; 2]);
        for ((u, _), (su, _)) in parts.into_iter().zip(read) {
            let slope = if u.hi <= 0.5 { 2.0 } else { -2.0 };
            assert!((su.x - Ivl::from(slope)).mag() < 1e-9, "{u:?}: {su:?}");
        }
    }
}

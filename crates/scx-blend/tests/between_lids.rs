// Written for solidcorex. Apache-2.0.
//! The round between two faces that share no edge (issue 610) where the walls do not end square
//! to their axes: on a slanting plane, a ball, a cone, a cylinder across, or on a rim that was
//! rounded or chamfered first.
//!
//! The rounds are the ones of straight ends, so the filling's volume is its height over its
//! section, integrated: [`over_section`] adds the height up over the triangle of the three
//! centres on each side and takes away the sectors of both walls and of the ball. A plane's
//! height over a section that is symmetric about its middle is the height there times the area,
//! which the tests check by the closed form too.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use core::f64::consts::PI;

use scx_blend::{
    BetweenAsk, BetweenError, BlendedBetween, MadeBetween, MadeBlend, Size, blend_between,
};
use scx_bodyq::{Tangency, tangent_all_along};
use scx_boolean::BooleanOp;
use scx_brep::op::Outcome;
use scx_brep::{Brep, Document, FaceId};
use scx_num::budget::{Budget, Stop};
use scx_num::error::ErrorKind;
use scx_num::fmath;
use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;
use scx_surface::blend::Section;

use crate::sc::b3::{
    blend, block, chain, chamfer, close, cut, cylinder, extrude_on, faces, fillet, frame,
    full_clean, mm, op, p3, polygon, round_ask, shells, union, vol, with_cx,
};

/// Radii of the walls, distance of their axes, ball in front and behind.
type Gap = ([f64; 2], f64, [f64; 2]);

/// The issue's gap, whose section measures 124.965457 square mm.
const STD: Gap = ([15.0, 15.0], 40.0, [10.0, 10.0]);
/// Two other gaps, one of unequal rounds and one of unequal walls.
const OTHERS: [Gap; 2] = [
    ([15.0, 15.0], 40.0, [10.0, 8.0]),
    ([15.0, 10.0], 35.0, [10.0, 10.0]),
];

/// The nodes and weights of Gauss's rule of five points on `[0, 1]`, over eight equal parts.
fn nodes() -> Vec<[f64; 2]> {
    let (a, b) = (
        (5.0 - 2.0 * (10.0_f64 / 7.0).sqrt()).sqrt() / 3.0,
        (5.0 + 2.0 * (10.0_f64 / 7.0).sqrt()).sqrt() / 3.0,
    );
    let (u, v) = (
        (322.0 + 13.0 * 70.0_f64.sqrt()) / 900.0,
        (322.0 - 13.0 * 70.0_f64.sqrt()) / 900.0,
    );
    let five = [[-b, v], [-a, u], [0.0, 128.0 / 225.0], [a, u], [b, v]];
    (0..8)
        .flat_map(|i| five.map(|[x, w]| [(f64::from(i) + (x + 1.0) / 2.0) / 8.0, w / 16.0]))
        .collect()
}

/// `f` added up over the filling's section, the first wall's axis at the origin and the
/// second's at `(d, 0)`.
fn over_section(([a, b], d, balls): Gap, f: impl Fn(f64, f64) -> f64) -> f64 {
    let nodes = nodes();
    let twice = |g: &dyn Fn(f64, f64) -> f64| -> f64 {
        nodes
            .iter()
            .flat_map(|&[u, wu]| nodes.iter().map(move |&[v, wv]| (u, v, wu * wv)))
            .map(|(u, v, w)| w * g(u, v))
            .sum()
    };
    let mut sum = 0.0;
    for (r, side) in [(balls[0], 1.0), (balls[1], -1.0)] {
        let x = ((a + r).powi(2) - (b + r).powi(2) + d * d) / (2.0 * d);
        let y = ((a + r).powi(2) - x * x).sqrt();
        // the triangle, from the first centre out
        sum += twice(&|u, v| f(u * (d + v * (x - d)), side * u * v * y) * u * d * y);
        // the sectors, each from the one side of the triangle to the other
        let (at_a, at_b) = (fmath::atan2(y, x), fmath::atan2(y, d - x));
        for (cx, cy, radius, from, to) in [
            (0.0, 0.0, a, 0.0, at_a),
            (d, 0.0, b, PI - at_b, PI),
            (x, y, r, PI + at_a, 2.0 * PI - at_b),
        ] {
            sum -= twice(&|u, v| {
                let (rho, t) = (u * radius, from + v * (to - from));
                let (px, py) = (cx + rho * fmath::cos(t), cy + rho * fmath::sin(t));
                f(px, side * py) * rho * radius * (to - from)
            });
        }
    }
    sum
}

fn area(g: Gap) -> f64 {
    over_section(g, |_, _| 1.0)
}

/// A post of radius `r` over `z` about the vertical line through `(x, 0)`, its seam turned
/// `seam` past the x axis.
fn post(x: f64, r: f64, [lo, hi]: [f64; 2], seam: f64) -> Brep {
    let way = Vec3::new(fmath::cos(seam), fmath::sin(seam), 0.0);
    let f = frame(p3(x, 0.0, lo), Vec3::new(0.0, 0.0, 1.0), way);
    with_cx(|cx| scx_make::cylinder(&f, mm(r), mm(hi - lo), cx))
        .unwrap()
        .body
}

/// The two posts of a gap over `z`, their seams on the far sides.
fn posts(([a, b], d, _): Gap, z: [f64; 2]) -> [Brep; 2] {
    [post(0.0, a, z, PI), post(d, b, z, 0.0)]
}

/// A plate with its top at z = 0.
fn plate() -> Brep {
    block([-60.0, -60.0, -10.0], [100.0, 60.0, 0.0])
}

/// The posts on the plate.
fn stood([a, b]: &[Brep; 2]) -> Brep {
    union(&union(&plate(), a), b)
}

/// The posts joined round their far sides over the heights 12 to 18, with no plate.
fn bowed(([a, b], d, _): Gap, [one, two]: &[Brep; 2]) -> Brep {
    let (left, right) = (-a, d + b);
    let bar = |x: [f64; 2], y: [f64; 2]| block([x[0], y[0], 12.0], [x[1], y[1], 18.0]);
    [
        two.clone(),
        bar([left - 10.0, left + 3.0], [-3.0, 3.0]),
        bar([left - 10.0, left - 4.0], [-60.0, 3.0]),
        bar([left - 10.0, right + 10.0], [-60.0, -54.0]),
        bar([right + 4.0, right + 10.0], [-60.0, 3.0]),
        bar([right - 3.0, right + 10.0], [-3.0, 3.0]),
    ]
    .iter()
    .fold(one.clone(), |b, part| union(&b, part))
}

/// What lies above the plane `z = at + slope . (x, y)`, or below it.
fn beyond(at: f64, [sx, sy]: [f64; 2], above: bool) -> Brep {
    let up = if above { 1.0 } else { -1.0 };
    let z = Vec3::new(-sx * up, -sy * up, up);
    let f = frame(p3(0.0, 0.0, at), z, Vec3::new(0.0, up, sy * up));
    let half = 300.0;
    let square = polygon(&[[-half, -half], [half, -half], [half, half], [-half, half]]);
    extrude_on(&f, square, Vec::new(), 0.0, 200.0)
}

fn ball(at: [f64; 3], r: f64, pole: [f64; 3]) -> Brep {
    let z = Vec3::new(pole[0], pole[1], pole[2]);
    let x = if pole[0].abs() < 0.5 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let f = frame(p3(at[0], at[1], at[2]), z, x);
    with_cx(|cx| scx_make::sphere(&f, mm(r), cx)).unwrap().body
}

fn common(a: &Brep, b: &Brep) -> Brep {
    op(a, b, BooleanOp::Intersect)
}

/// The cylinder faces of radius `r` whose axis runs through `p`.
fn walls(b: &Brep, p: Point3, r: f64) -> Vec<FaceId> {
    b.faces()
        .filter(|f| {
            let Surface::Cylinder(c) = f.surface() else {
                return false;
            };
            let off = (p - c.frame().origin()).cross(c.frame().z().into());
            off.length() < 1e-6 && (c.radius().mm() - r).abs() < 1e-9
        })
        .map(scx_brep::Face::id)
        .collect()
}

fn sides(b: &Brep, ([r, s], d, _): Gap) -> [Vec<FaceId>; 2] {
    [walls(b, p3(0.0, 0.0, 0.0), r), walls(b, p3(d, 0.0, 0.0), s)]
}

/// The asks for the gap's rounds, each by a point on its side.
fn asks(b: &Brep, g: Gap) -> Vec<BetweenAsk> {
    let near = |i: usize, y: f64| BetweenAsk {
        sides: sides(b, g),
        size: Size::Radius(mm(g.2[i])),
        section: Section::Circle,
        near: Some(p3(g.0[0] + 5.0, y, 3.0)),
    };
    vec![near(0, 5.0), near(1, -5.0)]
}

fn run(b: &Brep, asks: &[BetweenAsk]) -> Result<BlendedBetween, BetweenError> {
    with_cx(|cx| blend_between(b, asks, cx))
}

/// The refusal of `asks` on `b`, which is left as it was.
fn refused(b: &Brep, asks: &[BetweenAsk], what: &str) -> BetweenError {
    let before = scx_record::write_text(b).unwrap();
    let e = match run(b, asks) {
        Err(e) => e,
        Ok(out) => panic!("{what}: built {}", vol(out.body()) - vol(b)),
    };
    assert_eq!(before, scx_record::write_text(b).unwrap(), "{what}");
    e
}

/// The round `m` is one face, a cylinder of the ball's radius, tangent to a wall of each side
/// along a whole edge that runs along the axes.
fn tangent_to_both(b: &Brep, m: &MadeBetween, r: f64, what: &str) {
    let face = b.face(m.face()).unwrap();
    let Surface::Cylinder(c) = face.surface() else {
        panic!("{what}: {:?}", face.surface());
    };
    assert_eq!(c.radius(), mm(r), "{what}: the ball's radius, exactly");
    assert!(matches!(m.blend(), MadeBlend::Rolled(_)), "{what}");
    let mut smooth = 0;
    for e in face.uses().map(scx_brep::Use::edge) {
        let scx_brep::EdgeShape::Curve {
            curve: scx_curve::Curve::Line(_),
            ..
        } = e.shape()
        else {
            continue;
        };
        let t = tangent_all_along(b, e.id(), 1e-7, &mut Budget::unlimited(), &Stop::new()).unwrap();
        assert!(matches!(t, Tangency::Tangent { .. }), "{what}: {t:?}");
        smooth += 1;
    }
    assert_eq!(smooth, 2, "{what}: one edge on each wall");
}

/// Builds the gap's rounds on `b` and checks the body, both rounds and the volume added,
/// within `rel`.
fn built(b: &Brep, g: Gap, added: f64, rel: f64, what: &str) -> BlendedBetween {
    full_clean(b, &format!("{what}, before"));
    built_by(b, &asks(b, g), g, added, rel, what)
}

fn built_by(
    b: &Brep,
    asks: &[BetweenAsk],
    g: Gap,
    added: f64,
    rel: f64,
    what: &str,
) -> BlendedBetween {
    let out = run(b, asks).unwrap_or_else(|e| panic!("{what}: {e:?}"));
    full_clean(out.body(), what);
    close(vol(out.body()) - vol(b), added, rel, what);
    assert_eq!(shells(out.body()), 1, "{what}");
    assert_eq!(out.made.len(), 2, "{what}");
    for (m, r) in out.made.iter().zip(g.2) {
        tangent_to_both(out.body(), m, r, what);
    }
    out
}

/// `b` moved by `map`, its entities under their names.
fn moved(b: &Brep, map: &Affine) -> Brep {
    let (doc, mut draft) = (Document::default(), b.clone().into_draft());
    draft.transform(map, &doc).unwrap();
    draft.finish(&doc).map_err(|u| u.cause).unwrap().0
}

/// The integral gives the section the issue's figures are made of.
#[test]
fn the_section_adds_up() {
    for (g, at_30) in [
        (STD, 3_748.963_723),
        (OTHERS[0], 3_178.667_999),
        (OTHERS[1], 3_043.741_623),
    ] {
        assert!((30.0 * area(g) - at_30).abs() < 1e-6, "{g:?}");
    }
}

/// Both tops on one slanting plane, over a plate: across the gap, along it, both, steeply, and
/// so little that no more than the last digits tell it from a square end.
#[test]
fn tops_on_a_slanting_plane() {
    let mid = |[sx, sy]: [f64; 2]| 30.0 - 20.0 * sx + 0.0 * sy;
    for slope in [
        [0.0, 0.2],
        [0.2, 0.0],
        [0.0, 1e-6],
        [1e-6, 0.0],
        [-0.3, 0.1],
        [0.0, 1.2],
        [0.7, -0.7],
    ] {
        for g in [STD, OTHERS[0], OTHERS[1]] {
            let what = format!("{g:?} {slope:?}");
            let at = mid(slope);
            let cap = beyond(at, slope, true);
            let b = stood(&posts(g, [0.0, 90.0]).map(|p| cut(&p, &cap)));
            let added = over_section(g, |x, y| at + slope[0] * x + slope[1] * y);
            let out = built(&b, g, added, 1e-9, &what);
            assert_eq!(faces(out.body()), faces(&b) + 2 - 1, "{what}: one top");
            if g == STD {
                assert!((added - 3_748.963_723).abs() < 1e-6, "{what}: {added}");
            }
        }
    }
}

// Written for solidcorex. Apache-2.0.
//! The kernel's curves and surfaces as ISO 10303-42 data, ready for `scx_p21::part42::write`.
//! Public: `scx-iges` writes the same data as IGES entities, so both formats share one mapping.
//!
//! A kind's STEP form states the same points at the same parameter, so a curve keeps its
//! parameter and `EDGE_CURVE.same_sense` is always true. A [`Sense::Reversed`] conic or surface
//! is the same set of points with its frame's z turned over (its y term and its height run the
//! other way): the placement is written with that z, and the face says which way its normal
//! points ([`surface_normal_agrees`]).

use scx_curve::Curve;
use scx_num::consts::ZONE_DEFAULT;
use scx_num::frame::{Frame, Sense};
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::{Approach, NurbsCurve};
use scx_nurbs_surface::{NurbsSurface, ParamAxis};
use scx_p21::part42::geom::{
    self as g, BSplineCurve, BSplineSurface, CurveForm, KnotSpec, Logical, Placement, SurfaceForm,
    Vector,
};
use scx_surface::Surface;

use super::error::Unwritable;

pub(crate) fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

pub(crate) fn pt(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// The frame's origin with its z axis times `sign` and its x axis: STEP's y is then `z x x`.
fn placement(f: &Frame, sign: f64) -> Placement {
    Placement {
        origin: pt(f.origin()),
        axis: Some(arr(*f.z() * sign)),
        ref_direction: Some(arr(*f.x())),
    }
}

/// Distinct knots with their multiplicities, from a full knot vector.
fn distinct(full: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let (mut knots, mut mults) = (Vec::<f64>::new(), Vec::<usize>::new());
    for &k in full {
        match (knots.last(), mults.last_mut()) {
            (Some(&last), Some(m)) if last == k => *m += 1,
            _ => {
                knots.push(k);
                mults.push(1);
            }
        }
    }
    (knots, mults)
}

/// Parts of a parameter range at which [`turn`] and [`closed_flags`] look at a spline. No line
/// wound evenly some few times round is back at its start at all of them.
const PARTS: [f64; 3] = [0.236, 0.618, 0.854];

/// The parameters of [`PARTS`] in the range from `a` to `b`.
fn parts((a, b): (f64, f64)) -> [f64; 3] {
    PARTS.map(|t| (1.0 - t) * a + t * b)
}

/// How far a line goes from its start `from`, mm, at least: to the farthest of the points `at`,
/// each a point of the line itself. Its control points say nothing of that, for one of little
/// weight may be any distance off the line.
fn turn(from: Option<[f64; 3]>, at: [Option<[f64; 3]>; 3]) -> f64 {
    let far = |a: [f64; 3], b: [f64; 3]| Point3::from(a).distance(Point3::from(b));
    from.map_or(0.0, |a| {
        at.into_iter().flatten().fold(0.0, |m, b| far(a, b).max(m))
    })
}

/// How far apart two ends of a line that goes `turn` mm out are one point, and how far they are
/// two, mm. One point is within 1e-12 of `turn`, wherever the line lies, and never more than the
/// zone. Two are apart by more than that and by more than the coordinates of the net `points`
/// are rounded by: a net a kilometre off is carried there to some 1e-10 mm, and ends that near
/// each other may have been one point. Between the two nothing is known.
fn one_or_two<'a>(turn: f64, points: impl Iterator<Item = &'a [f64; 3]>) -> [f64; 2] {
    // The roundings of two points taken through a placement, of the largest coordinate.
    const ROUNDINGS: f64 = 16.0 * f64::EPSILON;
    let one = (1e-12 * turn).min(ZONE_DEFAULT);
    let far = points.flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
    [one, one.max(ROUNDINGS * far)]
}

/// `closed_curve` of a spline curve: whether its ends, its first and its last control point where
/// the knots are clamped, are one point ([`one_or_two`]). Anything else is not known without
/// searching the curve and is written `.U.`.
fn closed_flag(n: &NurbsCurve<3>) -> Logical {
    let (Some(&first), Some(&last)) = (n.points().first(), n.points().last()) else {
        return Logical::Unknown;
    };
    if !n.knot_vector().is_clamped() {
        return Logical::Unknown;
    }
    let at = parts(n.knot_vector().ends()).map(|t| n.point(t, Approach::Above).ok());
    let [one, two] = one_or_two(turn(Some(first), at), n.points().iter());
    let gap = Point3::from(first).distance(Point3::from(last));
    if gap <= one {
        Logical::True
    } else if gap > two {
        Logical::False
    } else {
        Logical::Unknown
    }
}

/// `[u_closed, v_closed]` of a surface, by [`closed_flag`]'s measure of its lines in that
/// direction, the longest of them (the pin's `BSplineSurface::closure`, which takes the model's
/// tolerance): closed where the bound on how far its two ends are from each other
/// ([`NurbsSurface::cut_gap`]) makes them one. Open where a corner of the net, clamped both ways
/// a point of the surface, and the corner across are two. Anything else is written `.U.`.
fn closed_flags(n: &NurbsSurface<3>) -> [Logical; 2] {
    let net = n.points();
    let (row, col) = (net.nrows().saturating_sub(1), net.ncols().saturating_sub(1));
    let [u, v] = [ParamAxis::U, ParamAxis::V].map(|axis| n.knot_vector(axis));
    let clamped = u.is_clamped() && v.is_clamped();
    let (us, vs) = (parts(u.ends()), parts(v.ends()));
    let ((u0, _), (v0, _)) = (u.ends(), v.ends());
    let at = |s: f64, t: f64| n.point([s, t], [Approach::Above; 2]).ok();
    let inside = us.map(|s| vs.map(|t| at(s, t)));
    let along_u = [0, 1, 2].map(|j| turn(at(u0, vs[j]), [0, 1, 2].map(|i| inside[i][j])));
    let along_v = [0, 1, 2].map(|i| turn(at(us[i], v0), inside[i]));
    [
        (
            ParamAxis::U,
            along_u,
            [[(0, 0), (row, 0)], [(0, col), (row, col)]],
        ),
        (
            ParamAxis::V,
            along_v,
            [[(0, 0), (0, col)], [(row, 0), (row, col)]],
        ),
    ]
    .map(|(axis, turns, across)| {
        let [one, two] = one_or_two(turns.into_iter().fold(0.0, f64::max), net.rows().flatten());
        let apart = |[(i, j), (k, l)]: [(usize, usize); 2]| {
            let corners = net.get(i, j).zip(net.get(k, l));
            corners.is_some_and(|(&a, &b)| Point3::from(a).distance(Point3::from(b)) > two)
        };
        if n.cut_gap(axis).is_some_and(|gap| gap <= one) {
            Logical::True
        } else if clamped && across.into_iter().any(apart) {
            Logical::False
        } else {
            Logical::Unknown
        }
    })
}

/// The STEP curve of an edge's curve, over the same parameter.
pub fn curve(c: &Curve) -> Result<g::Curve, Unwritable> {
    Ok(match c {
        Curve::Line(l) => {
            let d = l.direction();
            let n = d.length();
            g::Curve::Line {
                origin: pt(l.origin()),
                vector: Vector {
                    orientation: arr(d / n),
                    magnitude: n,
                    scale: [1.0; 3],
                },
            }
        }
        Curve::Circle(k) => g::Curve::Circle {
            position: placement(k.frame(), k.sense().sign()),
            radius: k.radius().mm(),
        },
        Curve::Ellipse(k) => {
            let (a, b) = (k.semi_x().mm(), k.semi_y().mm());
            let mut position = placement(k.frame(), k.sense().sign());
            if a >= b {
                g::Curve::Ellipse {
                    position,
                    semi_axis_1: a,
                    semi_axis_2: b,
                }
            } else {
                // `o + a cos t x + b sin t y'` (`y'` the written axis `z' x x`) is
                // `o + b cos s y' + a sin s (-x)` at `s = t - pi/2`: the major axis along `y'`,
                // the same curve in the same direction, so `semi_axis_1 >= semi_axis_2` as readers
                // that take the longer axis first need (the pin turns it the same way).
                let z = *k.frame().z() * k.sense().sign();
                position.ref_direction = Some(arr(z.cross(*k.frame().x())));
                g::Curve::Ellipse {
                    position,
                    semi_axis_1: b,
                    semi_axis_2: a,
                }
            }
        }
        Curve::Parabola(k) => g::Curve::Parabola {
            position: placement(k.frame(), k.sense().sign()),
            focal_dist: k.focal().mm(),
        },
        Curve::Hyperbola(k) => g::Curve::Hyperbola {
            position: placement(k.frame(), k.sense().sign()),
            semi_axis: k.semi_x().mm(),
            semi_imag_axis: k.semi_y().mm(),
        },
        Curve::Nurbs(n) => {
            let full = n.knots();
            let (knots, multiplicities) = distinct(full);
            let points: Vec<[f64; 3]> = n.points().to_vec();
            let closed = closed_flag(n);
            g::Curve::BSpline(Box::new(BSplineCurve {
                degree: n.degree(),
                weights: n.weights().map(<[f64]>::to_vec),
                points,
                knots,
                multiplicities,
                form: CurveForm::Unspecified,
                closed,
                // A straight segment never crosses itself; any other is not known without a search.
                self_intersect: if n.degree() == 1 && n.points().len() == 2 {
                    Logical::False
                } else {
                    Logical::Unknown
                },
                knot_spec: KnotSpec::Unspecified,
            }))
        }
        _ => return Err(Unwritable::Curve),
    })
}

/// The STEP surface of a face's surface, the geometric set of points (the face's `same_sense`
/// carries the normal, [`surface_normal_agrees`]). A cone that narrows along its axis is the
/// cone that widens along the opposite axis, which STEP's positive semi-angle needs.
pub fn surface(s: &Surface) -> Result<g::Surface, Unwritable> {
    Ok(match s {
        Surface::Plane(p) => g::Surface::Plane {
            position: placement(p.frame(), 1.0),
        },
        Surface::Cylinder(c) => g::Surface::Cylinder {
            position: placement(c.frame(), 1.0),
            radius: c.radius().mm(),
        },
        Surface::Sphere(c) => g::Surface::Sphere {
            position: placement(c.frame(), 1.0),
            radius: c.radius().mm(),
        },
        // A horn torus (equal radii) is the degenerate torus's outer part; the plain
        // `TOROIDAL_SURFACE` is a ring torus only, which a reader refuses at `minor >= major`.
        Surface::Torus(c) if c.pole().is_some() => g::Surface::DegenerateTorus {
            position: placement(c.frame(), 1.0),
            major_radius: c.major().mm(),
            minor_radius: c.minor().mm(),
            select_outer: true,
        },
        Surface::Torus(c) => g::Surface::Torus {
            position: placement(c.frame(), 1.0),
            major_radius: c.major().mm(),
            minor_radius: c.minor().mm(),
        },
        Surface::Cone(c) => {
            // The radius at height `h` along the frame's z is `r + k s h`, `s` the sense.
            let slope = c.half_angle() * c.sense().sign();
            g::Surface::Cone {
                position: placement(c.frame(), if slope < 0.0 { -1.0 } else { 1.0 }),
                radius: c.radius().mm(),
                semi_angle: slope.abs(),
            }
        }
        Surface::Nurbs(n) => {
            let net = n.points();
            let (ud, vd) = (n.degree(ParamAxis::U), n.degree(ParamAxis::V));
            let (uk, um) = distinct(n.knots(ParamAxis::U));
            let (vk, vm) = distinct(n.knots(ParamAxis::V));
            let [u_closed, v_closed] = closed_flags(n);
            g::Surface::BSpline(Box::new(BSplineSurface {
                u_degree: ud,
                v_degree: vd,
                points: net.rows().map(<[_]>::to_vec).collect(),
                weights: n.weights().map(|w| w.rows().map(<[_]>::to_vec).collect()),
                u_knots: uk,
                u_multiplicities: um,
                v_knots: vk,
                v_multiplicities: vm,
                form: SurfaceForm::Unspecified,
                u_closed,
                v_closed,
                self_intersect: Logical::Unknown,
                knot_spec: KnotSpec::Unspecified,
            }))
        }
        _ => return Err(Unwritable::Surface),
    })
}

/// Whether the face's natural normal is the written STEP surface's own normal
/// (`∂S/∂u × ∂S/∂v` of STEP's parameters). A plane and a B-spline surface have the same
/// normal in both; every other kind's STEP normal points away from its axis, which is the
/// natural normal of a [`Sense::Forward`] surface only.
pub fn surface_normal_agrees(s: &Surface) -> bool {
    match s {
        Surface::Cylinder(c) => c.sense() == Sense::Forward,
        Surface::Sphere(c) => c.sense() == Sense::Forward,
        Surface::Torus(c) => c.sense() == Sense::Forward,
        Surface::Cone(c) => c.sense() == Sense::Forward,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::float_cmp)]

    use std::sync::Arc;

    use scx_nurbs::KnotVector;
    use scx_nurbs_surface::Net;
    use scx_p21::exchange::Header;
    use scx_p21::part42::read::Reader;
    use scx_p21::units::Units;
    use scx_p21::{Exchange, Writer, part42::write as p42};

    use super::*;

    const MM: Units = Units { len: 1.0, ang: 1.0 };

    fn through(write: impl FnOnce(&mut Writer) -> u64) -> (Exchange, u64) {
        let mut w = Writer::new();
        let id = write(&mut w);
        (Exchange::new(Header::default(), w.finish(None)), id)
    }

    /// A rational NURBS curve is written as the file's B-spline and read back with its
    /// degree, points, weights and knots bit for bit.
    #[test]
    fn a_nurbs_curve_is_written_as_the_b_spline_it_is() {
        let kv = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0]).unwrap();
        let pts = vec![
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, 2.0, 1.0],
            [3.0, 0.0, 1.0],
        ];
        let weights = vec![1.0, 2.0, 1.0, 3.0];
        let c = NurbsCurve::new(kv, pts.clone(), Some(weights.clone())).unwrap();
        let written = curve(&Curve::Nurbs(Arc::new(c))).unwrap();
        let (ex, id) = through(|w| p42::curve(w, &written).unwrap());
        let read = Reader::new(&ex, MM).curve(id).unwrap();
        let g::Curve::BSpline(b) = &*read else {
            panic!("{read:?}")
        };
        assert_eq!(b.degree, 2);
        assert_eq!(b.points, pts);
        assert_eq!(b.weights.as_deref(), Some(&weights[..]));
        assert_eq!(b.knots, vec![0.0, 1.0, 2.0]);
        assert_eq!(b.multiplicities, vec![3, 1, 3]);
        // Clamped, starting and ending at different points: not closed.
        assert_eq!(b.closed, Logical::False);
    }

    /// A profile `(radius, height, weight)` of one Bézier piece turned about z, the angle first or
    /// (`swapped`) second.
    fn turned(profile: &[[f64; 3]], swapped: bool) -> NurbsSurface<3> {
        const HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;
        let around: [[f64; 2]; 9] = [
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
            [-1.0, 1.0],
            [-1.0, 0.0],
            [-1.0, -1.0],
            [0.0, -1.0],
            [1.0, -1.0],
            [1.0, 0.0],
        ];
        let round = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
        let round = KnotVector::new(2, round).unwrap();
        let up = [vec![0.0; profile.len()], vec![1.0; profile.len()]].concat();
        let up = KnotVector::new(profile.len() - 1, up).unwrap();
        let point = |i: usize, j: usize| {
            let ([x, y], [r, z, w]) = (around[i], profile[j]);
            ([r * x, r * y, z], w * if i % 2 == 1 { HALF } else { 1.0 })
        };
        let (n, m) = (around.len(), profile.len());
        let (rows, cols) = if swapped { (m, n) } else { (n, m) };
        let (points, weights) = (0..rows * cols)
            .map(|k| (k / cols, k % cols))
            .map(|(i, j)| if swapped { point(j, i) } else { point(i, j) })
            .unzip();
        let (u, v) = if swapped { (up, round) } else { (round, up) };
        let (points, weights) = (
            Net::new(rows, cols, points).unwrap(),
            Net::new(rows, cols, weights).unwrap(),
        );
        NurbsSurface::new(u, v, points, Some(weights)).unwrap()
    }

    /// A spline surface says where it is closed (the pin's
    /// `exported_spline_surfaces_say_where_they_are_closed`, #34070): a band and a cone round
    /// their axis alone, a ring round it and a lens from the axis out and back both ways, an open
    /// patch nowhere; one whose knots are not clamped does not say.
    #[test]
    fn a_spline_surface_is_written_closed_where_its_ends_meet() {
        use Logical::{False as Open, True as Closed, Unknown};

        let flags = |n: NurbsSurface<3>| {
            let written = surface(&Surface::Nurbs(Arc::new(n))).unwrap();
            let (ex, id) = through(|w| p42::surface(w, &written).unwrap());
            let read = Reader::new(&ex, MM).surface(id).unwrap();
            let g::Surface::BSpline(b) = &*read else {
                panic!("{read:?}")
            };
            [b.u_closed, b.v_closed]
        };
        let band = [[3.0, 0.0, 1.0], [3.0, 5.0, 1.0]];
        assert_eq!(flags(turned(&band, false)), [Closed, Open]);
        assert_eq!(flags(turned(&band, true)), [Open, Closed]);
        let cone = [[0.0, 5.0, 1.0], [3.0, 0.0, 1.0]];
        assert_eq!(flags(turned(&cone, false)), [Closed, Open]);
        let lens = [[0.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 0.0, 1.0]];
        assert_eq!(flags(turned(&lens, false)), [Closed, Closed]);
        let ring = [
            [4.0, 0.0, 1.0],
            [6.0, 0.0, 1.0],
            [6.0, 3.0, 1.0],
            [4.0, 0.0, 1.0],
        ];
        assert_eq!(flags(turned(&ring, false)), [Closed, Closed]);
        let ruled = |u: KnotVector, rim: &[[f64; 2]]| {
            let points = rim
                .iter()
                .flat_map(|&[x, y]| [[x, y, 0.0], [x, y, 1.0]])
                .collect();
            let v = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
            NurbsSurface::new(u, v, Net::new(rim.len(), 2, points).unwrap(), None).unwrap()
        };
        let line = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        assert_eq!(flags(ruled(line, &[[0.0, 0.0], [1.0, 0.0]])), [Open, Open]);
        let uniform = KnotVector::new(3, (0..=10).map(f64::from).collect()).unwrap();
        let square = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
        let wrapped: Vec<[f64; 2]> = square.iter().chain(&square[..3]).copied().collect();
        assert_eq!(flags(ruled(uniform, &wrapped)), [Unknown, Unknown]);
    }

    /// The flag of the rational curve with these poles `(x, y, weight)`, one Bézier piece.
    fn curve_flag(poles: &[[f64; 3]]) -> Logical {
        let ends = [vec![0.0; poles.len()], vec![1.0; poles.len()]].concat();
        let knots = KnotVector::new(poles.len() - 1, ends).unwrap();
        let points = poles.iter().map(|&[x, y, _]| [x, y, 0.0]).collect();
        let weights = poles.iter().map(|&[.., w]| w).collect();
        let c = NurbsCurve::new(knots, points, Some(weights)).unwrap();
        let g::Curve::BSpline(b) = curve(&Curve::Nurbs(Arc::new(c))).unwrap() else {
            panic!("not a spline")
        };
        b.closed
    }

    /// The flags of the wall `height` mm high on that curve, the curve along u and along v: the
    /// curve's own first.
    fn wall_flags(poles: &[[f64; 3]], height: f64) -> [[Logical; 2]; 2] {
        let (n, m) = (poles.len(), 2);
        let ends =
            |n: usize| KnotVector::new(n - 1, [vec![0.0; n], vec![1.0; n]].concat()).unwrap();
        [false, true].map(|swapped| {
            let (rows, cols) = if swapped { (m, n) } else { (n, m) };
            let (points, weights) = (0..rows * cols)
                .map(|k| (k / cols, k % cols))
                .map(|(i, j)| if swapped { (j, i) } else { (i, j) })
                .map(|(i, j)| {
                    let [x, y, w] = poles[i];
                    ([x, y, if j == 0 { 0.0 } else { height }], w)
                })
                .unzip();
            let points = Net::new(rows, cols, points).unwrap();
            let weights = Net::new(rows, cols, weights).unwrap();
            let s = NurbsSurface::new(ends(rows), ends(cols), points, Some(weights)).unwrap();
            let g::Surface::BSpline(b) = surface(&Surface::Nurbs(Arc::new(s))).unwrap() else {
                panic!("not a spline")
            };
            if swapped {
                [b.v_closed, b.u_closed]
            } else {
                [b.u_closed, b.v_closed]
            }
        })
    }

    /// A control point far off with next to no weight makes the net large and the spline not: a
    /// curve of a few millimetres with a pole at 1e12 mm of weight 1e-12 is open for ends 0.25 mm
    /// apart and closed for ends that meet, and so is a wall on it in either direction, which is
    /// open across for a height of 0.25 mm.
    #[test]
    fn a_far_pole_of_little_weight_does_not_close_a_spline() {
        use Logical::{False as Open, True as Closed};

        let far = |end: [f64; 2]| {
            let light = 1e-12;
            [
                [0.0, 0.0, 1.0],
                [1e12, 0.0, light],
                [0.0, 1e12, light],
                [end[0], end[1], 1.0],
            ]
        };
        for (end, want) in [
            ([1.0, 1.0], Open),
            ([0.25, 0.0], Open),
            ([0.0, 0.25], Open),
            ([0.0, 0.0], Closed),
        ] {
            assert_eq!(curve_flag(&far(end)), want, "{end:?}");
            let wall = wall_flags(&far(end), 0.25);
            assert_eq!(wall, [[want, Open]; 2], "{end:?}");
        }
    }

    /// Each direction is measured by its own lines and by no more than the zone: a strip 1e6 mm
    /// long is not closed across for being 1e-7 mm wide, and a curve that goes 1e9 mm out and
    /// back to 1e-4 mm from its start is not closed.
    #[test]
    fn a_long_spline_is_not_closed_by_its_length() {
        use Logical::{False as Open, True as Closed};

        let strip = [[0.0, 0.0, 1.0], [1e6, 0.0, 1.0]];
        assert_eq!(wall_flags(&strip, 1e-7), [[Open; 2]; 2]);
        let loops = |gap: f64| {
            [
                [0.0, 0.0, 1.0],
                [1e9, 0.0, 1.0],
                [0.0, 1e9, 1.0],
                [gap, 0.0, 1.0],
            ]
        };
        assert_eq!(curve_flag(&loops(1e-4)), Open);
        assert_eq!(wall_flags(&loops(1e-4), 1.0), [[Open; 2]; 2]);
        assert_eq!(curve_flag(&loops(0.0)), Closed);
        assert_eq!(wall_flags(&loops(0.0), 1.0), [[Closed, Open]; 2]);
    }

    /// Where a spline lies says nothing of its ends: a strip round a square and its rim, the end
    /// `gap` mm short of the start, are open for a gap of 1e-6 mm at the origin and three
    /// kilometres off, closed for none, and do not say where the gap is a rounding of so large a
    /// coordinate.
    #[test]
    fn a_spline_far_from_the_origin_is_closed_only_where_its_ends_meet() {
        use Logical::{False as Open, True as Closed, Unknown};

        let turn = vec![0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0];
        let turn = KnotVector::new(1, turn).unwrap();
        let up = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        // One unit in the last place of 3e6.
        let rounding = 3e6_f64.next_up() - 3e6;
        for (off, gap, want) in [
            (0.0, 0.0, Closed),
            (0.0, 1e-6, Open),
            (0.0, rounding, Open),
            (3e6, 0.0, Closed),
            (3e6, 1e-6, Open),
            (3e6, rounding, Unknown),
            (-3e6, 1e-6, Open),
        ] {
            let what = format!("{gap} mm at {off} mm");
            let ring = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [gap, 0.0]];
            let ring = ring.map(|[x, y]| [off + x, off + y]);
            assert_eq!(ring[4][0] - ring[0][0] > 0.0, gap > 0.0, "{what}");
            let rim: Vec<[f64; 3]> = ring.iter().map(|&[x, y]| [x, y, off]).collect();
            let rim = NurbsCurve::new(turn.clone(), rim, None).unwrap();
            let g::Curve::BSpline(rim) = curve(&Curve::Nurbs(Arc::new(rim))).unwrap() else {
                panic!("not a spline")
            };
            assert_eq!(rim.closed, want, "{what}");
            let strip = ring
                .iter()
                .flat_map(|&[x, y]| [0.0, 5.0].map(|z| [x, y, off + z]));
            let strip = Net::new(5, 2, strip.collect()).unwrap();
            let strip = NurbsSurface::new(turn.clone(), up.clone(), strip, None).unwrap();
            let g::Surface::BSpline(strip) = surface(&Surface::Nurbs(Arc::new(strip))).unwrap()
            else {
                panic!("not a spline")
            };
            assert_eq!([strip.u_closed, strip.v_closed], [want, Open], "{what}");
        }
    }

    /// An ellipse whose semi-axis along the frame's y is the longer is written with the longer
    /// first (the major axis as the reference direction), on the same curve in the same
    /// direction: written parameter `s` is the curve's `t = s + pi / 2`.
    #[test]
    fn a_tall_ellipse_is_written_major_axis_first_on_the_same_curve() {
        use scx_curve::Ellipse;
        use scx_num::fmath;
        use scx_num::frame::Sense;
        use scx_num::units::Length;

        for sense in [Sense::Forward, Sense::Reversed] {
            let frame = Frame::new(
                Point3::new(1.0, 2.0, 3.0),
                Vec3::new(0.0, 1.0, 1.0),
                Vec3::new(1.0, 0.0, 0.0),
            )
            .unwrap();
            let e = Ellipse::new(frame, Length::from_mm(1.0), Length::from_mm(3.0), sense).unwrap();
            let g::Curve::Ellipse {
                position,
                semi_axis_1,
                semi_axis_2,
            } = curve(&Curve::Ellipse(e)).unwrap()
            else {
                panic!("not an ellipse")
            };
            assert_eq!((semi_axis_1, semi_axis_2), (3.0, 1.0));
            let (o, z, x) = (
                position.origin,
                position.axis.unwrap(),
                position.ref_direction.unwrap(),
            );
            let y = [
                z[1] * x[2] - z[2] * x[1],
                z[2] * x[0] - z[0] * x[2],
                z[0] * x[1] - z[1] * x[0],
            ];
            for s in [0.0, 0.7, 2.0, 4.1] {
                let (c, sn) = (fmath::cos(s), fmath::sin(s));
                let written: Vec<f64> = (0..3)
                    .map(|i| o[i] + semi_axis_1 * c * x[i] + semi_axis_2 * sn * y[i])
                    .collect();
                let q = Curve::Ellipse(e).point(s + core::f64::consts::FRAC_PI_2);
                let own = [q.x, q.y, q.z];
                for i in 0..3 {
                    assert!(
                        (written[i] - own[i]).abs() < 1e-12,
                        "{sense:?} {s}: {written:?} {own:?}"
                    );
                }
            }
        }
    }

    /// A NURBS surface likewise, its net in rows along u.
    #[test]
    fn a_nurbs_surface_is_written_as_the_b_spline_it_is() {
        let ku = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        let kv = KnotVector::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0]).unwrap();
        let pts: Vec<[f64; 3]> = (0..6)
            .map(|k| [f64::from(k / 3), f64::from(k % 3), f64::from(k)])
            .collect();
        let n = NurbsSurface::new(ku, kv, Net::new(2, 3, pts.clone()).unwrap(), None).unwrap();
        let written = surface(&Surface::Nurbs(Arc::new(n))).unwrap();
        let (ex, id) = through(|w| p42::surface(w, &written).unwrap());
        let read = Reader::new(&ex, MM).surface(id).unwrap();
        let g::Surface::BSpline(b) = &*read else {
            panic!("{read:?}")
        };
        assert_eq!((b.u_degree, b.v_degree), (1, 1));
        assert_eq!(b.points.len(), 2);
        assert_eq!(b.points[1][2], pts[5]);
        assert_eq!(b.v_knots, vec![0.0, 1.0, 2.0]);
        assert_eq!(b.v_multiplicities, vec![2, 1, 2]);
    }
}

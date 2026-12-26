// Written for solidcorex. Apache-2.0.
//! Two nets on either side of a plane that holds the edges they share (issue 610).
//!
//! A round cut off along its middle plane, against its mirror image: the two meet along a
//! ridge, and where the ridge dies out in a point the faces close to one tangent plane and the
//! joint runs on smooth. Beside that point no band can be proved (across the smooth joint one
//! face's partial turns through the ridge's direction), and the search refuses the pair there.
//! Or one round parted along one of its arcs, a smooth joint in the arc's own plane, whose bands
//! are not proved where a part is narrow. Yet each face stays on its own side of the plane, and
//! the crease proof ([`super`]) reads only a direction and an enclosure of the heights the faces'
//! common points can have along it.
//!
//! **Heights.** Let `n` be the plane's normal (any vector: a choice of method), `A` and `B` the
//! hulls of `n . P` over the two nets' control points. The weights are positive, so `n . S(x)`
//! lies in `A` and `n . S'(y)` in `B`, and a common point `S(x) = S'(y)` has its height in
//! `R`, the part `A` and `B` share. Two nets on either side of the plane leave an `R` as narrow
//! as the rounding of their control points. Where the one runs past the plane farther on (a part
//! of its net outside its face), `R` still ends at the plane on the other's side.
//!
//! **The proof** is the crease's on the one net, each cell apart from `R`, at an end, outside the
//! face or beside an edge. Five things are read otherwise:
//!
//! - **Aside** is a cell whose image is clear of the hull of the other net's control points, by a
//!   plane between the two ([`clear_of`]): where the shared edge is a part of a side of the net,
//!   the side runs on in the plane, and there no height tells the cells from the other face.
//! - `h(p(t))` is enclosed on the net itself, over the box of the edge's pcurve `p` (along a side
//!   of the net from the control points of that side, [`beside_a_side`]): the edge's recorded
//!   accuracy says how far the image is from the edge in space, and is far more than the image
//!   leaves the plane by.
//! - What bounds `s (n . J d)`, the crease's `e`. For a common point `x = p(t) + s d` it is
//!   `h(x) - h(p(t))` and lies in `R - h(p)`; and `s` lies in the cell's box less the pcurve's
//!   along `d`, so it lies in that times the climb. `e` is the most in both. Along a side of the
//!   net `s` has one sign: where the heights fall away from the plane into the net, `e` is a
//!   rounding, however far past the plane `R` reaches.
//! - The direction `d` is the chart's own axis across the pcurve, so that a cell in the corner
//!   of the box is bracketed by an edge along the box's side to the last bit.
//! - The range `T` is found by halving, not by widening about the nearest node: the ridge's
//!   pcurve leaves its end with a speed of any size.
//!
//! Either net may take the cells, and the second is tried where the first leaves one undecided. A
//! net that `R` reaches into by the allowance or more both ways from an edge is not tried: no cell
//! beside that edge would be decided.
//!
//! Past either end of `T` a cell may run by the rounding of the box ("Past an end"); the argument
//! there reads only that `l(p(ta))` and `l(p(tb))` bracket the cell but for `m`.

use std::collections::BTreeMap;

use scx_brep::{EdgeId, EdgeShape, Face, FaceId};
use scx_num::budget::Budget;
use scx_num::extent2d::Extent2d;
use scx_num::interval::Ivl;
use scx_num::vector2d::Vec2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs_surface::{NurbsSurface, ParamAxis};
use scx_surface::{AlongKept, Surface};

use super::{Crease, Kept, MAX_CELLS, cells, held, image_of, net_of};

/// How many even points of each shared edge the plane is read from.
const POINTS: u32 = 8;

/// The most steps toward the other net's hull before a cell is left as not aside.
const STEPS: u32 = 16;

/// How often the edge's range is halved to find the parameters that bracket a cell: past the
/// digits of a parameter, so that the last step is a rounding wide.
const HALVINGS: u32 = 80;

/// Whether `faces`, two nets which share the edges `shared`, lie on either side of a plane
/// through those edges and are proved to meet along them alone, within `allowed` (module doc);
/// false for any other pair and wherever a cell is left undecided. `budget` is charged the work
/// whether the pair is decided or not.
pub(in crate::cross) fn halves_clean<'a>(
    faces: [Face<'a>; 2],
    shared: &[EdgeId],
    allowed: f64,
    zone: f64,
    kept: &mut BTreeMap<FaceId, Kept<'a>>,
    budget: &mut Budget,
) -> bool {
    if shared.is_empty() || allowed.is_nan() || allowed <= 0.0 {
        return false;
    }
    let [a, b] = faces;
    clean_on([a, b], shared, allowed, zone, kept, budget)
        || clean_on([b, a], shared, allowed, zone, kept, budget)
}

/// [`halves_clean`] with the cells on the first face.
fn clean_on<'a>(
    [face, other]: [Face<'a>; 2],
    shared: &[EdgeId],
    allowed: f64,
    zone: f64,
    kept: &mut BTreeMap<FaceId, Kept<'a>>,
    budget: &mut Budget,
) -> bool {
    let (Some(net), Some(far)) = (net_of(face.surface()), net_of(other.surface())) else {
        return false;
    };
    let Some(n) = plane_of(face, shared) else {
        return false;
    };
    let (Some(a), Some(b), Some(uv)) = (heights(net, n), heights(far, n), face.uv_box()) else {
        return false;
    };
    let (lo, hi) = (a.lo.max(b.lo), a.hi.min(b.hi));
    if lo.is_nan() || hi.is_nan() || lo > hi {
        return false;
    }
    let r = Ivl::new(lo, hi);
    // a blend is read as the net it is exactly
    let own;
    let surface = match face.surface() {
        Surface::Procedural(p) => {
            let Some(n) = p.exact_shared_net() else {
                return false;
            };
            own = Surface::Nurbs(n.clone());
            &own
        }
        s => s,
    };
    let creases: Option<Vec<Crease<'_>>> = shared
        .iter()
        .map(|&e| {
            let image = image_of(face, e, zone, budget)?;
            let (t0, t1) = image.span;
            let p = image.pcurve.enclose_over(t0, t1);
            let over = Extent2d::from_bounds(p.x.lo, p.y.lo, p.x.hi, p.y.hi)?;
            let on = surface.along(n, over)?;
            let on = beside_a_side(net, n, over, [on.du, on.dv]).unwrap_or(on.range);
            let rise = r - on;
            // Past the allowance both ways, no cell beside the edge is decided.
            (rise.is_finite() && (-rise.lo).min(rise.hi) < allowed).then(|| Crease {
                pcurve: image.pcurve,
                span: image.span,
                acc: image.acc,
                rise,
                ends: [t0, t1].map(|t| image.curve.enclose_over(t, t)),
                nodes: Vec::new(),
            })
        })
        .collect();
    let Some(creases) = creases else {
        return false;
    };
    let mut decide = |along: &mut AlongKept<'_>| {
        cells(
            face,
            surface,
            along,
            uv,
            (n, r),
            |image| clear_of(far, image),
            &creases,
            beside,
            allowed,
            MAX_CELLS,
            budget,
        )
    };
    if matches!(face.surface(), Surface::Procedural(_)) {
        decide(&mut AlongKept::new(surface))
    } else {
        let kept = kept.entry(face.id());
        decide(&mut kept.or_insert_with(|| Kept::new(face.surface())).along)
    }
}

/// Whether the box `image` is proved clear of the hull of the net's control points, which holds the
/// net (its weights are positive, [`heights`]): some direction reads every control point below the
/// whole box. The direction is the one from the hull's point nearest the box's middle, found by
/// Gilbert's steps (E. G. Gilbert, *SIAM J. Control* 4 (1966): the farthest control point along
/// the direction, then the nearest point of the segment to it). A choice of method, the proof
/// reads any direction; a box left unproved is only not aside.
fn clear_of(net: &NurbsSurface<3>, image: &[Ivl; 3]) -> bool {
    let points = net.points().points();
    let mid = Point3::from(image.map(Ivl::mid));
    let Some(mut near) = points.first().copied().map(Point3::from) else {
        return false;
    };
    for _ in 0..STEPS {
        let a = mid - near;
        let over = |p: [Ivl; 3]| {
            let [x, y, z] = p;
            Ivl::from(a.x) * x + Ivl::from(a.y) * y + Ivl::from(a.z) * z
        };
        let Some((most, far)) = points
            .iter()
            .map(|&p| (over(p.map(Ivl::from)).hi, Point3::from(p)))
            .max_by(|p, q| p.0.total_cmp(&q.0))
        else {
            return false;
        };
        if most < over(*image).lo {
            return true;
        }
        let step = far - near;
        let along = a.dot(step) / step.dot(step);
        if along.is_nan() || along <= 0.0 {
            return false;
        }
        near = near + step * along.min(1.0);
    }
    false
}

/// The hull of `n . P` over the net's control points `P`; `None` where a weight is not positive.
fn heights(net: &NurbsSurface<3>, n: Vec3) -> Option<Ivl> {
    let positive = |w: &f64| *w > 0.0;
    if net
        .weights()
        .is_some_and(|w| !w.points().iter().all(positive))
    {
        return None;
    }
    let [x, y, z] = [n.x, n.y, n.z].map(Ivl::from);
    let at = |p: &[f64; 3]| x * Ivl::from(p[0]) + y * Ivl::from(p[1]) + z * Ivl::from(p[2]);
    let all = net.points().points().iter().map(at).reduce(Ivl::hull)?;
    all.is_finite().then_some(all)
}

/// An enclosure of the heights over the box `over` of a pcurve that runs along a side of the net's
/// domain, `slopes` those of the heights over that box: the hull of the heights of the control
/// points along the side, on which the surface is the curve of those points, and as far again as
/// the heights change over the way from the side. `None` for a net that does not end on its
/// control points.
///
/// The box itself says little here: its image leans across the world's axes, and an enclosure
/// axis by axis is as wide as the edge is long.
fn beside_a_side(net: &NurbsSurface<3>, n: Vec3, over: Extent2d, slopes: [Ivl; 2]) -> Option<Ivl> {
    let [du, dv] = slopes;
    let domain = net.domain();
    let along_v = over.x_length() < over.y_length();
    let (axis, slope, [lo, hi], [from, to]) = if along_v {
        (
            ParamAxis::U,
            du,
            [over.x_min(), over.x_max()],
            [domain.x_min(), domain.x_max()],
        )
    } else {
        (
            ParamAxis::V,
            dv,
            [over.y_min(), over.y_max()],
            [domain.y_min(), domain.y_max()],
        )
    };
    if !net.knot_vector(axis).is_clamped() {
        return None;
    }
    let first = lo - from < to - hi;
    let side = Ivl::from(if first { from } else { to });
    let points = net.points();
    let last = if along_v {
        points.nrows()
    } else {
        points.ncols()
    }
    .checked_sub(1)?;
    let k = if first { 0 } else { last };
    let [x, y, z] = [n.x, n.y, n.z].map(Ivl::from);
    let at = |p: &[f64; 3]| x * Ivl::from(p[0]) + y * Ivl::from(p[1]) + z * Ivl::from(p[2]);
    let row = if along_v {
        points.row(k)?.iter().map(at).reduce(Ivl::hull)?
    } else {
        points.column(k)?.map(at).reduce(Ivl::hull)?
    };
    Some(row + (Ivl::new(lo, hi) - side) * slope)
}

/// A unit normal of the plane through points of the shared edges: one end, the point farthest
/// from it, and the point farthest from the line through both (choices of method). `None` where
/// the edges run along one line, which many planes hold.
fn plane_of(face: Face<'_>, shared: &[EdgeId]) -> Option<Vec3> {
    let mut points: Vec<Point3> = Vec::new();
    for u in face.uses().filter(|u| shared.contains(&u.edge().id())) {
        let edge = u.edge();
        let EdgeShape::Curve { curve, interval } = edge.shape() else {
            return None;
        };
        let (t0, t1) = (interval.min(), interval.max());
        points.extend((0..=POINTS).map(|k| {
            let s = f64::from(k) / f64::from(POINTS);
            curve.point(t0 + (t1 - t0) * s)
        }));
    }
    let farthest = |by: &dyn Fn(Point3) -> f64| {
        points
            .iter()
            .copied()
            .max_by(|&p, &q| by(p).total_cmp(&by(q)))
    };
    let from = *points.first()?;
    let line = farthest(&|p| (p - from).length())? - from;
    let n = (farthest(&|p| (p - from).cross(line).length())? - from).cross(line);
    let len = n.length();
    let least = f64::EPSILON.sqrt() * line.length() * line.length();
    (len.is_finite() && len > least).then(|| n / len)
}

/// [`super::beside`] with the direction, the range and the rise of the module doc.
fn beside(surface: &Surface, c: &Crease<'_>, cell: Extent2d, n: Vec3, allowed: f64) -> bool {
    let (t0, t1) = c.span;
    let whole = c.pcurve.enclose_over(t0, t1);
    let across_u = whole.x.hi - whole.x.lo < whole.y.hi - whole.y.lo;
    let [u, v] = [
        Ivl::new(cell.x_min(), cell.x_max()),
        Ivl::new(cell.y_min(), cell.y_max()),
    ];
    let (d, Ivl { lo, hi }) = if across_u {
        (Vec2::new(1.0, 0.0), v)
    } else {
        (Vec2::new(0.0, 1.0), u)
    };
    let at = |t: f64| {
        let p = c.pcurve.enclose_over(t, t);
        if across_u { p.y } else { p.x }
    };
    let rising = at(t0).mid() <= at(t1).mid();
    // The last parameter from the edge's low side proved at or below `lo`, and the last from its
    // high side proved at or above `hi`; the end itself where none is.
    let (low_end, high_end) = if rising { (t0, t1) } else { (t1, t0) };
    let last = |from: f64, to: f64, holds: &dyn Fn(f64) -> bool| {
        let (mut yes, mut no) = (from, to);
        for _ in 0..HALVINGS {
            let mid = f64::midpoint(yes, no);
            if holds(mid) {
                yes = mid;
            } else {
                no = mid;
            }
        }
        yes
    };
    let ta = last(low_end, high_end, &|t| at(t).hi <= lo);
    let tb = last(high_end, low_end, &|t| at(t).lo >= hi);
    let past = (Ivl::from(at(ta).hi) - Ivl::from(lo))
        .hi
        .max((Ivl::from(hi) - Ivl::from(at(tb).lo)).hi)
        .max(0.0);
    let (ta, tb) = (ta.min(tb), ta.max(tb));
    if !past.is_finite() || ta >= tb {
        return false;
    }
    let p = c.pcurve.enclose_over(ta, tb);
    let s = if across_u { u - p.x } else { v - p.y };
    let rise = |climb: Ivl, beyond: Option<Ivl>| {
        let room = beyond.map_or(c.rise, |b| c.rise + Ivl::new(-b.hi, b.hi));
        let by = s * climb;
        // None of the heights left: no common point is in the cell.
        let (lo, hi) = (room.lo.max(by.lo), room.hi.min(by.hi));
        Ivl::from(if lo > hi { 0.0 } else { lo.abs().max(hi.abs()) })
    };
    held(surface, c, cell, (ta, tb), n, (d, past), rise, allowed)
}

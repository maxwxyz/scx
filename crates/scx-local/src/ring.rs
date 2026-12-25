// Written for solidcorex. Apache-2.0.
//! A whole cylinder wall between two planes square to its axis, moved along its outward
//! normal by one Boolean with the ring between its old and new radii (the pin's
//! `local_operation::offset_complete_cylinder` with `wall_heights`, #27064).
//!
//! Moving such a wall changes no connection of the body in itself: its two rims stay circles
//! on the same planes, and its loop is its two rims and its seam. So the result is the body
//! with the ring added (the move adds material) or taken away (it removes material), which the
//! Boolean builds exactly, imprinting the ring on any face it meets, without the general
//! move's intersections over the whole body. Where the ring reaches another feature (a second
//! pin the grown one now overlaps, #25285), the Boolean joins them as the move asks.
//!
//! The route is chosen by geometry before anything is built ([`choose`]): `None` sends the
//! face to the general move. It is taken where
//!
//! 1. the face is a cylinder, its one loop made of seam uses and one whole-turn circle at each
//!    of two heights on its axis (centre on the axis, square to it, of the wall's radius,
//!    within the tolerance), and every face across a rim is a plane;
//! 2. the face has solid on one side, which says whether it bounds a boss (outward normal
//!    away from the axis) or a hole;
//! 3. the new radius is past the tolerance, and differs from the old by more than it (a move
//!    within the tolerance leaves no ring to build).
//!
//! The pin proves each rim's plane square to the axis bit for bit on its stored numbers
//! (`fixed_rim_plane`), because its tool's caps are built from those numbers; scx's Boolean
//! meets coplanar faces within the resolution, so the rims are read within the tolerance, as
//! the draft's contraction reads them ([`crate::draft`]).
//!
//! **A wall that holes cut into arcs** ([`choose_cut`], the pin's `cut_cylinder_wall`, #38370:
//! screw holes on a bore's rim). While the moved wall still crosses the holes, the general move
//! trims each arc to them. Past a hole it meets that hole nowhere, and the edges between them
//! vanish. The result is still the ring's: taken away, or added less the holes, which go on
//! through what is added. The pin asks this only after its general move refused; here it is
//! chosen by where the holes stand. Every arc of the wall must move: at each end the arcs asked and
//! the holes' own spans, each where it lies, have to cover the whole turn ([`Span::cover`]; holes may
//! overlap, so their lengths say nothing). Material added is less every hole that goes on through
//! it, so where holes overlap their own walls must meet nothing but each other, the arcs and the two end planes.

use core::f64::consts::{PI, TAU};

use scx_boolean::{BooleanError, BooleanOp};
use scx_brep::op::{Cx, Done, Report};
use scx_brep::{Brep, EdgeId, EdgeShape, Entity, FaceId, Operand, Origin};
use scx_curve::Curve;
use scx_make::Turn;
use scx_num::fmath::{acos, atan2};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs_surface::ParamAxis;
use scx_planar::{Region, Segment};
use scx_surface::{Cylinder, Surface};

use crate::NoItems;
use crate::draft::contract::{Round, outward};
use crate::draft::out_side;
use crate::error::{LocalDefect, LocalError, LocalRefusal};
use crate::wedge::operand_as;

/// The ring route for one wall, chosen ([`choose`]).
#[derive(Debug, Clone)]
pub struct Ring {
    /// The wall's faces: one, or the arcs holes cut it into.
    faces: Vec<FaceId>,
    axis: Round,
    /// The wall's end heights on its axis, low first.
    heights: [f64; 2],
    /// The wall's rims at each end height.
    rims: [Vec<EdgeId>; 2],
    /// The holes along the wall that the ring is cut by where it is added.
    holes: Vec<Cylinder>,
    /// The old and the new radius.
    radii: [f64; 2],
    /// The wall's surface at the new radius: the old cylinder's offset.
    surface: Surface,
    /// The ring's meridian, (radius, height) between the two radii, and the frame it turns in.
    meridian: Region,
    frame: Frame,
    /// Whether the move adds material (the ring is united with the body) rather than taking
    /// it away: the distance's sign.
    adds: bool,
}

/// The ring route for moving `face` of `body` by `distance` along its outward normal
/// (negative: into the material), or `None` where it is not taken (module docs).
///
/// # Errors
///
/// [`LocalRefusal::NoFace`] for a face the body does not have.
pub fn choose(body: &Brep, face: FaceId, distance: Length) -> Result<Option<Ring>, LocalError> {
    let d = distance.mm();
    if !d.is_finite() || d == 0.0 {
        return Ok(None);
    }
    let tol = body.resolution().xsect().mm();
    let f = body.face(face).ok_or(LocalRefusal::NoFace(face))?;
    let Surface::Cylinder(cyl) = f.surface() else {
        return Ok(None);
    };
    let Some(axis) = Round::of(f.surface()) else {
        return Ok(None);
    };
    if f.loops().len() != 1 {
        return Ok(None);
    }
    // 1. Seams and one whole rim at each of two heights (the pin's `wall_heights`).
    let r_old = cyl.radius().mm();
    let mut rims: Vec<(f64, EdgeId)> = Vec::new();
    let mut seam = false;
    for u in f.uses() {
        let e = u.edge();
        if e.fins().all(|fin| fin.face == face) {
            seam = true;
            continue;
        }
        let EdgeShape::Curve {
            curve: Curve::Circle(c),
            interval,
        } = e.shape()
        else {
            return Ok(None);
        };
        let centre = c.frame().origin();
        let h = (centre - axis.o).dot(axis.z);
        let off = ((centre - axis.o) - axis.z * h).length();
        let tilt = c.frame().z().as_vec().cross(axis.z).length();
        let r = c.radius().mm();
        let Some(period) = c.domain().period() else {
            return Ok(None);
        };
        let whole = ((interval.max() - interval.min()) / period - 1.0).abs() * TAU * r <= tol;
        let planes = e.fins().all(|fin| {
            fin.face == face
                || body
                    .face(fin.face)
                    .is_some_and(|g| matches!(g.surface(), Surface::Plane(_)))
        });
        if !(off <= tol && tilt * r <= tol && (r - r_old).abs() <= tol && whole && planes) {
            return Ok(None);
        }
        rims.push((h, e.id()));
    }
    rims.sort_by(|a, b| a.0.total_cmp(&b.0));
    // One rim edge at each end, so each old rim's lineage goes to the one new rim that
    // replaces it; a rim split into arcs moves the general way (the pin's `old_rims` check).
    let [(lo, low_rim), (hi, high_rim)] = rims.as_slice() else {
        return Ok(None);
    };
    if !(seam && hi - lo > tol) {
        return Ok(None);
    }
    // 2. The side the material is on: a boss's outward normal points away from the axis.
    let Some(out) = out_side(body, face)? else {
        return Ok(None);
    };
    let boss = out * outward(f.surface(), axis) > 0.0;
    // 3. The new radius.
    let r_new = if boss { r_old + d } else { r_old - d };
    if !(r_new > tol && (r_new - r_old).abs() > tol) {
        return Ok(None);
    }
    Ok(ring(
        body,
        (*cyl, axis),
        vec![face],
        [(*lo, vec![*low_rim]), (*hi, vec![*high_rim])],
        [r_old, r_new],
        d > 0.0,
    ))
}

/// The ring between `radii` (the old and the new) of the wall `wall`, or `None` where its
/// meridian is no region.
fn ring(
    body: &Brep,
    (cyl, axis): (Cylinder, Round),
    faces: Vec<FaceId>,
    [(lo, low), (hi, high)]: [(f64, Vec<EdgeId>); 2],
    radii: [f64; 2],
    adds: bool,
) -> Option<Ring> {
    let [r_old, r_new] = radii;
    let new = Cylinder::new(*cyl.frame(), Length::from_mm(r_new), cyl.sense()).ok()?;
    // The ring's meridian, in the plane of the axis and the wall's frame x: (radius, height).
    // The revolve turns it about its frame's y axis: y along the wall's axis.
    let (inner, outer) = (r_old.min(r_new), r_old.max(r_new));
    let corners = [
        Point2::new(inner, lo),
        Point2::new(outer, lo),
        Point2::new(outer, hi),
        Point2::new(inner, hi),
    ];
    let segments: Vec<Segment> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(&p, &q)| Segment::line(p, q))
        .collect();
    let meridian = Region::new(segments, Vec::new(), body.resolution()).ok()?;
    let x = cyl.frame().x().as_vec();
    let frame = Frame::new(axis.o, x.cross(axis.z), x)?;
    Some(Ring {
        faces,
        axis,
        heights: [lo, hi],
        rims: [low, high],
        holes: Vec::new(),
        radii,
        surface: Surface::Cylinder(new),
        meridian,
        frame,
        adds,
    })
}

/// The ring route for moving `faces`, all the arcs that holes along a cylinder wall cut it into,
/// by `distance` along their outward normal, where the moved wall is past one of the holes
/// (module docs); `None` where it is not taken: a face that is no such arc, an arc of the wall
/// not among `faces`, a moved wall that crosses every hole, which the general move trims, or one
/// that only touches a hole, which would leave a hair between them.
///
/// # Errors
///
/// [`LocalRefusal::NoFace`] for a face the body does not have.
pub fn choose_cut(
    body: &Brep,
    faces: &[FaceId],
    distance: Length,
) -> Result<Option<Ring>, LocalError> {
    let d = distance.mm();
    let tol = body.resolution().xsect().mm();
    let Some(&first) = faces.first() else {
        return Ok(None);
    };
    let Surface::Cylinder(cyl) = body
        .face(first)
        .ok_or(LocalRefusal::NoFace(first))?
        .surface()
    else {
        return Ok(None);
    };
    let Some(axis) = Round::of(&Surface::Cylinder(*cyl)) else {
        return Ok(None);
    };
    let r_old = cyl.radius().mm();
    let mut boss = None;
    let (x, y) = (cyl.frame().x().as_vec(), cyl.frame().y().as_vec());
    let turn = |v: Vec3| atan2(v.dot(y), v.dot(x));
    let mut rims: Vec<(f64, EdgeId, Span)> = Vec::new();
    let mut sides: Vec<[f64; 2]> = Vec::new();
    let mut holes: Vec<Cylinder> = Vec::new();
    let mut hole_walls: Vec<FaceId> = Vec::new();
    for &f in faces {
        let face = body.face(f).ok_or(LocalRefusal::NoFace(f))?;
        let Surface::Cylinder(c) = face.surface() else {
            return Ok(None);
        };
        if face.loops().len() != 1
            || !along(c, axis, 0.0, tol)
            || (c.radius().mm() - r_old).abs() > tol
        {
            return Ok(None);
        }
        let Some(out) = out_side(body, f)? else {
            return Ok(None);
        };
        let away = out * outward(face.surface(), axis) > 0.0;
        if *boss.get_or_insert(away) != away {
            return Ok(None);
        }
        for u in face.uses() {
            let e = u.edge();
            let mut others = e.fins().map(|fin| fin.face).filter(|&g| g != f);
            let (Some(g), None) = (others.next(), others.next()) else {
                return Ok(None);
            };
            let Some(g) = body.face(g) else {
                return Ok(None);
            };
            let height = |p: Point3| (p - axis.o).dot(axis.z);
            let ends = [height(e.start().point()), height(e.end().point())];
            let EdgeShape::Curve { curve, interval } = e.shape() else {
                return Ok(None);
            };
            match (curve, g.surface()) {
                (Curve::Circle(c), Surface::Plane(_)) => {
                    let tilt = c.frame().z().as_vec().cross(axis.z).length();
                    let Some(period) = c.domain().period() else {
                        return Ok(None);
                    };
                    if tilt * r_old > tol {
                        return Ok(None);
                    }
                    let middle = c.point(0.5 * (interval.min() + interval.max()));
                    let span = Span {
                        middle: turn(middle - axis.o),
                        half: (interval.max() - interval.min()) / period * PI,
                    };
                    rims.push((0.5 * (ends[0] + ends[1]), e.id(), span));
                }
                (Curve::Line(_), Surface::Cylinder(hole)) => {
                    sides.push([ends[0].min(ends[1]), ends[0].max(ends[1])]);
                    if faces.contains(&g.id()) {
                        continue;
                    }
                    // The hole's own wall: parallel, its material outside it. The bore's own wall
                    // going on in a face not asked leaves the turn uncovered below.
                    let (Some(there), Some(round)) =
                        (out_side(body, g.id())?, Round::of(g.surface()))
                    else {
                        return Ok(None);
                    };
                    if round.z.cross(axis.z).length() * r_old > tol
                        || there * outward(g.surface(), round) > 0.0
                    {
                        return Ok(None);
                    }
                    let same = |h: &Cylinder| {
                        (h.radius().mm() - hole.radius().mm()).abs() <= tol
                            && along(h, round, 0.0, tol)
                    };
                    if !holes.iter().any(same) {
                        holes.push(*hole);
                    }
                    if !hole_walls.contains(&g.id()) {
                        hole_walls.push(g.id());
                    }
                }
                _ => return Ok(None),
            }
        }
    }
    // Every rim at one of two heights, every side from one to the other.
    let lo = rims.iter().fold(f64::INFINITY, |a, r| a.min(r.0));
    let hi = rims.iter().fold(f64::NEG_INFINITY, |a, r| a.max(r.0));
    let whole = |[a, b]: &[f64; 2]| (a - lo).abs() <= tol && (b - hi).abs() <= tol;
    if holes.is_empty() || hi - lo <= tol || !sides.iter().all(whole) {
        return Ok(None);
    }
    let (mut low, mut high) = (Vec::new(), Vec::new());
    let mut arcs = [Vec::new(), Vec::new()];
    for (h, e, span) in rims {
        let [at_low, at_high] = &mut arcs;
        if (h - lo).abs() <= tol {
            low.push(e);
            at_low.push(span);
        } else if (h - hi).abs() <= tol {
            high.push(e);
            at_high.push(span);
        } else {
            return Ok(None);
        }
    }
    let r_new = if boss == Some(true) {
        r_old + d
    } else {
        r_old - d
    };
    if !(r_new > tol && (r_new - r_old).abs() > tol) {
        return Ok(None);
    }
    let mut passed = false;
    let mut cuts = Vec::new();
    for hole in &holes {
        let away = hole.frame().origin() - axis.o;
        let c = (away - axis.z * away.dot(axis.z)).length();
        let r = hole.radius().mm();
        // The part of the wall's turn in this hole, at either end.
        let cosine = (r_old * r_old + c * c - r * r) / (2.0 * r_old * c);
        if cosine.is_nan() || cosine.abs() >= 1.0 {
            return Ok(None);
        }
        cuts.push(Span {
            middle: turn(away),
            half: acos(cosine),
        });
        let (near, far) = ((c - r).abs(), c + r);
        if (near - r_new).abs() <= tol || (far - r_new).abs() <= tol {
            return Ok(None);
        }
        passed |= r_new < near || r_new > far;
    }
    let covered = arcs.iter().all(|a| Span::cover(a, &cuts, tol / r_old));
    // Of a hole or slot that opens into one hole alone, no part lies in the wall's old round and out
    // of that hole; where two holes overlap, a third can show past them and reach in between them.
    let hidden = d > 0.0
        && Span::any_overlap(&cuts, tol / r_old)
        && !only_these(body, &hole_walls, faces, &holes, (axis, [lo, hi]), tol);
    if !passed || !covered || hidden {
        return Ok(None);
    }
    let mut made = ring(
        body,
        (*cyl, axis),
        faces.to_vec(),
        [(lo, low), (hi, high)],
        [r_old, r_new],
        d > 0.0,
    );
    if let Some(ring) = &mut made
        && ring.adds
    {
        ring.holes = holes;
    }
    Ok(made)
}

/// A stretch of a wall's turn: the angle of its middle and half its length, rad.
#[derive(Debug, Clone, Copy)]
struct Span {
    middle: f64,
    half: f64,
}

impl Span {
    /// How far apart the middles of the two are round the turn, less half their lengths: below
    /// zero where they overlap.
    fn gap(&self, o: &Self) -> f64 {
        let apart = (self.middle - o.middle).rem_euclid(TAU);
        apart.min(TAU - apart) - self.half - o.half
    }

    /// Whether two of `spans` overlap by more than `slack`.
    fn any_overlap(spans: &[Self], slack: f64) -> bool {
        let mut rest = spans;
        while let [a, others @ ..] = rest {
            if others.iter().any(|b| a.gap(b) < -slack) {
                return true;
            }
            rest = others;
        }
        false
    }

    /// Whether `arcs` and `cuts` cover the whole turn, no gap wider than `slack`, with no arc in a
    /// cut by more than it.
    fn cover(arcs: &[Self], cuts: &[Self], slack: f64) -> bool {
        if !arcs.iter().all(|a| cuts.iter().all(|c| a.gap(c) >= -slack)) {
            return false;
        }
        let mut runs: Vec<_> = arcs
            .iter()
            .chain(cuts)
            .map(|s| ((s.middle - s.half).rem_euclid(TAU), 2.0 * s.half))
            .collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(from, _)) = runs.first() else {
            return false;
        };
        let mut reach = from;
        for (start, long) in runs {
            if start > reach + slack {
                return false;
            }
            reach = reach.max(start + long);
        }
        reach >= from + TAU - slack
    }
}

/// Whether nothing opens into the holes `holes`, whose walls beside the arcs `arcs` are `walls`.
/// Every edge of those walls, whatever its curve, is told by the face across it: a plane square to
/// the axis at one of the wall's `ends`, an arc, or a wall of one of the holes, whose own edges are
/// then asked too. Any other face, or an edge without exactly two uses, may be an opening.
fn only_these(
    body: &Brep,
    walls: &[FaceId],
    arcs: &[FaceId],
    holes: &[Cylinder],
    (axis, ends): (Round, [f64; 2]),
    tol: f64,
) -> bool {
    let of_a_hole = |s: &Surface, c: &Cylinder| {
        Round::of(s).is_some_and(|round| {
            holes.iter().any(|h| {
                (h.radius().mm() - c.radius().mm()).abs() <= tol && along(h, round, 0.0, tol)
            })
        })
    };
    let mut walls = walls.to_vec();
    let mut next = 0;
    while let Some(&w) = walls.get(next) {
        next += 1;
        let Some(wall) = body.face(w) else {
            return false;
        };
        for u in wall.uses() {
            let e = u.edge();
            let fins: Vec<FaceId> = e.fins().map(|fin| fin.face).collect();
            let across = match fins[..] {
                [a, b] if a == w => b,
                [a, b] if b == w => a,
                _ => return false,
            };
            if walls.contains(&across) || arcs.contains(&across) {
                continue;
            }
            match body.face(across).map(scx_brep::Face::surface) {
                Some(Surface::Plane(p)) => {
                    let tilt = p.frame().z().as_vec().cross(axis.z).length();
                    let at = |q: Point3| {
                        let h = (q - axis.o).dot(axis.z);
                        ends.iter().position(|end| (h - end).abs() <= tol)
                    };
                    let [a, b] = [at(e.start().point()), at(e.end().point())];
                    let reach = holes.iter().fold(0.0_f64, |m, h| m.max(h.radius().mm()));
                    if !(tilt * 2.0 * reach <= tol && a.is_some() && a == b) {
                        return false;
                    }
                }
                Some(s @ Surface::Cylinder(c)) if of_a_hole(s, c) => walls.push(across),
                _ => return false,
            }
        }
    }
    true
}

/// Whether the axis of `c` runs `off` from the line `axis`, along it.
fn along(c: &Cylinder, axis: Round, off: f64, tol: f64) -> bool {
    let away = c.frame().origin() - axis.o;
    let apart = (away - axis.z * away.dot(axis.z)).length();
    (apart - off).abs() <= tol
        && c.frame().z().as_vec().cross(axis.z).length() * c.radius().mm() <= tol
}

/// The body with `ring`'s ring added or taken away (module docs). The ring's wall at the new
/// radius is the moved face in the result's lineage, and its rims the old rims, as the pin
/// copies the wall's and the rims' marks onto the ring (`copy_local_sweep_attributes`).
///
/// # Errors
///
/// The Boolean's own error ([`LocalError::Boolean`], a cancelled one
/// [`LocalError::Stopped`]); [`LocalDefect::Make`] where the ring, whose meridian the choice
/// made, cannot be revolved, or a hole's cylinder made.
pub fn build(body: &Brep, ring: &Ring, cx: &mut Cx<'_>) -> Result<Done<NoItems>, LocalError> {
    let tol = body.resolution().xsect().mm();
    let first = *ring.faces.first().ok_or(LocalRefusal::NoFaces)?;
    let made = scx_make::revolve(&ring.meridian, &ring.frame, Turn::Full, cx)
        .map_err(LocalDefect::Make)?;
    let [r_old, r_new] = ring.radii;
    let at_radius = |want: f64| {
        made.body
            .faces()
            .find(|g| matches!(g.surface(), Surface::Cylinder(c) if (c.radius().mm() - want).abs() <= tol))
            .map(scx_brep::Face::id)
    };
    let (wall, other) = (at_radius(r_new), at_radius(r_old));
    // Each wall of the ring takes its surface exactly, run the other way in `u` where its
    // normal faces against the revolve's: the new wall the old cylinder's offset (so the
    // result's wall is the move's surface to the bit), the other the old wall's own (so the
    // Boolean meets the body's wall on one surface).
    let doc = cx.doc;
    let old = body
        .face(first)
        .ok_or(LocalRefusal::NoFace(first))?
        .surface()
        .clone();
    let mut tool = made.body.edit();
    for (g, s) in [(wall, &ring.surface), (other, &old)] {
        let Some(g) = g else {
            continue;
        };
        let built = made.body.face(g).ok_or(LocalRefusal::NoFace(g))?.surface();
        let turned = outward(built, ring.axis) * outward(s, ring.axis) < 0.0;
        let rec = tool.face_mut(g).ok_or(LocalRefusal::NoFace(g))?;
        rec.surface = if turned {
            s.reversed(ParamAxis::U).0
        } else {
            s.clone()
        };
        tool.write_pcurves(g, doc).map_err(LocalDefect::Pcurves)?;
    }
    let (mut tool, _) = tool.finish(doc).map_err(|u| LocalDefect::Finish(u.cause))?;
    let joined = |a: &Brep, b: &Brep, op, cx: &mut Cx<'_>| match scx_boolean::boolean(a, b, op, cx)
    {
        Err(BooleanError::Cancelled) => Err(LocalError::Stopped),
        done => done.map_err(LocalError::Boolean),
    };
    // The holes go on through what is added: each on the hole's own axis and past both ends.
    let mut walls: Vec<FaceId> = wall.into_iter().collect();
    let mut work = 0;
    let [lo, hi] = ring.heights;
    for hole in &ring.holes {
        let f = hole.frame();
        let z = f.z().as_vec();
        let span = [lo, hi].map(|h| (ring.axis.o + ring.axis.z * h - f.origin()).dot(z));
        let low = span[0].min(span[1]) - (hi - lo);
        let on = Frame::new(f.origin() + z * low, z, f.x().as_vec())
            .ok_or(LocalRefusal::NoFace(first))?;
        let long = Length::from_mm(3.0 * (hi - lo));
        let drill = scx_make::cylinder(&on, hole.radius(), long, cx).map_err(LocalDefect::Make)?;
        let less = joined(&tool, &drill.body, BooleanOp::Subtract, cx)?;
        walls = walls
            .iter()
            .flat_map(|&g| less.changes.faces.kept(g))
            .collect();
        work += less.report.work;
        tool = less.body;
    }
    let op = if ring.adds {
        BooleanOp::Union
    } else {
        BooleanOp::Subtract
    };
    let done = joined(body, &tool, op, cx)?;
    // The lineage: the ring's wall at the new radius is the moved face, and its rim at each
    // end the old rim there.
    let rim_of = |t: EdgeId| -> Vec<Origin> {
        let Some(e) = tool.edge(t) else {
            return Vec::new();
        };
        let on_wall = |fin: scx_brep::Fin| walls.contains(&fin.face);
        if !e.fins().any(on_wall) || e.fins().all(on_wall) {
            return Vec::new();
        }
        // on that end's plane: where a hole still cuts the wall, its side runs from end to end
        let at = |p: Point3, h: f64| ((p - ring.axis.o).dot(ring.axis.z) - h).abs() <= tol;
        let rims = ring.heights.iter().zip(&ring.rims);
        rims.filter(|&(&h, _)| at(e.start().point(), h) && at(e.end().point(), h))
            .flat_map(|(_, r)| r.iter().map(|&r| Origin::Edge(r)))
            .collect()
    };
    let mut changes = done.changes;
    let operand = Operand::from_raw(1);
    operand_as(&mut changes, |op, x| match x {
        _ if op != operand => Vec::new(),
        Entity::Face(g) if walls.contains(&g) => {
            ring.faces.iter().map(|&f| Origin::Face(f)).collect()
        }
        Entity::Edge(t) => rim_of(t),
        _ => Vec::new(),
    });
    Ok(Done::new(
        done.body,
        changes,
        Report::empty(done.report.work + work),
    ))
}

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

use scx_boolean::{BooleanError, BooleanOp};
use scx_brep::op::{Cx, Done, Report};
use scx_brep::{Brep, EdgeId, EdgeShape, Entity, FaceId, Operand, Origin};
use scx_curve::Curve;
use scx_make::Turn;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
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
    face: FaceId,
    axis: Round,
    /// The wall's end heights on its axis, low first.
    heights: [f64; 2],
    /// The wall's one rim at each end height.
    rims: [EdgeId; 2],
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
        let whole =
            ((interval.max() - interval.min()) / period - 1.0).abs() * core::f64::consts::TAU * r
                <= tol;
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
    let Ok(new) = Cylinder::new(*cyl.frame(), Length::from_mm(r_new), cyl.sense()) else {
        return Ok(None);
    };
    // The ring's meridian, in the plane of the axis and the wall's frame x: (radius, height).
    // The revolve turns it about its frame's y axis: y along the wall's axis.
    let (inner, outer) = if r_new > r_old {
        (r_old, r_new)
    } else {
        (r_new, r_old)
    };
    let corners = [
        Point2::new(inner, *lo),
        Point2::new(outer, *lo),
        Point2::new(outer, *hi),
        Point2::new(inner, *hi),
    ];
    let segments: Vec<Segment> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(&p, &q)| Segment::line(p, q))
        .collect();
    let Ok(meridian) = Region::new(segments, Vec::new(), body.resolution()) else {
        return Ok(None);
    };
    let x = cyl.frame().x().as_vec();
    let Some(frame) = Frame::new(axis.o, x.cross(axis.z), x) else {
        return Ok(None);
    };
    Ok(Some(Ring {
        face,
        axis,
        heights: [*lo, *hi],
        rims: [*low_rim, *high_rim],
        radii: [r_old, r_new],
        surface: Surface::Cylinder(new),
        meridian,
        frame,
        adds: d > 0.0,
    }))
}

/// The body with `ring`'s ring added or taken away (module docs). The ring's wall at the new
/// radius is the moved face in the result's lineage, and its rims the old rims, as the pin
/// copies the wall's and the rims' marks onto the ring (`copy_local_sweep_attributes`).
///
/// # Errors
///
/// The Boolean's own error ([`LocalError::Boolean`], a cancelled one
/// [`LocalError::Stopped`]); [`LocalDefect::Make`] where the ring, whose meridian the choice
/// made, cannot be revolved.
pub fn build(body: &Brep, ring: &Ring, cx: &mut Cx<'_>) -> Result<Done<NoItems>, LocalError> {
    let tol = body.resolution().xsect().mm();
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
        .face(ring.face)
        .ok_or(LocalRefusal::NoFace(ring.face))?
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
    let (tool, _) = tool.finish(doc).map_err(|u| LocalDefect::Finish(u.cause))?;
    let op = if ring.adds {
        BooleanOp::Union
    } else {
        BooleanOp::Subtract
    };
    let done = match scx_boolean::boolean(body, &tool, op, cx) {
        Ok(done) => done,
        Err(BooleanError::Cancelled) => return Err(LocalError::Stopped),
        Err(e) => return Err(LocalError::Boolean(e)),
    };
    // The lineage: the ring's wall at the new radius is the moved face, and its rim at each
    // end the old rim there.
    let middle = 0.5 * (ring.heights[0] + ring.heights[1]);
    let rim_of = |t: EdgeId| -> Vec<Origin> {
        let Some(e) = tool.edge(t) else {
            return Vec::new();
        };
        if wall.is_none() || !e.fins().any(|fin| Some(fin.face) == wall) {
            return Vec::new();
        }
        if e.fins().all(|fin| Some(fin.face) == wall) {
            return Vec::new();
        }
        let end = usize::from((e.start().point() - ring.axis.o).dot(ring.axis.z) > middle);
        ring.rims
            .get(end)
            .map_or_else(Vec::new, |&r| vec![Origin::Edge(r)])
    };
    let mut changes = done.changes;
    let operand = Operand::from_raw(1);
    operand_as(&mut changes, |op, x| match x {
        _ if op != operand => Vec::new(),
        Entity::Face(g) if Some(g) == wall => vec![Origin::Face(ring.face)],
        Entity::Edge(t) => rim_of(t),
        _ => Vec::new(),
    });
    Ok(Done::new(
        done.body,
        changes,
        Report::empty(done.report.work),
    ))
}

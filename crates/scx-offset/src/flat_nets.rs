// Written for solidcorex. Apache-2.0.
//! A solid of flat faces, some of them stored as nets, read as the solid of planes it is, for an
//! offset of the whole body (scx 2712).
//!
//! A flat net has a parameterisation its plane has not. Where that runs unevenly (a cubic patch
//! whose inner poles crowd to its ends) the net's own polynomial turns back a little past the
//! side, and where its sides lean towards each other its rows meet there: the net has no normal,
//! so the offset there has no definition, and the shell was refused with
//! [`crate::OffsetSurfaceError::ContinuationUndefined`] though the plane goes on for ever. On its
//! planes the body is offset as any body of planes is, a side split into pieces of one plane
//! included.
//!
//! **Which bodies.** Every face is a plane or a net within a thousandth of the zone of one
//! ([`scx_local::Meter::flat`]), with solid on one side, and every edge a line or a curve as near to
//! one. A body with a curved face is offset on its nets, a flat one then continued along its end
//! tangents (`crate::meets`). So is one whose nets go on as themselves as far as their meets ask, as
//! it was before.
//!
//! **What changes.** The moved copies are planes. The faces that stay are the caller's own: a shell
//! puts its cavity into the body it was given.

use std::collections::BTreeMap;

use scx_brep::op::Cx;
use scx_brep::{Brep, EdgeId, EdgeShape, FaceId, FaceSide};
use scx_curve::{Curve, Line};
use scx_local::Meter;
use scx_num::budget::Budget;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::Vec3;
use scx_surface::{Plane, Surface};

use crate::error::OffsetError;
use crate::meets::continued_ruled;

/// The planes of a body's flat nets, and the lines of its straight edges that are other curves.
struct Flat {
    faces: Vec<(FaceId, Surface)>,
    edges: Vec<(EdgeId, EdgeShape)>,
}

/// `body` on its planes, every id kept, where it is flat and a net asked to move does not go on as
/// itself (module docs), and the work of the reading; `None` where the body is offset as it is.
///
/// **Cost.** Nothing where no asked face is on a net. Else the points of the nets and of the
/// curved edges once, up to the first that is not flat, and the normals of the asked nets past
/// their faces.
///
/// # Errors
///
/// The budget and the stop, with the work noted.
pub(crate) fn read(
    body: &Brep,
    asks: &[(FaceId, Length)],
    cx: &mut Cx<'_>,
) -> Result<(Option<Brep>, u64), OffsetError> {
    let on_net = |&(f, _): &(FaceId, Length)| {
        body.face(f)
            .is_some_and(|f| matches!(f.surface(), Surface::Nurbs(_)))
    };
    if !cx.promotes() || !asks.iter().any(on_net) {
        return Ok((None, 0));
    }
    cx.own_budget(|budget, cx| {
        let Some(flat) = flat(body, budget, cx)? else {
            return Ok((None, budget.used()));
        };
        let distances: BTreeMap<FaceId, f64> = asks.iter().map(|&(f, d)| (f, d.mm())).collect();
        let zone = body.resolution().zone().mm();
        let ends = continued_ruled(
            body,
            asks,
            &BTreeMap::new(),
            &distances,
            zone,
            budget,
            cx.stop,
        )
        .map_err(OffsetError::Faces)?;
        let planes = if ends { flat.of(body, cx) } else { None };
        Ok((planes, budget.used()))
    })
}

/// The planes and lines of `body`, `None` where a face or an edge of it is not flat or straight.
fn flat(body: &Brep, budget: &mut Budget, cx: &Cx<'_>) -> Result<Option<Flat>, OffsetError> {
    let mut meter = Meter::new(budget, cx.stop);
    let near = 1e-3 * body.resolution().zone().mm();
    let mut faces = Vec::new();
    for face in body.faces() {
        let Some((at, outward, _)) = meter.flat(face).map_err(OffsetError::of_move)? else {
            return Ok(None);
        };
        if matches!(face.surface(), Surface::Plane(_)) {
            continue;
        }
        // the plane looks the way the net does, so the face's sides stand
        let z = if face.shell(FaceSide::Back).region().is_solid() {
            outward
        } else {
            -outward
        };
        let Some(frame) = Frame::toward_first(at, z, &[Vec3::X, Vec3::Y]) else {
            return Ok(None);
        };
        faces.push((face.id(), Surface::Plane(Plane::new(frame))));
    }
    let mut edges = Vec::new();
    for edge in body.edges() {
        let EdgeShape::Curve { curve, interval } = edge.shape() else {
            return Ok(None);
        };
        if matches!(curve, Curve::Line(_)) {
            continue;
        }
        let line = curve.line_within_paid(*interval, near, || meter.spend(1));
        let Some((start, along)) = line.map_err(OffsetError::of_move)? else {
            return Ok(None);
        };
        // over the edge's own interval, its ends where they were
        let length = (curve.point(interval.max()) - start).dot(along);
        let velocity = along * (length / interval.length());
        let Ok(line) = Line::new(start - velocity * interval.min(), velocity) else {
            return Ok(None);
        };
        let shape = EdgeShape::Curve {
            curve: Curve::Line(line),
            interval: *interval,
        };
        edges.push((edge.id(), shape));
    }
    Ok(Some(Flat { faces, edges }))
}

impl Flat {
    /// `body` on these planes and lines, each face's pcurves written again; `None` where one has no
    /// exact pcurve, or the body does not finish.
    fn of(self, body: &Brep, cx: &Cx<'_>) -> Option<Brep> {
        let mut draft = body.edit();
        for (f, plane) in self.faces {
            draft.face_mut(f)?.surface = plane;
        }
        for (e, line) in self.edges {
            draft.edge_mut(e)?.shape = line;
        }
        for face in body.faces() {
            draft.write_pcurves(face.id(), cx.doc).ok()?;
        }
        Some(draft.finish(cx.doc).ok()?.0)
    }
}

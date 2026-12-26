// Written for solidcorex. Apache-2.0.
//! The side of a round's edge on which a tangent wall, moved in, meets the round (row `PF7800`,
//! solidcore #37586).
//!
//! A plane tangent to a cylinder or a cone along a ruling, moved in parallel to itself, meets it
//! again on both sides of that ruling: in two rulings of a cylinder, in the two arms of a
//! parabola on a cone (a rolling ball round whose radius grows evenly along its edge). The round
//! stands on one side only, so its wall runs on to that one, whichever crossing is nearer the
//! old corner. On a cylinder cut square the two are as near as each other. On a cone they are
//! not: the section across it is an ellipse, and the wall's end moves along the ruling too.
//!
//! It is the same where the wall leans, and where the round moves, alone or with its wall (row
//! `PF9428`): the two crossings lie either side of the round's axis as it stands now, not of
//! the old ruling, which a round moved along its wall leaves behind.
//!
//! A plane that crosses the round there meets it in a second ruling already, and runs on from its
//! own: such a cut keeps the ordinary order. The two are told apart by how deep the plane stands in
//! the round between those rulings ([`touches`]), never by how long they are.
//!
//! The old edge may stand beside the line the plane touches the round along (row `PF8594`: a
//! conic corner a hair off a circle, held as the cylinder that touches both its sides 2.4e-5 past
//! its ends). By the tolerance the plane is tangent all the same, and of its two crossings once
//! moved in the one off the round can be the nearer.

use scx_brep::{EdgeId, EdgeShape, Face, FaceId, UseGeom, VertexId};
use scx_num::fmath;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, Vec3, sqrt};
use scx_nurbs::Approach;
use scx_surface::Surface;

use super::flip::plane;
use super::{SAME_DIRECTION, SIDES, Work};

/// The way into a round's face from its ruling with a tangent wall that moves in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Into {
    /// The ruling.
    pub(super) edge: EdgeId,
    /// The wall that moves.
    pub(super) wall: FaceId,
    /// A point of the round's new axis.
    pub(super) at: Point3,
    /// Into the round's face, square to the axis and along the wall as they are now.
    pub(super) way: Vec3,
}

/// Whether a plane along the rulings of a round of radius `bend`, at the angle of sine `turn` to its
/// tangent plane at one of them, touches the round there by the tolerance: between that ruling and
/// its other one it stands no deeper than `tol` in the round, `bend (1 - cos)`.
pub(super) fn touches(bend: f64, turn: f64, tol: f64) -> bool {
    let sin2 = turn * turn;
    sin2 <= 1.0 && bend * sin2 / (1.0 + sqrt(1.0 - sin2)) <= tol
}

impl Work<'_, '_> {
    /// For each ruling at the vertex `v` between a cylinder or cone and a plane tangent to it
    /// there, where either has moved with the round's axis kept in direction: the way from the axis into the round's
    /// face, along the wall.
    pub(super) fn round_sides(&self, v: VertexId) -> Vec<Into> {
        let Some(vx) = self.body.vertex(v) else {
            return Vec::new();
        };
        vx.edges()
            .filter_map(|e| {
                let fins: Vec<FaceId> = e.fins().map(|fin| fin.face).collect();
                let &[a, b] = fins.as_slice() else {
                    return None;
                };
                let EdgeShape::Curve { curve, interval } = e.shape() else {
                    return None;
                };
                let ends = curve
                    .as_line()
                    .map(|l| [interval.min(), interval.max()].map(|t| l.point(t)))?;
                [(a, b), (b, a)].into_iter().find_map(|(round, wall)| {
                    let (at, way) = self.round_side(round, wall, (e.id(), ends))?;
                    Some(Into {
                        edge: e.id(),
                        wall,
                        at,
                        way,
                    })
                })
            })
            .collect()
    }

    /// [`Self::round_sides`] for one ruling between its `ends`.
    fn round_side(
        &self,
        round: FaceId,
        wall: FaceId,
        (edge, ends): (EdgeId, [Point3; 2]),
    ) -> Option<(Point3, Vec3)> {
        let (face, wall_was) = (self.body.face(round)?, self.body.face(wall)?);
        let to = |f: Face<'_>, id| self.new.get(&id).unwrap_or_else(|| f.surface()).clone();
        let after = plane(&to(wall_was, wall))?.1.normalized()?;
        let run = ends[1] - ends[0];
        // The radius of the section across the ruling, a cone's at its wide end, and the round's
        // axis as it stands now.
        let (bend, frame) = match (face.surface(), to(face, round)) {
            // A net's radius is its new surface's; the axis still runs along the ruling.
            (was, Surface::Cylinder(c))
                if c.frame().z().as_vec().cross(run).length() <= self.tol =>
            {
                let bend = match was {
                    Surface::Cylinder(was) => was.radius(),
                    _ => c.radius(),
                };
                (bend.mm(), *c.frame())
            }
            (Surface::Cone(was), Surface::Cone(c)) => {
                let (o, axis) = (was.frame().origin(), was.frame().z().as_vec());
                if axis.cross(c.frame().z().as_vec()).length() > SAME_DIRECTION {
                    return None;
                }
                let off = ends.map(|p| (p - o).cross(axis).length());
                let bend = off[0].max(off[1]) / fmath::cos(was.half_angle());
                (bend, *c.frame())
            }
            _ => return None,
        };
        // Both read at the ruling, whatever kind of surface the faces had (a net is as tangent).
        let (uv, along) = beside(face, edge)?;
        let j = face.surface().jet::<1>(uv, SIDES);
        let into = j.get(1, 0)? * -along.y + j.get(0, 1)? * along.x;
        let run = run.normalized()?;
        let into = (into - *run * into.dot(*run)).normalized()?;
        let (uv, _) = beside(wall_was, edge)?;
        let before = wall_was.surface().normal(uv, SIDES)?;
        if !touches(bend, into.dot(*before), self.tol) {
            return None;
        }
        // The wall's two crossings lie either side of the axis along this line, however far the
        // round and the wall have moved and however the wall leans now.
        let way = *frame.z().as_vec().cross(*after).normalized()?;
        let side = way.dot(*into);
        (side.abs() > SAME_DIRECTION).then_some((frame.origin(), way * side.signum()))
    }
}

/// The middle of `edge`'s use on `face`, and the way it runs there with the face on its left, seen
/// from the surface's front.
fn beside(face: Face<'_>, edge: EdgeId) -> Option<(Point2, Vec2)> {
    let u = face.uses().find(|u| u.edge().id() == edge)?;
    let UseGeom::Pcurve { curve, interval } = u.geom() else {
        return None;
    };
    let along = curve.jet::<1>(interval.mid(), Approach::Above).d[0];
    Some((curve.point(interval.mid()), along * u.sense().sign()))
}

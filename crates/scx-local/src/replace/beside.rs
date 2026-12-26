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
//! The wall need not be a plane, nor known as one: a wall that stands still beside a moved round
//! may be held as a net (row `PF9483`). Its side is then read crossing by crossing, from the wall's
//! own normal there ([`Side::past`]); where no crossing is told to lie on the round's side the
//! vertex is refused ([`keep`]), never placed on the nearest.
//!
//! The old edge may stand beside the line the plane touches the round along (row `PF8594`: a
//! conic corner a hair off a circle, held as the cylinder that touches both its sides 2.4e-5 past
//! its ends). By the tolerance the plane is tangent all the same, and of its two crossings once
//! moved in the one off the round can be the nearer.

use scx_brep::{EdgeId, EdgeShape, Face, FaceId, UseGeom, VertexId};
use scx_num::budget::{Budget, Stop};
use scx_num::fmath;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, Vec3, sqrt};
use scx_nurbs::Approach;
use scx_surface::Surface;

use super::flip::plane;
use super::{ReplaceUnsupported, SAME_DIRECTION, SIDES, Work};
use crate::error::LocalError;

/// The way into a round's face from its ruling with a tangent wall that moves in.
#[derive(Debug, Clone)]
pub(super) struct Into {
    /// The ruling.
    pub(super) edge: EdgeId,
    /// The wall that moves.
    pub(super) wall: FaceId,
    /// The side of the round's new axis its face lies on.
    pub(super) side: Side,
}

/// The side of a round's axis that its face lies on, along a wall tangent to it.
#[derive(Debug, Clone)]
pub(super) struct Side {
    /// The vertex whose crossings are told apart.
    vertex: VertexId,
    /// A point of the round's new axis.
    at: Point3,
    /// Which way that side lies.
    way: Way,
}

#[derive(Debug, Clone)]
enum Way {
    /// Along a plane: one way for all of it, square to the axis.
    Flat(Vec3),
    /// Along any other wall: `axis` crossed with the wall's normal, read at each point.
    Bent { axis: Vec3, wall: Surface },
}

impl Side {
    /// How far `p`, a point of the wall and the round, lies on this side; `None` where it is not on
    /// the wall, or its tangent plane at the wall's border, within the zone `tol`, or the wall has
    /// no normal there.
    fn past(&self, p: Point3, tol: f64, budget: &mut Budget, stop: &Stop) -> Option<f64> {
        let way = match &self.way {
            Way::Flat(way) => *way,
            Way::Bent { axis, wall } => {
                let inv = wall.invert(p, None, None, budget, stop).ok()?;
                let foot = inv.foot();
                let normal = wall.normal(foot.at, SIDES)?;
                // Past a net's end the foot stops at its border. The wall runs on from there in
                // its tangent plane: its normal holds as far as the point lies in that plane.
                if (p - foot.point).dot(*normal).abs() > 2.0 * tol {
                    return None;
                }
                *axis.cross(*normal).normalized()?
            }
        };
        Some((p - self.at).dot(way))
    }
}

/// Which of the crossings `ps` to choose among: those on every one of `sides`, if there are any,
/// and beside a wall that is not a plane those where it touches the round too.
/// Else all of them where every wall is a plane or they are one place.
///
/// # Errors
///
/// [`ReplaceUnsupported::Undecided`] where the side is not told beside a wall that is not a plane.
pub(super) fn keep(
    ps: &[Point3],
    sides: &[&Side],
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<bool>, LocalError> {
    let all = vec![true; ps.len()];
    let Some(&Side { vertex, .. }) = sides.first().copied().filter(|_| ps.len() > 1) else {
        return Ok(all);
    };
    let on: Vec<bool> = ps
        .iter()
        .map(|&p| {
            sides.iter().all(|s| {
                let least = match s.way {
                    Way::Flat(_) => tol,
                    // The round and a wall that bends moved together still touch, on neither side:
                    // that crossing stands beside one further on, and the nearer is taken.
                    Way::Bent { .. } => -tol,
                };
                s.past(p, tol, budget, stop).is_some_and(|d| d > least)
            })
        })
        .collect();
    if on.contains(&true) {
        return Ok(on);
    }
    let flat = sides.iter().all(|s| matches!(s.way, Way::Flat(_)));
    let one = ps
        .first()
        .is_some_and(|&a| ps.iter().all(|p| p.distance(a) <= 2.0 * tol));
    if flat || one {
        Ok(all)
    } else {
        Err(ReplaceUnsupported::Undecided { vertex }.into())
    }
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
    /// there, where either has moved with the round's axis kept in direction: the side of the axis
    /// the round's face lies on, along the wall. So too beside any other wall tangent to a
    /// cylinder along a ruling, where one of the two has moved.
    pub(super) fn round_sides(&mut self, v: VertexId) -> Vec<Into> {
        let body = self.body;
        let Some(vx) = body.vertex(v) else {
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
                    let side = self.round_side((v, round, wall), (e.id(), ends))?;
                    Some(Into {
                        edge: e.id(),
                        wall,
                        side,
                    })
                })
            })
            .collect()
    }

    /// [`Self::round_sides`] for one ruling between its `ends`.
    fn round_side(
        &mut self,
        (vertex, round, wall): (VertexId, FaceId, FaceId),
        (edge, ends): (EdgeId, [Point3; 2]),
    ) -> Option<Side> {
        let (body, new) = (self.body, &self.new);
        let (face, wall_was) = (body.face(round)?, body.face(wall)?);
        let to = |f: Face<'_>, id| new.get(&id).unwrap_or_else(|| f.surface()).clone();
        let flat = match plane(&to(wall_was, wall)) {
            Some((_, n)) => Some(n.normalized()?),
            None if self.new.contains_key(&round) || self.new.contains_key(&wall) => None,
            None => return None,
        };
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
        let (at, axis) = (frame.origin(), frame.z().as_vec());
        // The wall's two crossings lie either side of the axis along this line, however far the
        // round and the wall have moved and however the wall leans now.
        if let Some(after) = flat {
            let way = *axis.cross(*after).normalized()?;
            let side = way.dot(*into);
            return (side.abs() > SAME_DIRECTION).then_some(Side {
                vertex,
                at,
                way: Way::Flat(way * side.signum()),
            });
        }
        // A cone's two crossings beside a wall that bends are not told so.
        if matches!(face.surface(), Surface::Cone(_)) {
            return None;
        }
        // Along the round, square to its axis, a wall's height changes by its normal there: it is
        // crossed one way on one side and the other way on the other, so the sign its normal has
        // at the ruling tells the crossings apart wherever they are and however it bends.
        // A moved wall keeps its old one's parameters or its front (either way the sign is read
        // against its own normal nearest the ruling).
        let after = self.surface(wall)?.clone();
        let normal = if self.new.contains_key(&wall) {
            let mid = ends[0] + (ends[1] - ends[0]) * 0.5;
            let (at, _) = self.foot(&after, mid).ok()?;
            after.normal(at, SIDES)?
        } else {
            before
        };
        let side = axis.cross(*normal).normalized()?.dot(*into);
        (side.abs() > SAME_DIRECTION).then_some(Side {
            vertex,
            at,
            way: Way::Bent {
                axis: axis * side.signum(),
                wall: after,
            },
        })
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;

    use scx_num::frame::{Frame, Sense};
    use scx_num::units::Length;
    use scx_nurbs::KnotVector;
    use scx_nurbs_surface::{Net, NurbsSurface};
    use scx_surface::Cylinder;

    use super::*;

    const ZONE: f64 = 1e-5;

    /// A net wall over x from -10 to 6 and y from 0 to 20: the plane z = 10 up to x = 5.9, then
    /// rising by `rise` to its border.
    fn wall(rise: f64) -> Surface {
        let along = KnotVector::new(1, vec![0., 0., 1., 1.]).unwrap();
        let across = KnotVector::new(1, vec![0., 0., 0.99, 1., 1.]).unwrap();
        let points = [(-10., 10.), (5.9, 10.), (6., 10. + rise)]
            .into_iter()
            .flat_map(|(x, z)| [[x, 0., z], [x, 20., z]])
            .collect();
        let net = Net::new(3, 2, points).unwrap();
        Surface::Nurbs(Arc::new(
            NurbsSurface::new(across, along, net, None).unwrap(),
        ))
    }

    /// The sides a wall gives two crossings, on a round of 4 about the y axis' parallel through
    /// (6.1, 6.1) whose face lies toward x.
    fn kept(rise: f64, crossings: [Point3; 2]) -> Result<Vec<bool>, LocalError> {
        let side = Side {
            vertex: VertexId::from_raw(0),
            at: Point3::new(6.1, 0., 6.1),
            way: Way::Bent {
                axis: Vec3::Y * wall_sign(rise),
                wall: wall(rise),
            },
        };
        let mut budget = Budget::unlimited();
        keep(&crossings, &[&side], ZONE, &mut budget, &Stop::new())
    }

    /// The sign that turns the axis crossed with the net's normal toward x.
    fn wall_sign(rise: f64) -> f64 {
        let n = wall(rise).normal(Point2::new(0.5, 0.5), SIDES).unwrap();
        Vec3::Y.cross(*n).x.signum()
    }

    /// A wall of radius 10 about the axis through (6.1, 0.1), touching the round of 4 at x = 6.1, as
    /// after both were offset. The touch lies on neither side; a crossing on the wrong side gives way
    /// to it, and one on the right side does not take its place.
    #[test]
    fn a_bent_wall_that_still_touches_the_round_is_told() {
        let (mut budget, stop) = (Budget::unlimited(), Stop::new());
        let frame = Frame::new(Point3::new(6.1, 0., 0.1), Vec3::Y, Vec3::X).unwrap();
        let ten = Length::from_mm(10.);
        let wall = Surface::Cylinder(Cylinder::new(frame, ten, Sense::Forward).unwrap());
        let touch = Point3::new(6.1, 10., 10.1);
        let foot = wall.invert(touch, None, None, &mut budget, &stop).unwrap();
        let normal = wall.normal(foot.foot().at, SIDES).unwrap();
        let side = Side {
            vertex: VertexId::from_raw(0),
            at: Point3::new(6.1, 0., 6.1),
            way: Way::Bent {
                axis: Vec3::Y * Vec3::Y.cross(*normal).x.signum(),
                wall,
            },
        };
        for (x, on) in [(-3.9, false), (16.1, true)] {
            let ps = [touch, Point3::new(x, 10., 0.1)];
            let got = keep(&ps, &[&side], ZONE, &mut budget, &stop).unwrap();
            assert_eq!(got, [true, on], "{x}");
        }
    }

    /// Row PF9483: the round's crossing past a flat net's border is on its side; past a net that
    /// bends just before its border the flat's height says nothing, and the vertex is refused.
    #[test]
    fn a_nets_border_holds_past_it_only_in_its_own_tangent_plane() {
        let off = sqrt(16. - 3.9 * 3.9);
        let (near, far) = (
            Point3::new(6.1 - off, 10., 10.),
            Point3::new(6.1 + off, 10., 10.),
        );
        assert_eq!(kept(0., [near, far]).unwrap(), [false, true]);
        assert_eq!(kept(0., [far, near]).unwrap(), [true, false]);
        for rise in [0.01, -0.01] {
            let got = kept(rise, [near, far]);
            assert!(got.is_err(), "{rise}: {got:?}");
        }
    }
}

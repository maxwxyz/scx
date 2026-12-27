// Written for solidcorex. Apache-2.0.
//! Three-support tracing for an open full round (issue 669).
//!
//! A station is the intersection of two signed-distance bisectors and a plane
//! across the run. The two distances are relative to the third, so the unknowns
//! are the centre coordinates alone. The common signed distance gives both the
//! radius and the material side. A change of sign cannot be a continuation.
//!
//! The trace is a set of contact stations, not a certificate for a fitted surface.
//! For planes the affine centre and radius give exact edge laws. A cylindrical
//! wall running along the trace instead gives a constant section. Other curved
//! walls retain their individual contact faces for the surface builder.

use std::collections::BTreeSet;

use scx_bodyq::{BodyqError, Tangency, closest_to_point, on_face_within, tangent_all_along};
use scx_brep::{Brep, EdgeId, Entity, FaceId, FaceSide, RegionId};
use scx_num::budget::{Budget, Exhausted, Stop};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::Approach;
use scx_surface::blend::{LawRound, Measure, Section};
use scx_surface::{Surface, SurfaceError};

use crate::{Bend, BlendAsk, EdgeLaw, Size, radius_supported};

/// A failure never returns a partial trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Failure {
    /// Not one open strip with two plane ends.
    Ends,
    /// Missing, disconnected, repeated or not on the same solid.
    Face(FaceId),
    /// The next wall fails the tangency check over the common edge.
    Kink(FaceId),
    /// The contact has left its wall inside the part.
    Short(FaceId),
    /// Singular section, competing feet or a change of material side.
    Ambiguous,
    /// The corrector did not converge.
    NoConvergence,
    /// The caller stopped the operation.
    Stopped,
    /// The common work limit was reached.
    Exhausted(Exhausted),
    /// A surface evaluation failed.
    Surface(SurfaceError),
    /// A face or edge query failed.
    Query(BodyqError),
}

impl From<BodyqError> for Failure {
    fn from(e: BodyqError) -> Self {
        match e {
            BodyqError::Cancelled => Self::Stopped,
            BodyqError::Exhausted { limit } => Self::Exhausted(Exhausted { limit }),
            _ => Self::Query(e),
        }
    }
}

impl From<SurfaceError> for Failure {
    fn from(e: SurfaceError) -> Self {
        match e {
            SurfaceError::Stopped => Self::Stopped,
            SurfaceError::Exhausted(x) => Self::Exhausted(x),
            _ => Self::Surface(e),
        }
    }
}

/// A ball on the three original supports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    /// Position between the end planes, from zero to one.
    pub t: f64,
    /// Centre in body coordinates.
    pub centre: Point3,
    /// Common unsigned distance to the three supports.
    pub radius: Length,
    /// Convex removes material, concave adds it.
    pub bend: Bend,
    /// Feet in side A, side B, middle order.
    pub contacts: [Point3; 3],
    /// The individual face underneath each contact.
    pub faces: [FaceId; 3],
    /// A foot on an extended support beyond an end is not a point of the trimmed face.
    pub beyond_end: [bool; 3],
}

/// Stations in order and the exact reduction where one is proved.
#[derive(Debug, Clone)]
pub struct Trace {
    /// End stations included. The two cuts bound the centres, not the wall feet.
    pub stations: Vec<Station>,
    /// Edge asks to submit together to [`crate::blend`] for three planes or a
    /// translated section. No approximate radius law for other curved walls.
    pub rounds: Option<Vec<BlendAsk>>,
}

struct Work<'a> {
    budget: &'a mut Budget,
    stop: &'a Stop,
}

impl Work<'_> {
    fn step(&mut self) -> Result<(), Failure> {
        self.stop.check().map_err(|_| Failure::Stopped)?;
        self.budget.charge(1).map_err(Failure::Exhausted)
    }
}

fn material(body: &Brep, id: FaceId) -> Result<(RegionId, f64), Failure> {
    let f = body.face(id).ok_or(Failure::Face(id))?;
    let front = f.shell(FaceSide::Front).region();
    let back = f.shell(FaceSide::Back).region();
    match (front.is_solid(), back.is_solid()) {
        (true, false) => Ok((front.id(), -1.0)),
        (false, true) => Ok((back.id(), 1.0)),
        _ => Err(Failure::Face(id)),
    }
}

// Prove each join, including the last join in a closed group. A set of faces
// touching only at a vertex is not a wall.
fn group(body: &Brep, faces: &[FaceId], work: &mut Work<'_>) -> Result<(), Failure> {
    let &first = faces.first().ok_or(Failure::Ends)?;
    let members: BTreeSet<_> = faces.iter().copied().collect();
    let mut seen = BTreeSet::from([first]);
    let mut todo = vec![first];
    let mut checked = BTreeSet::new();
    while let Some(id) = todo.pop() {
        for u in body.face(id).ok_or(Failure::Face(id))?.uses() {
            work.step()?;
            let e = u.edge();
            let Some(other) = e
                .fins()
                .map(|f| f.face)
                .find(|&f| f != id && members.contains(&f))
            else {
                continue;
            };
            if checked.insert(e.id())
                && !matches!(
                    tangent_all_along(body, e.id(), 1e-7, work.budget, work.stop)?,
                    Tangency::Tangent { .. }
                )
            {
                return Err(Failure::Kink(other));
            }
            if seen.insert(other) {
                todo.push(other);
            }
        }
    }
    if let Some(&id) = members.difference(&seen).next() {
        return Err(Failure::Face(id));
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Foot {
    id: FaceId,
    point: Point3,
    normal: Vec3,
    distance: f64,
}

fn foot(body: &Brep, faces: &[FaceId], p: Point3, work: &mut Work<'_>) -> Result<Foot, Failure> {
    let id = if let &[id] = faces {
        id
    } else {
        let near = closest_to_point(body, faces, &[], p, work.budget, work.stop)?
            .ok_or(Failure::Ambiguous)?;
        let Entity::Face(id) = near.member else {
            return Err(Failure::Ambiguous);
        };
        id
    };
    let s = body.face(id).ok_or(Failure::Face(id))?.surface();
    let hit = s.invert(p, None, None, work.budget, work.stop)?.into_foot();
    let n = s
        .normal(hit.at, [Approach::Above; 2])
        .ok_or(Failure::Ambiguous)?;
    let normal = Vec3::from(n) * material(body, id)?.1;
    let distance = (p - hit.point).dot(normal);
    Ok(Foot {
        id,
        point: hit.point,
        normal,
        distance,
    })
}

struct Strip<'a> {
    body: &'a Brep,
    sides: [&'a [FaceId]; 3],
    rims: [Vec<EdgeId>; 2],
    ends: [Point3; 2],
    along: Vec3,
    zone: f64,
}

impl<'a> Strip<'a> {
    fn read(
        body: &'a Brep,
        sides: [&'a [FaceId]; 3],
        work: &mut Work<'_>,
    ) -> Result<Self, Failure> {
        let zone = body.resolution().zone().mm();
        let mut solid = None;
        let mut seen = BTreeSet::new();
        for group_faces in sides {
            for &id in group_faces {
                work.step()?;
                let (region, _) = material(body, id)?;
                if !seen.insert(id) || *solid.get_or_insert(region) != region {
                    return Err(Failure::Face(id));
                }
            }
            group(body, group_faces, work)?;
        }
        let mut rims = [Vec::new(), Vec::new()];
        let mut ends = Vec::new();
        let mut met = BTreeSet::new();
        for &id in sides[2] {
            for u in body.face(id).ok_or(Failure::Face(id))?.uses() {
                work.step()?;
                let edge = u.edge();
                let other = edge
                    .fins()
                    .find(|f| f.face != id)
                    .ok_or(Failure::Ends)?
                    .face;
                if sides[2].contains(&other) {
                    continue;
                }
                if let Some(rim) = sides[..2]
                    .iter()
                    .position(|g| g.contains(&other))
                    .and_then(|i| rims.get_mut(i))
                {
                    rim.push(edge.id());
                    met.insert(other);
                    continue;
                }
                let Some(Surface::Plane(plane)) = body.face(other).map(scx_brep::Face::surface)
                else {
                    return Err(Failure::Ends);
                };
                let n = Vec3::from(plane.normal(Point2::new(0.0, 0.0)));
                let mid = edge.middle().ok_or(Failure::Ends)?;
                ends.push((edge.id(), mid, n));
            }
        }
        for &wall in sides[0].iter().chain(sides[1]) {
            if !met.contains(&wall) {
                return Err(Failure::Face(wall));
            }
        }
        ends.sort_by_key(|e| e.0);
        let &[(_, p, n), (_, q, m)] = ends.as_slice() else {
            return Err(Failure::Ends);
        };
        let d = (q - p).dot(n);
        if d.abs() <= zone || n.cross(m).length() * (q - p).length() > zone {
            return Err(Failure::Ends);
        }
        let along = if d < 0.0 { -n } else { n };
        Ok(Self {
            body,
            sides,
            rims,
            ends: [p, q],
            along,
            zone,
        })
    }

    fn station(&self, t: f64, seed: Point3, work: &mut Work<'_>) -> Result<Station, Failure> {
        let [start, end] = self.ends;
        let axis = self.along;
        let at = start + (end - start) * t;
        let mut p = seed + axis * (at - seed).dot(axis);
        let [a, b, c] = self.sides;
        for _ in 0..32 {
            work.step()?;
            let feet = [
                foot(self.body, a, p, work)?,
                foot(self.body, b, p, work)?,
                foot(self.body, c, p, work)?,
            ];
            let [x, y, z] = feet;
            // Each signed distance has the outward normal as its derivative.
            let (u, v) = (x.normal - z.normal, y.normal - z.normal);
            let det = u.dot(v.cross(axis));
            if det.abs() <= 1e-10 {
                return Err(Failure::Ambiguous);
            }
            let step = (v.cross(axis) * (z.distance - x.distance)
                + axis.cross(u) * (z.distance - y.distance)
                + u.cross(v) * (at - p).dot(axis))
                * (1.0 / det);
            if !step.is_finite() {
                return Err(Failure::Ambiguous);
            }
            if step.length() <= self.zone * 0.01 {
                let r = z.distance.abs();
                if !r.is_finite() || !radius_supported(r, self.zone) {
                    return Err(Failure::Ambiguous);
                }
                let mut beyond_end = [false; 3];
                for (f, beyond) in feet.iter().zip(&mut beyond_end) {
                    // Inversion at a trim or pole may give a nearest point that is not
                    // normal to the surface. It cannot be used as a ball contact.
                    if (p - f.point - f.normal * z.distance).length() > self.zone * 0.05 {
                        return Err(Failure::Ambiguous);
                    }
                    *beyond = (f.point - start).dot(axis) < -self.zone
                        || (f.point - end).dot(axis) > self.zone;
                    if !*beyond
                        && on_face_within(
                            self.body,
                            f.id,
                            f.point,
                            self.zone,
                            work.budget,
                            work.stop,
                        )?
                        .is_none()
                    {
                        return Err(Failure::Short(f.id));
                    }
                }
                return Ok(Station {
                    t,
                    centre: p,
                    radius: Length::from_mm(r),
                    bend: if z.distance < 0.0 {
                        Bend::Convex
                    } else {
                        Bend::Concave
                    },
                    contacts: feet.map(|f| f.point),
                    faces: feet.map(|f| f.id),
                    beyond_end,
                });
            }
            p += step;
            if !p.is_finite() {
                return Err(Failure::Ambiguous);
            }
        }
        Err(Failure::NoConvergence)
    }

    // Only reduce a split wall to a single plane after checking the whole set.
    // Affine motion of the centre makes the radius affine in the projection on
    // either rim. Extrapolating to the rim vertices gives the construction law.
    fn rounds(&self, a: Station, b: Station) -> Result<Option<Vec<BlendAsk>>, Failure> {
        let span = (b.centre - a.centre).length();
        let mut cylindrical = false;
        let mut translated = true;
        for group in self.sides {
            let mut first = None;
            for &id in group {
                let surface = self.body.face(id).ok_or(Failure::Face(id))?.surface();
                let p = match surface {
                    Surface::Plane(p) => p,
                    Surface::Cylinder(c) if group.len() == 1 => {
                        let axis = Vec3::from(c.frame().z());
                        if axis.cross(self.along).length() * span > self.zone * 0.01 {
                            return Ok(None);
                        }
                        cylindrical = true;
                        continue;
                    }
                    _ => return Ok(None),
                };
                let n = Vec3::from(p.frame().z());
                translated &= n.dot(self.along).abs() * span <= self.zone * 0.01;
                let (q, m) = *first.get_or_insert_with(|| (p.frame().origin(), n));
                if m.cross(n).length() > 1e-12
                    || (p.frame().origin() - q).dot(m).abs() > self.zone * 0.01
                {
                    return Ok(None);
                }
            }
        }
        // Translating all three supports along the same axis preserves every
        // contact, so one circular section suffices. Equal sampled radii alone
        // would not establish this for an arbitrary curved support.
        if cylindrical {
            if !translated
                || (b.centre - a.centre).cross(self.along).length() > self.zone
                || (a.radius.mm() - b.radius.mm()).abs() > self.zone
            {
                return Ok(None);
            }
            return Ok(Some(vec![BlendAsk {
                edges: self.rims.iter().flatten().copied().collect(),
                size: Size::Radius(a.radius),
                section: Section::Circle,
            }]));
        }
        let mut rounds = Vec::new();
        for rim in &self.rims {
            let mut ends = BTreeSet::new();
            for &id in rim {
                let edge = self.body.edge(id).ok_or(Failure::Ends)?;
                for v in edge.ends() {
                    if !ends.insert(v) {
                        ends.remove(&v);
                    }
                }
            }
            let mut iter = ends.into_iter();
            let from = iter.next().ok_or(Failure::Ends)?;
            let to = iter.next().ok_or(Failure::Ends)?;
            if iter.next().is_some() {
                return Err(Failure::Ends);
            }
            let p = self.body.vertex(from).ok_or(Failure::Ends)?.point();
            let q = self.body.vertex(to).ok_or(Failure::Ends)?.point();
            let dir = (q - p).normalized().ok_or(Failure::Ends)?.as_vec();
            let span = (b.centre - a.centre).dot(dir);
            if span.abs() <= self.zone {
                return Err(Failure::Ambiguous);
            }
            let values = [p, q].map(|v| {
                Length::from_mm(
                    a.radius.mm()
                        + (b.radius.mm() - a.radius.mm()) * ((v - a.centre).dot(dir) / span),
                )
            });
            if !values
                .iter()
                .all(|v| v.mm().is_finite() && radius_supported(v.mm(), self.zone))
            {
                return Err(Failure::Ambiguous);
            }
            let size = if (values[0].mm() - values[1].mm()).abs() <= self.zone * 0.01 {
                Size::Radius(values[0])
            } else {
                Size::law(
                    EdgeLaw::new(Measure::Radius, LawRound::RollingBall, &values, from)
                        .map_err(|_| Failure::Ambiguous)?,
                )
            };
            rounds.push(BlendAsk {
                edges: rim.clone(),
                size,
                section: Section::Circle,
            });
        }
        Ok(Some(rounds))
    }
}

/// Trace the ball without a user-supplied seed or radius. Pass the walls first,
/// then the middle. Smooth splits are checked before solving the first station.
/// The two end planes must be parallel. Chord refinement controls the station
/// spacing only, never the accuracy attached to a finished face.
pub fn trace(
    body: &Brep,
    faces: [&[FaceId]; 3],
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Trace, Failure> {
    let mut work = Work { budget, stop };
    let strip = Strip::read(body, faces, &mut work)?;
    let [p, q] = strip.ends;
    let a = strip.station(0.0, p, &mut work)?;
    let b = strip.station(1.0, q, &mut work)?;
    if a.bend != b.bend {
        return Err(Failure::Ambiguous);
    }
    let rounds = strip.rounds(a, b)?;
    let mut stations = vec![a];
    let mut spans = vec![(a, b)];
    while let Some((lo, hi)) = spans.pop() {
        let mid = lo.centre + (hi.centre - lo.centre) * 0.5;
        let t = (lo.t + hi.t) * 0.5;
        if t <= lo.t || t >= hi.t {
            return Err(Failure::NoConvergence);
        }
        let m = strip.station(t, mid, &mut work)?;
        if m.bend != a.bend {
            return Err(Failure::Ambiguous);
        }
        let error = (m.centre - mid)
            .length()
            .max((m.radius.mm() - (lo.radius.mm() + hi.radius.mm()) * 0.5).abs());
        if (error > strip.zone || hi.t - lo.t > 0.25) && rounds.is_none() {
            if stations.len() + spans.len() >= 65536 {
                return Err(Failure::NoConvergence);
            }
            spans.extend([(m, hi), (lo, m)]);
        } else {
            stations.extend([m, hi]);
        }
    }
    Ok(Trace { stations, rounds })
}

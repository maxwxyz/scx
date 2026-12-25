// Written for solidcorex. Apache-2.0.
//! A flat strip between an open face and a wall, which the wall's inset runs backwards (the pin's
//! `eliminated_strip::beside_opening`, solidcraft#37821, pin #37840; row `PF8954`).
//!
//! **The event.** A plane strip P has a reflex edge with a face N2 left open, which stays where it
//! is, and a convex edge with a wall N1. In the section across it, `L` wide, `n`, `n1` and `n2` the
//! outward normals, the width of P' from N1' to N2 is
//! `L - d (n.n2 / |n x n2| + |n x n1| / (1 + n.n1))`. Below zero P' runs backwards: it meets the open
//! plane past N1', and the cavity made with it cuts into the wall of N1 there, thinner than asked.
//!
//! **What is made.** P is left out and N1' ends on N2, where that line is on the open face
//! ([`Read::meets_open`]). Where it is not, no wall of that thickness ends the cavity there and the
//! shell is refused, naming the strip and the largest wall
//! ([`OffsetError::FaceCloses`]). Where the cavity stops before N1' anyway
//! ([`Read::stops_before`]) P' is no part of it and nothing is said.
//!
//! **A lip.** The width says where P' first closes, not that nothing else can stand there. Where N1'
//! does not cross N2 anywhere between P' and the far end of the cavity along N2, the two keep one
//! order over all of the section: N2 bounds the cavity there, and P' runs from it back to N1' as
//! the lip's top, turned over. That shell is whole and is left alone ([`Read::stays_beside`]). It is
//! read from the finite section, not from the angle between N1 and N2: the two may be parallel, or
//! cross far past the body on either side.

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, EdgeId, FaceId};
use scx_num::budget::Stop;
use scx_num::fmath::sin;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};

use super::{TANGENT_ANGLE, gamma_64, neighbour, one_sided, rail_from, rails};
use crate::error::OffsetError;
use crate::extinct::{Halfspace, plane_of};

/// The strips of `body` beside the open faces `opened` that an inward wall `d` leaves out (module
/// docs), each with where it closes: the refusal where the body does not close without it.
///
/// # Errors
///
/// [`OffsetError::FaceCloses`]; [`OffsetError::Stopped`], asked at every face.
pub(crate) fn eliminated(
    body: &Brep,
    opened: &BTreeSet<FaceId>,
    d: f64,
    stop: &Stop,
) -> Result<BTreeMap<FaceId, Closes>, OffsetError> {
    let mut out = BTreeMap::new();
    if opened.is_empty() {
        return Ok(out);
    }
    let read = Read {
        body,
        opened,
        d,
        tol: body.resolution().zone().mm(),
        moved: body
            .faces()
            .map(scx_brep::Face::id)
            .filter(|f| !opened.contains(f))
            .collect(),
    };
    for &p in &read.moved {
        stop.check().map_err(|_| OffsetError::Stopped)?;
        match read.strip(p) {
            Some(Beside::Mated(closes)) => {
                out.insert(p, closes);
            }
            Some(Beside::Closes(closes)) => return Err(closes.refusal(p)),
            None => {}
        }
    }
    Ok(out)
}

/// Where a strip's inset closes: its neighbours, and the largest wall that leaves it a width.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Closes {
    beside: [FaceId; 2],
    largest: f64,
}

impl Closes {
    /// The shell refused for the strip `face`.
    pub(crate) const fn refusal(self, face: FaceId) -> OffsetError {
        OffsetError::FaceCloses {
            face,
            beside: self.beside,
            largest: Length::from_mm(self.largest),
        }
    }
}

/// What the inset makes of a strip that it runs backwards.
enum Beside {
    /// The wall beside it ends on the open face, where the body closes without the strip.
    Mated(Closes),
    /// No such shape.
    Closes(Closes),
}

struct Read<'a> {
    body: &'a Brep,
    opened: &'a BTreeSet<FaceId>,
    moved: BTreeSet<FaceId>,
    d: f64,
    tol: f64,
}

impl Read<'_> {
    /// The four edges round face `f` of one loop, in order.
    fn four(&self, f: FaceId) -> Option<[EdgeId; 4]> {
        let face = self.body.face(f)?;
        let mut loops = face.loops();
        let (lp, None) = (loops.next()?, loops.next()) else {
            return None;
        };
        let edges: Vec<EdgeId> = lp.uses().map(|u| u.edge().id()).collect();
        edges.try_into().ok()
    }

    fn end(&self, e: EdgeId) -> Option<Point3> {
        Some(self.body.edge(e)?.start().point())
    }

    fn strip(&self, p: FaceId) -> Option<Beside> {
        if !one_sided(self.body, p) {
            return None;
        }
        let strip = plane_of(self.body, p)?;
        let [e0, e1, e2, e3] = self.four(p)?;
        let parallel = sin(TANGENT_ANGLE);
        for (ea, eb) in [(e0, e2), (e2, e0), (e1, e3), (e3, e1)] {
            let (Some(f1), Some(f2)) = (neighbour(self.body, p, ea), neighbour(self.body, p, eb))
            else {
                continue;
            };
            if f1 == f2 || self.opened.contains(&f1) || !self.opened.contains(&f2) {
                continue;
            }
            let (Some(n1), Some(n2)) = (plane_of(self.body, f1), plane_of(self.body, f2)) else {
                continue;
            };
            // the three planes along one direction
            if strip.outward.dot(n1.outward.cross(n2.outward)).abs() > gamma_64() {
                continue;
            }
            let (Some(r1), Some(r2)) = (rail_from(strip, n1, n2), rail_from(strip, n2, n1)) else {
                continue;
            };
            // N1's rail outside N2 (a reflex corner there), N2's rail inside N1 (a convex one)
            if !(r1 > self.tol && r2 < -self.tol) {
                continue;
            }
            let s1 = strip.outward.cross(n1.outward).length();
            let s2 = strip.outward.cross(n2.outward).length();
            let c1 = strip.outward.dot(n1.outward);
            if s1 <= parallel || s2 <= parallel || 1.0 + c1 <= parallel {
                continue;
            }
            let width = -r2 / s1;
            let rate = strip.outward.dot(n2.outward) / s2 + s1 / (1.0 + c1);
            // where N1 closes too the strip meets another face: nothing is said here
            if !(rate > 0.0 && width - self.d * rate < -self.tol)
                || rails(self.body, f1, self.d, self.tol, &self.moved).is_some()
            {
                continue;
            }
            let Some(rail) = self.end(eb) else { continue };
            if self.stays_beside(p, f2, [strip, n1, n2], rail) {
                continue;
            }
            if self.stops_before(p, [f1, f2], [n1, n2], rail) == Some(true) {
                return None;
            }
            let closes = Closes {
                beside: [f1, f2],
                largest: width / rate,
            };
            return Some(if self.meets_open(p, f2, [n1, n2], rail) == Some(true) {
                Beside::Mated(closes)
            } else {
                Beside::Closes(closes)
            });
        }
        None
    }

    /// Whether the inset of `n1` stays on the wall's side of the open plane `n2` over all of the
    /// cavity's section along it, from the inset of `strip` to the far end, so that the strip's inset
    /// is a lip's top turned over (module docs). False where that is not shown, and where the
    /// strip's inset meets the open plane past the wall `n1` itself: the opening would run through
    /// that wall.
    fn stays_beside(
        &self,
        p: FaceId,
        open: FaceId,
        [strip, n1, n2]: [Halfspace; 3],
        rail: Point3,
    ) -> bool {
        let Some(low) = meet_on_open(rail, strip, n2, self.d) else {
            return false;
        };
        if n1.outward.dot(low - n1.origin) >= -self.tol {
            return false;
        }
        // parallel planes do not cross at all
        let Some(x) = meet_on_open(rail, n1, n2, self.d) else {
            return true;
        };
        // deeper than the strip's inset: before the section starts
        if strip.outward.dot(x - low) < 0.0 {
            return true;
        }
        // along the open face, away from the strip
        let up = strip.outward - n2.outward * strip.outward.dot(n2.outward);
        let Some(face) = self.body.face(open) else {
            return false;
        };
        // past every point of the open face
        if scx_bodyq::face_range_along(face, up)
            .is_ok_and(|on| x.x * up.x + x.y * up.y + x.z * up.z > on.hi)
        {
            return true;
        }
        // or in the wall of every side that ends the cavity there
        let along = n1.outward.cross(n2.outward);
        let mut ended = false;
        for u in face.loops().flat_map(|l| l.uses().collect::<Vec<_>>()) {
            let Some(g) = neighbour(self.body, open, u.edge().id()) else {
                return false;
            };
            if g == p {
                continue;
            }
            let Some(side) = plane_of(self.body, g) else {
                return false;
            };
            if side.outward.dot(along).abs() > gamma_64() * along.length()
                || side.outward.dot(up) <= 0.0
            {
                continue;
            }
            if !self.within(side, g, x) {
                return false;
            }
            ended = true;
        }
        ended
    }

    fn inset(&self, f: FaceId) -> f64 {
        if self.opened.contains(&f) {
            0.0
        } else {
            self.d
        }
    }

    /// Whether `x` is no farther inside `f`, of plane `s`, than its wall.
    fn within(&self, s: Halfspace, f: FaceId, x: Point3) -> bool {
        s.outward.dot(x - s.origin) >= -self.inset(f) - self.tol
    }

    /// The face of the four-edged `f` across from its neighbour `from`: the edges of `f` along
    /// `from` and along that face, and the face.
    fn across(&self, f: FaceId, from: FaceId) -> Option<(EdgeId, EdgeId, FaceId)> {
        let e = self.four(f)?;
        let at = e
            .iter()
            .position(|&e| neighbour(self.body, f, e) == Some(from))?;
        let far = *e.get((at + 2) % 4)?;
        Some((*e.get(at)?, far, neighbour(self.body, f, far)?))
    }

    /// Whether the cavity stops before the inset of `f1`: the face `q` across `f1` from `p` leaves
    /// none of it.
    ///
    /// The inset of `f1` starts at `z`, where it meets the open plane, and runs towards `q`. None of
    /// it is left where `z` is within the wall of `q` and, where `q` turns a reflex corner into the
    /// face `r` beyond, within the wall of `r` too. A round between `f1` and a flat `q`, out of the
    /// material, only takes from the cavity, so the flat speaks for it. The opening must remain: the
    /// inset of `q` or of `r` meets the open plane on the open face. `None` where it is not told.
    fn stops_before(
        &self,
        p: FaceId,
        [f1, f2]: [FaceId; 2],
        [n1, n2]: [Halfspace; 2],
        rail: Point3,
    ) -> Option<bool> {
        let z = meet_on_open(rail, n1, n2, self.d)?;
        let (_, _, mut q) = self.across(f1, p)?;
        let mut from = f1;
        if plane_of(self.body, q).is_none() {
            let (_, to, flat) = self.across(q, f1)?;
            // the flat leaves the round short of `f1`: a corner of the material taken off
            if n1.outward.dot(self.end(to)? - n1.origin) >= -self.tol {
                return None;
            }
            (from, q) = (q, flat);
        }
        let side = plane_of(self.body, q)?;
        if !self.within(side, q, z) {
            return Some(false);
        }
        let (near, far, r) = self.across(q, from)?;
        let beyond = plane_of(self.body, r);
        if let Some(beyond) = beyond {
            let reflex = beyond.outward.dot(self.end(near)? - beyond.origin) > self.tol;
            if reflex && !self.within(beyond, r, z) {
                return Some(false);
            }
        } else if n1.outward.dot(self.end(far)? - n1.origin) > self.tol - self.d {
            // a round that reaches past the inset of `f1` bounds the cavity there itself
            return None;
        }
        Some([(Some(side), q), (beyond, r)].into_iter().any(|(s, g)| {
            s.and_then(|s| meet_on_open(rail, s, n2, self.inset(g)))
                .and_then(|x| self.inside_sides(p, f2, x, n1.outward.cross(n2.outward)))
                == Some(true)
        }))
    }

    /// Whether the line where the inset of `n1` meets the plane `n2` of the open face `open` is on
    /// that face, `rail` a point of its edge with the strip `p`.
    fn meets_open(
        &self,
        p: FaceId,
        open: FaceId,
        [n1, n2]: [Halfspace; 2],
        rail: Point3,
    ) -> Option<bool> {
        if self.d + n1.outward.dot(rail - n1.origin) < -self.tol {
            return Some(false);
        }
        let x = meet_on_open(rail, n1, n2, self.d)?;
        self.inside_sides(p, open, x, n1.outward.cross(n2.outward))
    }

    /// Whether `x`, on the open face `open` carried past the strip `p`, lies farther than the wall
    /// inside each wall beside `open` that runs along `along`.
    fn inside_sides(&self, p: FaceId, open: FaceId, x: Point3, along: Vec3) -> Option<bool> {
        let face = self.body.face(open)?;
        let mut loops = face.loops();
        let (lp, None) = (loops.next()?, loops.next()) else {
            return None;
        };
        let mut bounded = false;
        for u in lp.uses() {
            let g = neighbour(self.body, open, u.edge().id())?;
            if g == p {
                continue;
            }
            let side = plane_of(self.body, g)?;
            // an end of the section, not a side of it
            if side.outward.dot(along).abs() > gamma_64() {
                continue;
            }
            if self.opened.contains(&g) || self.within(side, g, x) {
                return Some(false);
            }
            bounded = true;
        }
        Some(bounded)
    }
}

/// Where the inset by `inset` of plane `n` meets the plane `n2` of an open face, in the section
/// through `rail`, a point of `n2`. `None` where the two are parallel.
fn meet_on_open(rail: Point3, n: Halfspace, n2: Halfspace, inset: f64) -> Option<Point3> {
    let along = n.outward.cross(n2.outward);
    let square = along.dot(along);
    let across = n.outward - n2.outward * n.outward.dot(n2.outward);
    (square > 0.0).then(|| rail + across * (-(inset + n.outward.dot(rail - n.origin)) / square))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use scx_brep::Document;
    use scx_brep::op::PlainCx;
    use scx_num::frame::Frame;

    use super::*;

    /// A stop set before the scans of the body's faces ends each of them.
    #[test]
    fn a_stop_ends_the_scans_of_the_faces() {
        let doc = Document::default();
        let mut plain = PlainCx::new();
        let at = Frame::new(Point3::ORIGIN, Vec3::Z, Vec3::X).unwrap();
        let size = [30.0, 20.0, 10.0].map(Length::from_mm);
        let body = scx_make::block(&at, size, &mut plain.cx(&doc))
            .unwrap()
            .body;
        let opened = body.faces().take(1).map(scx_brep::Face::id).collect();
        let stop = Stop::new();
        let holes =
            |stop: &Stop| super::super::short::holes_that_come_back_out(&body, 1.0, 1e-5, stop);
        assert!(eliminated(&body, &opened, 1.0, &stop).unwrap().is_empty());
        assert!(holes(&stop).unwrap().is_empty());
        stop.set();
        assert!(matches!(
            eliminated(&body, &opened, 1.0, &stop),
            Err(OffsetError::Stopped)
        ));
        assert!(holes(&stop).is_err());
    }
}

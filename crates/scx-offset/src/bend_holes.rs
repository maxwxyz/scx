// Written for solidcorex. Apache-2.0.
//! Holes through a round beside a moved face, filled before the move and drilled again after it
//! (the pin's `offset_faces/through_holes.rs`, #37621, row `PF9349`).
//!
//! **Why.** A hole through the bend of a sheet opens on the bend's rounds, or cuts the lines
//! where they run into the flat faces. The round comes off for the move and goes back after it
//! ([`crate::blends`]), and a round with a hole in it does not come off. The part as modelled,
//! the move made before the hole was drilled, is the body with the hole filled, moved with its
//! rounds following, and drilled again where it stood.
//!
//! **Decided before the move**, where the pin moves first and takes this route on a refusal. A
//! hole is taken where it opens on a curved face that is tangent to an asked plane, and
//! that round follows the move once the hole is filled ([`crate::blends::follow_asks`]); where
//! none does, the body is moved as it is. No refusal is retried.
//!
//! **What a hole is.** Its walls either turn about one axis (cylinders and cones, with the flat
//! rings of a counterbore between them: a plain hole, a countersink, a stepped hole), or are
//! planes and cylinders along one direction that close round it (a slot, a punched square). It
//! runs through, or ends inside the part on a flat floor square to it or in a cone's point. The
//! material is outside its walls. A NURBS wall is read as the surface it is proved to be
//! ([`scx_surface::recognize`]). (The pin takes one cylinder.)
//!
//! **How.** The walls are deleted (`scx_local`): each face the hole opens on runs on over the
//! opening on its own surface. The tool is made of the hole's own profile, so it keeps its axis,
//! size and seam. At an open end it runs on past the wall by the farthest the move takes a round
//! and the hole's own half width; the walls go on as they are, a countersink opening wider.
//! Nothing is taken on trust: an end of the tool left in the material, or a second wall drilled,
//! refuses the move by name ([`HoleWhy`]).

use std::collections::{BTreeMap, BTreeSet};

use scx_boolean::{BooleanError, BooleanOp};
use scx_brep::op::{Cx, Done};
use scx_brep::{Brep, Changes, Edge, EdgeShape, Entity, Face, FaceId, Origin, UseGeom};
use scx_local::{LocalError, Offsetting};
use scx_make::{Made, MakeError, Span, Turn};
use scx_num::budget::{Budget, Stop};
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::{Accuracy, Length};
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::Approach;
use scx_planar::{Place, Region, Segment};
use scx_surface::{Cylinder, Surface, recognize};

use crate::error::{HoleWhy, OffsetError, OffsetUnsupported};
use crate::join::Offset;
use crate::margin::outward_sign;
use crate::shell::solid_boolean;
use crate::standing::{beside, renamed, tangent};

/// The steps an edge is read in for a hole's extent. The tool runs on past what is read by the
/// hole's half width, and an end that falls short is refused.
const STEPS: u32 = 16;

/// How far apart two unit directions may turn and still count as parallel: the rounding of a
/// recognized axis (the body's resolution over a millimetre).
const PARALLEL: f64 = 1e-6;

/// A line in space the heights along a hole are measured on.
#[derive(Debug, Clone, Copy)]
struct Axis {
    origin: Point3,
    along: Vec3,
    /// Where the hole's first wall has its seam.
    x: Vec3,
}

impl Axis {
    fn height(&self, p: Point3) -> f64 {
        (p - self.origin).dot(self.along)
    }

    fn at(&self, h: f64) -> Point3 {
        self.origin + self.along * h
    }

    fn parallel(&self, v: Vec3) -> bool {
        v.cross(self.along).length() <= PARALLEL
    }
}

/// A wall that turns about the axis: its radius `at` height zero, growing by `slope`.
#[derive(Debug, Clone)]
struct Ring {
    at: f64,
    slope: f64,
    faces: Vec<FaceId>,
}

impl Ring {
    fn radius(&self, h: f64) -> f64 {
        self.at + self.slope * h
    }
}

/// What a hole is drilled with.
#[derive(Debug, Clone)]
enum Profile {
    /// Its rings from the lowest up, and the heights they join at.
    Turned { rings: Vec<Ring>, joints: Vec<f64> },
    /// Its section in the plane across the axis at the origin, and the faces of each side.
    Straight {
        frame: Frame,
        sides: Vec<(Segment, Vec<FaceId>)>,
    },
}

/// One end of a hole.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// It opens there; the farthest its rim is read at.
    Open(f64),
    /// A flat floor.
    Floor(f64, FaceId),
    /// The point of its last cone.
    Point(f64),
}

impl End {
    const fn height(self) -> f64 {
        match self {
            Self::Open(h) | Self::Floor(h, _) | Self::Point(h) => h,
        }
    }
}

/// A hole, as found before it is filled.
#[derive(Debug, Clone)]
struct Hole {
    axis: Axis,
    profile: Profile,
    /// The low end and the high one.
    ends: [End; 2],
    /// Every face of it: walls, rings, floors.
    faces: BTreeSet<FaceId>,
    /// Half its width at the widest, mm.
    half: f64,
}

/// The surface face `f` lies on: its own, or for a NURBS or procedural face the plane, cylinder
/// or cone it is proved to be within the body's resolution.
fn surface_of(body: &Brep, f: FaceId, stop: &Stop) -> Option<Surface> {
    let face = body.face(f)?;
    match face.surface() {
        s @ (Surface::Nurbs(_) | Surface::Procedural(_)) => {
            let zone = Accuracy::new(body.resolution().zone())?;
            // O(the face's patches): one certificate, a leaf query.
            recognize(s, &face.uv_box()?, zone, &mut Budget::unlimited(), stop)
                .ok()?
                .map(|r| r.surface)
        }
        s => Some(s.clone()),
    }
}

/// A point of `face` and its normal out of the material, where it is a plane or reads as one.
fn flat_of(body: &Brep, face: Face<'_>, stop: &Stop) -> Option<(Point3, Vec3)> {
    matches!(surface_of(body, face.id(), stop)?, Surface::Plane(_))
        .then(|| outward(face, |_| true))?
}

/// A point of `face`'s rim in the middle of an edge that `reads`, and the face's normal there,
/// out of the material.
fn outward(face: Face<'_>, reads: impl Fn(Edge<'_>) -> bool) -> Option<(Point3, Vec3)> {
    face.uses().filter(|u| reads(u.edge())).find_map(|u| {
        let edge = u.edge();
        let (EdgeShape::Curve { curve, interval }, UseGeom::Pcurve { curve: on, .. }) =
            (edge.shape(), u.geom())
        else {
            return None;
        };
        let t = interval.mid();
        let n = face.surface().normal(on.point(t), [Approach::Above; 2])?;
        Some((curve.point(t), n.as_vec() * outward_sign(face)))
    })
}

/// Points along `edge` at equal steps, its ends among them.
fn points(edge: Edge<'_>) -> Vec<Point3> {
    match edge.shape() {
        EdgeShape::Curve { curve, interval } => (0..=STEPS)
            .map(|i| {
                curve.point(interval.min() + interval.length() * f64::from(i) / f64::from(STEPS))
            })
            .collect(),
        EdgeShape::Collapsed => vec![edge.start().point()],
    }
}

/// The face across `edge` from `f`, if there is one alone; `Some(f)` at a seam.
fn across(edge: Edge<'_>, f: FaceId) -> Option<FaceId> {
    let mut other = edge.fins().map(|n| n.face).filter(|&g| g != f);
    match (other.next(), other.next()) {
        (None, _) => Some(f),
        (Some(g), None) => Some(g),
        _ => None,
    }
}

/// `s` as a ring about `axis`: a coaxial cylinder or cone.
fn ring(axis: &Axis, s: &Surface, tol: f64) -> Option<(f64, f64)> {
    let (frame, r, slope) = match s {
        Surface::Cylinder(c) => (c.frame(), c.radius().mm(), 0.0),
        Surface::Cone(c) => (c.frame(), c.radius().mm(), c.slope()),
        _ => return None,
    };
    let z = frame.z().as_vec();
    let off = frame.origin() - axis.origin;
    let h = off.dot(axis.along);
    if !axis.parallel(z) || (off - axis.along * h).length() > tol {
        return None;
    }
    let slope = slope * z.dot(axis.along).signum();
    Some((r - slope * h, slope))
}

/// Whether two walls along one direction lie on one plane or one cylinder: both walls touch, so
/// only their turn and size are read.
fn alike(p: &Surface, q: &Surface, tol: f64) -> bool {
    match (p, q) {
        (Surface::Plane(p), Surface::Plane(q)) => {
            p.frame()
                .z()
                .as_vec()
                .cross(q.frame().z().as_vec())
                .length()
                <= PARALLEL
        }
        (Surface::Cylinder(p), Surface::Cylinder(q)) => {
            let (z, off) = (
                p.frame().z().as_vec(),
                q.frame().origin() - p.frame().origin(),
            );
            (p.radius().mm() - q.radius().mm()).abs() <= tol
                && z.cross(q.frame().z().as_vec()).length() <= PARALLEL
                && (off - z * off.dot(z)).length() <= tol
        }
        _ => false,
    }
}

/// Whether two rings are one surface over the heights `at`.
fn same_ring(p: (f64, f64), q: (f64, f64), at: [f64; 2], tol: f64) -> bool {
    at.iter()
        .all(|h| ((p.0 + p.1 * h) - (q.0 + q.1 * h)).abs() <= tol)
}

/// The lowest and highest of `at`.
fn span(at: impl IntoIterator<Item = f64>) -> [f64; 2] {
    at.into_iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], h| {
            [lo.min(h), hi.max(h)]
        })
}

/// The heights face `f`'s rim runs over.
fn rise(body: &Brep, f: FaceId, axis: &Axis) -> [f64; 2] {
    span(
        body.face(f)
            .into_iter()
            .flat_map(|w| w.uses().flat_map(|u| points(u.edge())).collect::<Vec<_>>())
            .map(|p| axis.height(p)),
    )
}

/// Whether plane face `f` is square to `axis` and every face beside it is in `walls`: a floor,
/// or the flat ring between two bores.
fn flat_within(body: &Brep, f: FaceId, axis: &Axis, walls: &BTreeSet<FaceId>, stop: &Stop) -> bool {
    body.face(f).is_some_and(|face| {
        flat_of(body, face, stop).is_some_and(|(_, n)| axis.parallel(n))
            && face
                .uses()
                .all(|u| across(u.edge(), f).is_some_and(|g| g == f || walls.contains(&g)))
    })
}

/// The hole whose walls turn about the axis of the cylinder or cone `start`.
fn turned(body: &Brep, start: FaceId, stop: &Stop) -> Option<Hole> {
    let tol = body.resolution().zone().mm();
    let first = surface_of(body, start, stop)?;
    let frame = match &first {
        Surface::Cylinder(c) => *c.frame(),
        Surface::Cone(c) => *c.frame(),
        _ => return None,
    };
    let axis = Axis {
        origin: frame.origin(),
        along: frame.z().as_vec(),
        x: frame.x().as_vec(),
    };
    // the rings, reached from wall to wall and across the flats between them
    let mut walls: BTreeMap<FaceId, (f64, f64)> = BTreeMap::new();
    walls.insert(start, ring(&axis, &first, tol)?);
    let mut near: BTreeSet<FaceId> = BTreeSet::new();
    let mut todo = vec![start];
    while let Some(f) = todo.pop() {
        for u in body.face(f)?.uses() {
            let g = across(u.edge(), f)?;
            if walls.contains_key(&g) || !near.insert(g) {
                continue;
            }
            if let Some(r) = surface_of(body, g, stop).and_then(|s| ring(&axis, &s, tol)) {
                walls.insert(g, r);
                near.remove(&g);
                todo.push(g);
            } else if flat_of(body, body.face(g)?, stop).is_some_and(|(_, n)| axis.parallel(n)) {
                // a flat ring: every face beside it turns about the axis too
                let round: Option<Vec<(FaceId, (f64, f64))>> = body
                    .face(g)?
                    .uses()
                    .map(|u| {
                        let h = across(u.edge(), g).filter(|&h| h != g)?;
                        Some((h, ring(&axis, &surface_of(body, h, stop)?, tol)?))
                    })
                    .collect();
                for (h, r) in round.into_iter().flatten() {
                    if walls.insert(h, r).is_none() {
                        near.remove(&h);
                        todo.push(h);
                    }
                }
            }
        }
    }
    let ids: BTreeSet<FaceId> = walls.keys().copied().collect();
    let flats: Vec<FaceId> = near
        .into_iter()
        .filter(|&g| flat_within(body, g, &axis, &ids, stop))
        .collect();
    // the pieces of one surface that touch are one ring
    let mut rings: Vec<(Ring, [f64; 2])> = Vec::new();
    let mut left = ids.clone();
    while let Some(f) = left.pop_first() {
        let (own, mut at) = (*walls.get(&f)?, rise(body, f, &axis));
        let mut faces = vec![f];
        let mut next = 0;
        while let Some(&g) = faces.get(next) {
            next += 1;
            for u in body.face(g)?.uses() {
                let h = across(u.edge(), g)?;
                let over = rise(body, h, &axis);
                if left.contains(&h) && same_ring(own, *walls.get(&h)?, over, tol) {
                    left.remove(&h);
                    at = [at[0].min(over[0]), at[1].max(over[1])];
                    faces.push(h);
                }
            }
        }
        let (r, slope) = own;
        rings.push((
            Ring {
                at: r,
                slope,
                faces,
            },
            at,
        ));
    }
    rings.sort_by(|a, b| (a.1[0] + a.1[1]).total_cmp(&(b.1[0] + b.1[1])));
    // the material is outside every wall
    for (r, _) in &rings {
        let (p, n) = outward(body.face(*r.faces.first()?)?, |_| true)?;
        if n.dot(p - axis.at(axis.height(p))) >= 0.0 {
            return None;
        }
    }
    // where each ring joins the next: at the circle they meet in, or at the flat between them
    let mut joints: Vec<f64> = Vec::new();
    for pair in rings.windows(2) {
        let [(a, _), (b, _)] = pair else { return None };
        let shared = |f: &FaceId| -> Vec<f64> {
            body.face(*f).map_or_else(Vec::new, |w| {
                w.uses()
                    .filter(|u| {
                        across(u.edge(), *f).is_some_and(|g| {
                            b.faces.contains(&g)
                                || (flats.contains(&g)
                                    && body.face(g).is_some_and(|flat| {
                                        beside(flat).iter().any(|(_, h)| b.faces.contains(h))
                                    }))
                        })
                    })
                    .map(|u| axis.height(u.edge().start().point()))
                    .collect()
            })
        };
        let [lo, hi] = span(a.faces.iter().flat_map(shared));
        if !lo.is_finite() || !hi.is_finite() || hi - lo > tol {
            return None;
        }
        joints.push(lo);
    }
    if joints.windows(2).any(|w| !matches!(w, [a, b] if b > a)) {
        return None;
    }
    // each end: a floor, a point or open
    let end = |(r, at): &(Ring, [f64; 2]), high: bool, joint: Option<f64>| -> Option<End> {
        let h = if high { at[1] } else { at[0] };
        for &g in &flats {
            let face = body.face(g)?;
            let level = axis.height(flat_of(body, face, stop)?.0);
            let on_ring = beside(face).iter().all(|(_, w)| r.faces.contains(w));
            if on_ring && joint.is_none_or(|j| (level - j).abs() > tol) {
                return Some(End::Floor(level, g));
            }
        }
        if r.radius(h).abs() <= tol && r.slope != 0.0 {
            return Some(End::Point(-r.at / r.slope));
        }
        Some(End::Open(h))
    };
    let lone = rings.len() == 1;
    let (low, high) = (rings.first()?, rings.last()?);
    let mut ends = [
        end(low, false, joints.first().copied())?,
        end(high, true, joints.last().copied())?,
    ];
    // a floor of a lone ring closes the end it is at
    if lone && let (End::Floor(h, f), true) = (ends[0], ends[0] == ends[1]) {
        let [lo, hi] = low.1;
        ends = if (h - lo).abs() <= (h - hi).abs() {
            [End::Floor(h, f), End::Open(hi)]
        } else {
            [End::Open(lo), End::Floor(h, f)]
        };
    }
    let half = rings
        .iter()
        .flat_map(|(r, at)| at.map(|h| r.radius(h)))
        .fold(0.0, f64::max);
    let mut faces = ids;
    faces.extend(flats);
    Some(Hole {
        axis,
        profile: Profile::Turned {
            rings: rings.into_iter().map(|(r, _)| r).collect(),
            joints,
        },
        ends,
        faces,
        half,
    })
}

/// Whether `s` runs along `along`: a plane that holds it, or a cylinder about it.
fn runs_along(s: &Surface, axis: &Axis) -> bool {
    match s {
        Surface::Plane(p) => p.frame().z().as_vec().dot(axis.along).abs() <= PARALLEL,
        Surface::Cylinder(c) => axis.parallel(c.frame().z().as_vec()),
        _ => false,
    }
}

/// The hole whose walls run along `along` from the wall `start`, and close round it.
fn straight(body: &Brep, start: FaceId, along: Vec3, stop: &Stop) -> Option<Hole> {
    let tol = body.resolution().zone().mm();
    let side = if along.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let origin = outward(body.face(start)?, |_| true)?.0;
    let frame = Frame::new(origin, along, side)?;
    let axis = Axis {
        origin,
        along: frame.z().as_vec(),
        x: frame.x().as_vec(),
    };
    let flat = |p: Point3| {
        let v = p - origin;
        Point2::new(v.dot(frame.x().as_vec()), v.dot(frame.y().as_vec()))
    };
    let ruling = |e: Edge<'_>| {
        let (a, b) = (e.start().point(), e.end().point());
        let v = b - a;
        let len = v.length();
        len > tol
            && axis.parallel(v * (1.0 / len))
            && points(e)
                .iter()
                .all(|&p| (flat(p) - flat(a)).length() <= tol)
    };
    // round the hole from corner to corner
    let mut sides: Vec<(Segment, Vec<FaceId>)> = Vec::new();
    let mut walls: BTreeSet<FaceId> = BTreeSet::new();
    let mut entry: Option<Point2> = None;
    let mut first: Option<Point2> = None;
    let mut at = start;
    loop {
        // the pieces of this wall's surface that touch, and the rulings it meets other walls at
        let own = surface_of(body, at, stop).filter(|s| runs_along(s, &axis))?;
        let mut faces = vec![at];
        let mut corners: Vec<(Point2, FaceId)> = Vec::new();
        let mut next = 0;
        while let Some(&f) = faces.get(next) {
            next += 1;
            for u in body.face(f)?.uses() {
                let g = across(u.edge(), f)?;
                if faces.contains(&g) {
                    continue;
                }
                if surface_of(body, g, stop).is_some_and(|s| alike(&s, &own, tol)) {
                    faces.push(g);
                } else if ruling(u.edge()) {
                    let p = flat(u.start().point());
                    if corners.iter().all(|(q, _)| (*q - p).length() > tol) {
                        corners.push((p, g));
                    }
                }
            }
        }
        let &[one, other] = corners.as_slice() else {
            return None;
        };
        let (from, to) = match entry {
            Some(p) if (other.0 - p).length() <= tol => (other, one),
            Some(p) if (one.0 - p).length() > tol => return None,
            _ => (one, other),
        };
        let on = body.face(at)?;
        // a point of the wall between its corners
        let mid = on
            .uses()
            .filter(|u| !ruling(u.edge()))
            .filter_map(|u| u.edge().middle())
            .map(flat)
            .find(|m| (*m - from.0).length() > tol && (*m - to.0).length() > tol)?;
        let segment = match &own {
            Surface::Cylinder(c) => {
                let centre = flat(c.frame().origin());
                let (a, b, m) = (from.0 - centre, to.0 - centre, mid - centre);
                let turn = |v: scx_num::vector2d::Vec2| {
                    let t = fmath::atan2(a.cross(v), a.dot(v));
                    if t < 0.0 {
                        t + core::f64::consts::TAU
                    } else {
                        t
                    }
                };
                let sense = if turn(m) < turn(b) {
                    Sense::Forward
                } else {
                    Sense::Reversed
                };
                Segment::arc(centre, from.0, to.0, sense)
            }
            _ => Segment::line(from.0, to.0),
        };
        first = first.or(Some(from.0));
        if faces.iter().any(|f| !walls.insert(*f)) {
            return None;
        }
        sides.push((segment, faces));
        entry = Some(to.0);
        if first.is_some_and(|p| (p - to.0).length() <= tol) {
            break;
        }
        at = to.1;
    }
    let region = Region::new(
        sides.iter().map(|(s, _)| *s).collect(),
        Vec::new(),
        body.resolution(),
    )
    .ok()?;
    // the material is outside: a step from the first wall out of it goes into the section
    let (p, n) = outward(body.face(start)?, |e| !ruling(e))?;
    let into = Point2::new(n.dot(frame.x().as_vec()), n.dot(frame.y().as_vec()));
    let boxed = sides.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |[x0, y0, x1, y1], (s, _)| {
            let q = s.start();
            [x0.min(q.x), y0.min(q.y), x1.max(q.x), y1.max(q.y)]
        },
    );
    let half = 0.5 * fmath::hypot(boxed[2] - boxed[0], boxed[3] - boxed[1]).max(tol)
        + sides
            .iter()
            .filter_map(|(_, f)| match surface_of(body, *f.first()?, stop)? {
                Surface::Cylinder(c) => Some(c.radius().mm()),
                _ => None,
            })
            .fold(0.0, f64::max);
    let q = flat(p);
    let step = Point2::new(q.x + 8.0 * tol * into.x, q.y + 8.0 * tol * into.y);
    if !matches!(region.classify(step), Ok(Place::Inside)) {
        return None;
    }
    let [lo, hi] = span(walls.iter().flat_map(|&f| rise(body, f, &axis)));
    let mut ends = [End::Open(lo), End::Open(hi)];
    let mut faces = walls.clone();
    for g in walls
        .iter()
        .filter_map(|&f| body.face(f))
        .flat_map(|f| beside(f).into_iter().map(|b| b.1).collect::<Vec<_>>())
        .filter(|g| !walls.contains(g))
        .collect::<BTreeSet<_>>()
    {
        if flat_within(body, g, &axis, &walls, stop) {
            let h = axis.height(flat_of(body, body.face(g)?, stop)?.0);
            let low = (h - lo).abs() <= (h - hi).abs();
            let [bottom, top] = &mut ends;
            *(if low { bottom } else { top }) = End::Floor(h, g);
            faces.insert(g);
        }
    }
    Some(Hole {
        axis,
        profile: Profile::Straight { frame, sides },
        ends,
        faces,
        half,
    })
}

/// The hole that has `start` as a wall, open at one end at least, or `None`.
fn hole_from(body: &Brep, start: FaceId, stop: &Stop) -> Option<Hole> {
    let made = turned(body, start, stop).or_else(|| {
        let s = surface_of(body, start, stop)?;
        let along: Vec<Vec3> = match &s {
            Surface::Cylinder(c) => vec![c.frame().z().as_vec()],
            Surface::Plane(_) => {
                // along a straight edge of it
                let mut dirs: Vec<Vec3> = Vec::new();
                for (e, _) in beside(body.face(start)?) {
                    let e = body.edge(e)?;
                    let v = e.end().point() - e.start().point();
                    let len = v.length();
                    let straight = len > 0.0
                        && points(e).iter().all(|&p| {
                            (p - e.start().point()).cross(v).length()
                                <= len * body.resolution().zone().mm()
                        });
                    let v = v * (1.0 / len.max(f64::MIN_POSITIVE));
                    if straight && dirs.iter().all(|d| d.cross(v).length() > PARALLEL) {
                        dirs.push(v);
                    }
                }
                dirs
            }
            _ => return None,
        };
        along
            .into_iter()
            .find_map(|a| straight(body, start, a, stop))
    })?;
    made.ends
        .iter()
        .any(|e| matches!(e, End::Open(_)))
        .then_some(made)
}

/// Whether something may open on the round `face`: it has a loop inside its own, or meets a face
/// beside it in several edges, as where a hole cuts the line it runs into a flat along. Read
/// first, so a round with no hole in it costs a walk of its edges.
fn opened(face: Face<'_>) -> bool {
    let mut met = BTreeSet::new();
    face.loops().len() > 1
        || beside(face)
            .into_iter()
            .any(|(_, g)| g != face.id() && !met.insert(g))
}

/// The faces across one face from `face` that something opens on and that turn about the axis of
/// the round `face`, where it is nearer than the corner `face`'s two flats run on to: the other
/// side of a sheet's bend. The flats meet there while the round is off, past the far side, so
/// both rounds come off and go back together. A far side that the corner stays within is left.
fn other_side(body: &Brep, face: Face<'_>, own: &Cylinder, stop: &Stop) -> Vec<FaceId> {
    let across: BTreeSet<FaceId> = beside(face)
        .into_iter()
        .filter_map(|(_, g)| body.face(g))
        .flat_map(beside)
        .map(|(_, h)| h)
        .filter(|&h| h != face.id() && body.face(h).is_some_and(opened))
        .collect();
    if across.is_empty() {
        return Vec::new();
    }
    let axis = Axis {
        origin: own.frame().origin(),
        along: own.frame().z().as_vec(),
        x: own.frame().x().as_vec(),
    };
    let tol = body.resolution().zone().mm();
    let r = own.radius().mm();
    let flats: Vec<Vec3> = beside(face)
        .into_iter()
        .filter_map(|(_, g)| flat_of(body, body.face(g)?, stop))
        .filter(|(p, n)| {
            n.dot(axis.along).abs() <= PARALLEL
                && ((*p - axis.origin).dot(*n).abs() - r).abs() <= tol
        })
        .map(|(_, n)| n)
        .collect();
    let corner = flats
        .iter()
        .flat_map(|n| flats.iter().map(|m| 1.0 + n.dot(*m)))
        .filter(|c| *c > PARALLEL)
        .map(|c| r * (2.0 / c).sqrt())
        .fold(r, f64::max);
    across
        .into_iter()
        .filter(|&h| {
            surface_of(body, h, stop)
                .filter(|s| matches!(s, Surface::Cylinder(_)))
                .and_then(|s| ring(&axis, &s, tol))
                .is_some_and(|(far, _)| far > r && far < corner)
        })
        .collect()
}

/// The rounds beside the asked planes that holes may open on.
#[derive(Default)]
struct Rounds {
    /// Cylinders along an asked plane and tangent to it, not asked themselves, where something opens on them
    /// or on the other side of their bend.
    beside: BTreeSet<FaceId>,
    /// Those something opens on, of `beside` and of the other sides ([`other_side`]).
    opened: BTreeSet<FaceId>,
}

/// The [`Rounds`] of `asks`.
fn rounds(body: &Brep, asks: &[(FaceId, Length)], cx: &mut Cx<'_>) -> Result<Rounds, OffsetError> {
    let asked = |f: FaceId| asks.iter().any(|a| a.0 == f);
    let mut out = Rounds::default();
    for &(f, _) in asks {
        let Some(face) = body.face(f) else { continue };
        let Some((_, n)) = flat_of(body, face, cx.stop) else {
            continue;
        };
        for (e, g) in beside(face) {
            if asked(g) || out.beside.contains(&g) {
                continue;
            }
            let Some(round) = body.face(g) else { continue };
            // A round along a straight line, its axis along the plane. A rim's round (a ring) comes
            // off with its holes in it (`scx_local`'s mouths) and is left to that; a wall that
            // stands on the plane, as each hole of a plate does, is told here too.
            let own = match surface_of(body, g, cx.stop) {
                Some(Surface::Cylinder(c)) if n.dot(c.frame().z().as_vec()).abs() <= PARALLEL => c,
                _ => continue,
            };
            let mut found = other_side(body, round, &own, cx.stop);
            found.extend(opened(round).then_some(g));
            found.retain(|h| !asked(*h));
            if !found.is_empty()
                && body.edge(e).is_some_and(|e| e.fins().count() == 2)
                && tangent(body, e, cx)?
            {
                out.beside.insert(g);
                out.opened.extend(found);
            }
        }
    }
    Ok(out)
}

/// The holes that open on `rounds`, each once.
fn holes(
    body: &Brep,
    asks: &[(FaceId, Length)],
    rounds: &BTreeSet<FaceId>,
    cx: &Cx<'_>,
) -> Result<Vec<Hole>, OffsetError> {
    let mut out: Vec<Hole> = Vec::new();
    let mut read: BTreeSet<FaceId> = BTreeSet::new();
    for face in rounds.iter().filter_map(|&r| body.face(r)) {
        // the faces beside it, and those that only touch its rim: a hole that reaches the line where
        // the flat runs into the round and stops there
        let near = beside(face).into_iter().map(|(_, g)| g);
        let touching = face
            .uses()
            .flat_map(|u| u.edge().ends().to_vec())
            .filter_map(|v| body.vertex(v))
            .flat_map(|v| {
                v.edges()
                    .flat_map(|e| e.fins().map(|n| n.face).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            });
        for g in near.chain(touching) {
            if g == face.id()
                || rounds.contains(&g)
                || asks.iter().any(|a| a.0 == g)
                || !read.insert(g)
            {
                continue;
            }
            let hole = hole_from(body, g, cx.stop);
            // a wall whose proof was stopped is no hole: the stop is the answer
            cx.stop.check().map_err(|_| OffsetError::Stopped)?;
            if let Some(hole) = hole
                && hole
                    .faces
                    .iter()
                    .all(|f| !rounds.contains(f) && asks.iter().all(|a| a.0 != *f))
            {
                read.extend(hole.faces.iter().copied());
                out.push(hole);
            }
        }
    }
    Ok(out)
}

/// The farthest the move takes a point of a round between two planes, each asked by its
/// distance or standing: the travel of their edge.
fn travel(body: &Brep, asks: &[(FaceId, Length)], rounds: &BTreeSet<FaceId>, stop: &Stop) -> f64 {
    let by = |f: FaceId| asks.iter().find(|a| a.0 == f).map_or(0.0, |a| a.1.mm());
    let mut far = asks.iter().map(|a| a.1.mm().abs()).fold(0.0, f64::max);
    for face in rounds.iter().filter_map(|&r| body.face(r)) {
        let flats: Vec<(FaceId, Vec3)> = beside(face)
            .into_iter()
            .filter_map(|(_, g)| Some((g, flat_of(body, body.face(g)?, stop)?.1)))
            .collect();
        for &(f, n) in flats.iter().filter(|p| asks.iter().any(|a| a.0 == p.0)) {
            for &(g, m) in flats.iter().filter(|p| p.0 != f) {
                let (a, b, c) = (by(f), by(g), n.dot(m));
                let sin = n.cross(m).length();
                if sin > PARALLEL {
                    far = far.max((a * a + b * b - 2.0 * a * b * c).max(0.0).sqrt() / sin);
                }
            }
        }
    }
    far
}

/// The refusal of the hole `hole` for `why`.
fn refused(hole: &Hole, why: HoleWhy) -> OffsetError {
    OffsetError::Unsupported(OffsetUnsupported::Hole {
        faces: hole.faces.iter().copied().collect(),
        why,
    })
}

/// What a tool's faces are: the faces of the hole each stands for, none for an open end.
type Roles = BTreeMap<FaceId, Vec<FaceId>>;

impl Hole {
    /// The solid that drills the hole, run on `past` its open ends; `None` where its axis makes no
    /// frame.
    fn tool(&self, past: f64, cx: &mut Cx<'_>) -> Result<Option<(Brep, Roles)>, MakeError> {
        let run = |end: End, out: f64| match end {
            End::Open(h) => h + out * past,
            end => end.height(),
        };
        let (lo, hi) = (run(self.ends[0], -1.0), run(self.ends[1], 1.0));
        let floor = |end: End| match end {
            End::Floor(_, f) => vec![f],
            End::Open(_) | End::Point(_) => Vec::new(),
        };
        let mut roles = Roles::new();
        let mm = Length::from_mm;
        match &self.profile {
            Profile::Straight { frame, sides } => {
                let outer = sides.iter().map(|(s, _)| *s).collect();
                let region = Region::new(outer, Vec::new(), cx.doc.resolution())?;
                let Made { body, faces } =
                    scx_make::extrude(&region, frame, Span::new(mm(lo), mm(hi)), cx)?;
                roles.insert(faces.start, floor(self.ends[0]));
                roles.insert(faces.end, floor(self.ends[1]));
                for (&w, (_, of)) in faces.walls.iter().flatten().zip(sides) {
                    roles.insert(w, of.clone());
                }
                Ok(Some((body, roles)))
            }
            Profile::Turned { rings, joints } => {
                let Axis { along, x, .. } = self.axis;
                if let ([ring], true) = (rings.as_slice(), rings.iter().all(|r| r.slope == 0.0)) {
                    let Some(frame) = Frame::new(self.axis.at(lo), along, x) else {
                        return Ok(None);
                    };
                    let made = scx_make::cylinder(&frame, mm(ring.at), mm(hi - lo), cx)?;
                    roles.insert(made.faces.bottom, floor(self.ends[0]));
                    roles.insert(made.faces.top, floor(self.ends[1]));
                    roles.insert(made.faces.wall, ring.faces.clone());
                    return Ok(Some((made.body, roles)));
                }
                // The section, the axis its y: what each segment stands for beside it.
                let mut at: Vec<(Point2, Vec<FaceId>)> =
                    vec![(Point2::new(0.0, lo), floor(self.ends[0]))];
                for (i, r) in rings.iter().enumerate() {
                    let from = i.checked_sub(1).and_then(|j| joints.get(j)).copied();
                    let to = joints.get(i).copied();
                    // a cone narrowing past an open end stops at its point
                    let point = if r.slope == 0.0 {
                        None
                    } else {
                        Some(-r.at / r.slope)
                    };
                    let from = from.unwrap_or_else(|| match point {
                        Some(p) if r.slope > 0.0 => lo.max(p),
                        _ => lo,
                    });
                    let to = to.unwrap_or_else(|| match point {
                        Some(p) if r.slope < 0.0 => hi.min(p),
                        _ => hi,
                    });
                    at.push((Point2::new(r.radius(from).max(0.0), from), r.faces.clone()));
                    // the flat above it, or the high end
                    let above = if to == hi {
                        floor(self.ends[1])
                    } else {
                        Vec::new()
                    };
                    at.push((Point2::new(r.radius(to).max(0.0), to), above));
                }
                let top = at.last().map_or(hi, |p| p.0.y);
                at.push((Point2::new(0.0, top), Vec::new()));
                if let Some(low) = at.get(1).map(|p| p.0.y)
                    && let Some(p) = at.first_mut()
                {
                    p.0.y = low;
                }
                // no segment between two places the resolution holds as one
                let tol = cx.doc.resolution().zone().mm();
                let mut kept: Vec<(Point2, Vec<FaceId>)> = Vec::new();
                for (p, of) in at {
                    match kept.last_mut() {
                        Some(l) if (l.0 - p).length() <= tol => l.1 = of,
                        _ => kept.push((p, of)),
                    }
                }
                let ends = kept.iter().map(|p| p.0).cycle().skip(1);
                let outer = kept
                    .iter()
                    .zip(ends)
                    .map(|((p, _), q)| Segment::line(*p, q))
                    .collect();
                let region = Region::new(outer, Vec::new(), cx.doc.resolution())?;
                let Some(frame) = Frame::new(self.axis.origin, x.cross(along), x) else {
                    return Ok(None);
                };
                let made = scx_make::revolve(&region, &frame, Turn::Full, cx)?;
                for (w, (_, of)) in made.faces.walls.iter().flatten().zip(&kept) {
                    for f in w.faces() {
                        roles.insert(f, of.clone());
                    }
                }
                Ok(Some((made.body, roles)))
            }
        }
    }

    /// `moved` with the hole drilled in it, `past` its open ends.
    fn drilled(
        &self,
        moved: Done<Offset>,
        past: f64,
        cx: &mut Cx<'_>,
    ) -> Result<Done<Offset>, OffsetError> {
        let (tool, roles) = self
            .tool(past, cx)
            .map_err(|e| match e {
                MakeError::Stopped(_) => OffsetError::Stopped,
                _ => refused(self, HoleWhy::Tool),
            })?
            .ok_or_else(|| refused(self, HoleWhy::Tool))?;
        let mut cut = match solid_boolean(&moved.body, &tool, BooleanOp::Subtract, cx) {
            Ok(cut) => cut,
            Err(BooleanError::Cancelled) => return Err(OffsetError::Stopped),
            Err(_) => return Err(refused(self, HoleWhy::Drill)),
        };
        // what the tool left: its walls in one piece, and no open end
        let left: BTreeMap<FaceId, FaceId> = cut
            .body
            .faces()
            .filter_map(|f| {
                let of = cut.changes.faces.origins(f.id())?;
                of.iter().find_map(|o| match *o {
                    Origin::Operand(op, Entity::Face(t)) if op.raw() == 1 => Some((f.id(), t)),
                    _ => None,
                })
            })
            .collect();
        let open = |t: &FaceId| roles.get(t).is_none_or(Vec::is_empty);
        if left.values().any(|t| open(t) && !self.flat(&tool, *t)) {
            return Err(refused(self, HoleWhy::Short));
        }
        let Some((&start, _)) = left.first_key_value() else {
            return Err(refused(self, HoleWhy::Gone));
        };
        let mut seen = BTreeSet::from([start]);
        let mut todo = vec![start];
        while let Some(f) = todo.pop() {
            for (_, g) in cut.body.face(f).map_or_default(beside) {
                if left.contains_key(&g) && seen.insert(g) {
                    todo.push(g);
                }
            }
        }
        if seen.len() != left.len() {
            return Err(refused(self, HoleWhy::SecondWall));
        }
        named(&mut cut.changes, &roles);
        Ok(moved.then(cut.kind()))
    }

    /// Whether the tool's face `t`, which stands for no face of the hole, is a flat ring between
    /// two of its walls and not an open end.
    fn flat(&self, tool: &Brep, t: FaceId) -> bool {
        let Some((p, _)) = tool.face(t).and_then(|f| flat_of(tool, f, &Stop::new())) else {
            return false;
        };
        let Profile::Turned { joints, .. } = &self.profile else {
            return false;
        };
        let (h, tol) = (self.axis.height(p), tool.resolution().zone().mm());
        joints.iter().any(|j| (j - h).abs() <= tol)
    }
}

/// `changes` with the tool's faces named as the faces of the hole they stand for.
fn named(changes: &mut Changes, roles: &Roles) {
    renamed(changes, &|o| match o {
        Origin::Operand(op, Entity::Face(t)) if op.raw() == 1 => roles
            .get(&t)
            .into_iter()
            .flatten()
            .map(|&f| Origin::Face(f))
            .collect(),
        Origin::Operand(op, e) if op.raw() == 0 => Origin::of(e).into_iter().collect(),
        Origin::Operand(..) => Vec::new(),
        o => vec![o],
    });
}

/// A body with the holes through the rounds that follow a move filled, and the holes.
pub(crate) struct Filled {
    /// The body without the holes.
    pub(crate) cut: Done<Offset>,
    /// The asked faces on it.
    pub(crate) asks: Vec<(FaceId, Length)>,
    holes: Vec<Hole>,
    past: f64,
}

/// `body` with the holes filled that open on a round which follows the move of `asks` (module
/// docs), or `None` where there is none.
///
/// # Errors
///
/// [`HoleWhy::Fill`] where a hole does not fill; a stop and a spent budget.
pub(crate) fn filled(
    body: &Brep,
    asks: &[(FaceId, Length)],
    offsetting: Offsetting<'_>,
    cx: &mut Cx<'_>,
) -> Result<Option<Filled>, OffsetError> {
    if !matches!(offsetting, Offsetting::Faces) {
        return Ok(None);
    }
    let rounds = rounds(body, asks, cx)?;
    let holes = holes(body, asks, &rounds.opened, cx)?;
    let Some(first) = holes.first() else {
        return Ok(None);
    };
    let faces: Vec<FaceId> = holes.iter().flat_map(|h| h.faces.iter().copied()).collect();
    let cut = match scx_local::delete_faces(body, &faces, cx) {
        Ok(cut) => cut,
        Err(LocalError::Stopped) => return Err(OffsetError::Stopped),
        Err(_) => {
            // Read for the refusal's name alone: the first hole that does not close by itself.
            // perf: one deletion for each of several holes, on a refusal only.
            let mut which = first;
            for hole in holes.iter().filter(|_| holes.len() > 1) {
                let own: Vec<FaceId> = hole.faces.iter().copied().collect();
                match scx_local::delete_faces(body, &own, cx) {
                    Ok(_) => {}
                    Err(LocalError::Stopped) => return Err(OffsetError::Stopped),
                    Err(_) => {
                        which = hole;
                        break;
                    }
                }
            }
            return Err(refused(which, HoleWhy::Fill));
        }
    };
    let mut on: Vec<(FaceId, Length)> = Vec::new();
    for &(f, d) in asks {
        for g in cut.changes.faces.kept(f) {
            if on.iter().all(|a| a.0 != g) {
                on.push((g, d));
            }
        }
    }
    let stood: BTreeSet<FaceId> = rounds
        .beside
        .iter()
        .flat_map(|&r| cut.changes.faces.kept(r))
        .collect();
    if !crate::blends::follow_asks(&cut.body, &on, offsetting, &stood, cx)? {
        return Ok(None);
    }
    let far = travel(&cut.body, &on, &stood, cx.stop);
    let past = far + holes.iter().map(|h| h.half).fold(0.0, f64::max);
    Ok(Some(Filled {
        cut: cut.kind(),
        asks: on,
        holes,
        past,
    }))
}

impl Filled {
    /// The body without the holes `moved`, with each drilled again.
    ///
    /// # Errors
    ///
    /// [`HoleWhy`]'s, naming the hole; a stop.
    pub(crate) fn drilled(
        self,
        moved: Done<Offset>,
        cx: &mut Cx<'_>,
    ) -> Result<Done<Offset>, OffsetError> {
        let mut done = self.cut.then(moved);
        for hole in &self.holes {
            done = hole.drilled(done, self.past, cx)?;
        }
        Ok(done)
    }
}

// Written for solidcorex. Apache-2.0.
//! A flat face as its outline: the plane it lies in, the box it covers there, how it comes
//! flush on another face it looks at, and the motion that carries it onto a plane (PF5069,
//! research 107 slice S3; SolidCraft's `cad_geom::plane_geom`, whole).
//!
//! | SolidCraft (`cad_geom::plane_geom`) | here |
//! |---|---|
//! | `FlatOutline { normal: Vec3, points, circles: Vec<(centre, rim)> }` | [`FlatOutline`]: the normal a [`UnitVec3`], a circle its centre and radius |
//! | `FlatOutline::{plane, shadow, anchor, moved, flush_target, centre}` | the same names; an empty outline has no shadow (`None`, not an inverted box) |
//! | `FlushTarget`, `flush_gap -> Option<(f64, Vec3)>` | [`FlushTarget`], [`flush_gap`] (the normal is the target's own `plane.z()`) |
//! | `PlaneGeom::matches_oriented_face` | [`looks_the_same_way`] |
//! | `FaceOntoPlane`, `face_onto_plane` | [`FaceOntoPlane`], [`face_onto_plane`]; a zero normal cannot be given |
//! | `PlaneGeom::from_normal` | [`super::datum::sketch_plane`] |

use scx_num::extent2d::{Extent2d, Hull2d};
use scx_num::fmath;
use scx_num::frame::Frame;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, UnitVec3, Vec3};

use super::datum::sketch_plane;

/// How near parallel (`1 - |cos|`) a target is to be met by an offset, no turn (the pin's).
const PARALLEL: f64 = 1e-9;

/// A round edge of a flat face: the circle's centre and its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rim {
    /// The centre.
    pub centre: Point3,
    /// The radius.
    pub radius: f64,
}

/// A flat face's outline from its exact edges. A disc or a ring has no points, only rims.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatOutline {
    /// The face's outward normal.
    pub normal: UnitVec3,
    /// Its corners and the middles of its straight edges.
    pub points: Vec<Point3>,
    /// Its round edges.
    pub rims: Vec<Rim>,
}

impl FlatOutline {
    /// The face's plane ([`sketch_plane`]) through [`FlatOutline::anchor`]. `None` for an
    /// outline with no point and no rim, or an anchor that is not finite.
    #[must_use]
    pub fn plane(&self) -> Option<Frame> {
        sketch_plane(self.anchor()?, *self.normal).ok()
    }

    /// The box the outline covers in `plane`'s x and y, seen along its normal: its points, and
    /// each rim as far as its radius reaches along the two axes. `None` with no outline.
    #[must_use]
    pub fn shadow(&self, plane: &Frame) -> Option<Extent2d> {
        let seen = |p: Point3| {
            let q = plane.to_local(p);
            Point2::new(q.x, q.y)
        };
        let mut area = Hull2d::default();
        for &p in &self.points {
            area.add(seen(p));
        }
        for rim in &self.rims {
            let (c, r) = (seen(rim.centre), Vec2::new(rim.radius, rim.radius));
            area.add(c - r);
            area.add(c + r);
        }
        area.finish()
    }

    /// A point of the face's plane: the outline's first point, else its first rim's centre.
    #[must_use]
    pub fn anchor(&self) -> Option<Point3> {
        let rim = || self.rims.first().map(|r| r.centre);
        self.points.first().copied().or_else(rim)
    }

    /// The outline moved by `by`.
    #[must_use]
    pub fn moved(&self, by: Vec3) -> Self {
        let rim = |r: &Rim| Rim {
            centre: r.centre + by,
            radius: r.radius,
        };
        Self {
            normal: self.normal,
            points: self.points.iter().map(|&p| p + by).collect(),
            rims: self.rims.iter().map(rim).collect(),
        }
    }

    /// The face made ready to be met flush: its plane and its shadow there. `None` as
    /// [`FlatOutline::plane`].
    #[must_use]
    pub fn flush_target(&self) -> Option<FlushTarget> {
        let plane = self.plane()?;
        let shadow = self.shadow(&plane)?;
        Some(FlushTarget { plane, shadow })
    }

    /// The centre of the box the outline covers in its own plane: a rectangle's centre, a
    /// disc's or a ring's centre. `None` as [`FlatOutline::plane`].
    #[must_use]
    pub fn centre(&self) -> Option<Point3> {
        let FlushTarget { plane, shadow } = self.flush_target()?;
        let mid = shadow.mid();
        let centre = plane.to_world(Point3::new(mid.x, mid.y, 0.0));
        centre.is_finite().then_some(centre)
    }
}

/// A flat face made ready to be met flush, worked out once ([`FlatOutline::flush_target`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlushTarget {
    /// The face's plane, z the face's outward normal.
    pub plane: Frame,
    /// The box the face's outline covers in that plane.
    pub shadow: Extent2d,
}

/// How high the flat face `moving`, moved on by `by`, stands above the plane of `target`, which
/// it looks at: moving it by minus that along the target's normal puts the two in one plane,
/// facing.
///
/// `None` when the normals are not opposite to within `facing` (the largest `1 + cos` of the
/// angle between them still taken as facing), when the two shadows on the target's plane do not
/// meet, or when `moving` has no outline.
#[must_use]
pub fn flush_gap(moving: &FlatOutline, by: Vec3, target: &FlushTarget, facing: f64) -> Option<f64> {
    if moving.normal.dot(*target.plane.z()) > facing - 1.0 {
        return None;
    }
    let moved = moving.moved(by);
    if moved
        .shadow(&target.plane)?
        .are_disjoint(&target.shadow, 0.0)
    {
        return None;
    }
    let gap = target.plane.to_local(moved.anchor()?).z;
    gap.is_finite().then_some(gap)
}

/// Whether a flat face through `point` with outward normal `normal` is the oriented plane
/// `plane`: the cosine between the normals is above `min_alignment`, and `point` is no farther
/// than `max_height` from the plane.
#[must_use]
pub fn looks_the_same_way(
    plane: &Frame,
    point: Point3,
    normal: UnitVec3,
    min_alignment: f64,
    max_height: f64,
) -> bool {
    normal.dot(*plane.z()) > min_alignment && plane.to_local(point).z.abs() <= max_height
}

/// How a flat face is carried onto a target plane ([`face_onto_plane`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaceOntoPlane {
    /// The target is parallel to the face: move the face this far along its normal.
    Offset(f64),
    /// The target is at an angle: turn the face, then move it.
    Turn {
        /// A point on the turn's axis: the point of the face that was given.
        origin: Point3,
        /// The turn's axis, right-handed.
        axis: UnitVec3,
        /// The turn in radians, at most a quarter turn.
        angle: f64,
        /// The move after the turn, along the face's new normal.
        translate: Vec3,
    },
}

/// The motion that puts the flat face through `at` with normal `normal` onto the plane
/// `target`.
///
/// A target within 1e-9 of parallel (`1 - |cos|`, either way round) is met by an offset along
/// the face's normal. Any other target: the face turns about `at` by the smaller angle that
/// makes it parallel to the target, so it keeps facing out of its body, then moves along its
/// new normal onto the target. `None` when a coordinate of `at` is not finite.
#[must_use]
pub fn face_onto_plane(at: Point3, normal: UnitVec3, target: &Frame) -> Option<FaceOntoPlane> {
    if !at.is_finite() {
        return None;
    }
    let to_target = target.origin() - at;
    let along = normal.dot(*target.z());
    if along.abs() >= 1.0 - PARALLEL {
        return Some(FaceOntoPlane::Offset(to_target.dot(*normal)));
    }
    // The target's side that the face already looks to: a turn of at most a quarter turn.
    let to = if along < 0.0 { -target.z() } else { target.z() };
    let (sine, axis) = normal.cross(*to).length_and_unit()?;
    Some(FaceOntoPlane::Turn {
        origin: at,
        axis,
        angle: fmath::atan2(sine, normal.dot(*to)),
        translate: to * to_target.dot(*to),
    })
}

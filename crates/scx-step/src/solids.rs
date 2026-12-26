// Written for solidcorex. Apache-2.0.
//! The solids a file gives by their construction alone, not by their faces: the primitives of
//! ISO 10303-42 (`BLOCK`, `SPHERE`, ...).
//!
//! `scx-make` makes each of them, so what is here only says how the sizes and the placement of
//! the file are those of its constructors. The read decides what the data alone does
//! ([`read()`]): a body with a fault there is [`Skipped`](crate::Skipped) with it. The build
//! ([`build()`]) makes the body, in the document's resolution, and a body it cannot make is
//! [`Unbuilt`](crate::Unbuilt).
//!
//! Such a body has no shell, face, edge or vertex in the file: [`ImportedBody::shells`] is empty,
//! and so are the entities of its [`Built`](crate::Built).

use scx_brep::Brep;
use scx_brep::op::Cx;
use scx_make::{MakeError, block, cone, cylinder, sphere, torus, wedge};
use scx_num::budget::Budget;
use scx_num::error::ErrorKind;
use scx_num::fmath;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::error::{EntityCause, InvalidValue};
use scx_p21::part42::geom::{Axis1, Placement, Solid};
use scx_p21::part42::read::Reader;
use scx_p21::product::{BodyKind, body_kind};
use scx_p21::units::Units;
use scx_p21::{Exchange, P21Error};

use crate::geom::{default_ref, frame};
use crate::import::BuildError;
use crate::{ImportedBody, ShellPlan, SolidOrSheet};

/// Whether the body `#id` is given by its construction.
pub(crate) fn is_constructed(ex: &Exchange, id: u64) -> bool {
    let kind = ex.get(id).and_then(|e| body_kind(e.name()));
    kind.is_some_and(BodyKind::is_constructed)
}

/// A solid as `scx-make` is asked for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Plan {
    /// The box from the frame's origin.
    Block(Frame, [f64; 3]),
    /// The cylinder of a radius from the frame's origin up to a height.
    Cylinder(Frame, f64, f64),
    /// The cone of a radius at the frame's origin and one at a height.
    Cone(Frame, [f64; 2], f64),
    /// The ball of a radius about the frame's origin.
    Sphere(Frame, f64),
    /// The ring of a major and a minor radius about the frame's z axis.
    Torus(Frame, [f64; 2]),
    /// The box from the frame's origin that is so long in x at the end of its y.
    Wedge(Frame, [f64; 3], f64),
}

/// The solid `#id` in millimetres, its placement made a frame.
///
/// # Errors
///
/// What the data has wrong, at the entity that has it: [`Reader::solid`]'s causes, and a
/// placement whose directions make no frame.
pub(crate) fn read(ex: &Exchange, id: u64, units: Units) -> Result<Plan, P21Error> {
    let placed = |p: Option<Frame>| {
        let why = EntityCause::Invalid(InvalidValue::SolidPlacement);
        p.ok_or_else(|| P21Error::entity(id, why))
    };
    let at = |p: &Placement| placed(frame(p));
    let about = |a: Axis1| {
        placed(frame(&Placement {
            origin: a.origin,
            axis: a.direction,
            ref_direction: None,
        }))
    };
    let solid = Reader::new(ex, units).solid(id)?;
    Ok(match solid {
        Solid::Block { position, size } => Plan::Block(at(&position)?, size),
        Solid::Cylinder {
            position,
            height,
            radius,
        } => Plan::Cylinder(about(position)?, radius, height),
        Solid::Cone {
            position,
            height,
            radius,
            semi_angle,
        } => {
            // It widens against the axis, from its narrow end at the location: up the frame of
            // the axis turned.
            let f = about(position)?;
            let down = -f.z().as_vec();
            let down = placed(Frame::new(f.origin(), down, default_ref(down)))?;
            let base = radius + height * fmath::tan(semi_angle);
            Plan::Cone(down, [radius, base], height)
        }
        Solid::Sphere {
            radius,
            centre: [x, y, z],
        } => {
            let centre = Frame::new(Point3::new(x, y, z), Vec3::Z, Vec3::X);
            Plan::Sphere(placed(centre)?, radius)
        }
        Solid::Torus {
            position,
            major_radius,
            minor_radius,
        } => Plan::Torus(about(position)?, [major_radius, minor_radius]),
        Solid::Wedge {
            position,
            size,
            ltx,
        } => Plan::Wedge(at(&position)?, size, ltx),
        _ => {
            let why = EntityCause::WrongType {
                expected: "a solid this crate builds",
                found: ex.get(id).map_or("", |e| e.name()).to_owned(),
            };
            return Err(P21Error::entity(id, why));
        }
    })
}

/// What the solid `#id` is planned as where [`read()`] reads it: a solid of no shells, as the build
/// reads it again.
///
/// # Errors
///
/// As [`read()`].
pub(crate) fn plan(
    ex: &Exchange,
    id: u64,
    units: Units,
) -> Result<(SolidOrSheet, Vec<ShellPlan>), P21Error> {
    read(ex, id, units).map(|_| (SolidOrSheet::Solid, Vec::new()))
}

/// The body of `body`, a solid given by its construction, on what is left of `work`.
///
/// # Errors
///
/// [`BuildError::Malformed`] as [`read()`], and [`BuildError::Solid`] with the constructor's
/// refusal: a size within the document's resolution, or more of a body than its numbers hold.
pub(crate) fn build(
    ex: &Exchange,
    body: &ImportedBody,
    cx: &mut Cx<'_>,
    work: &mut Budget,
) -> Result<Brep, BuildError> {
    let plan = read(ex, body.entity, body.context.units)?;
    cx.metered(work, |cx| made(&plan, cx)).map_err(|cause| {
        if cause.kind() == ErrorKind::Cancelled {
            return BuildError::Cancelled;
        }
        BuildError::Solid {
            entity: body.entity,
            cause: Box::new(cause),
        }
    })
}

fn made(plan: &Plan, cx: &mut Cx<'_>) -> Result<Brep, MakeError> {
    let mm = Length::from_mm;
    Ok(match *plan {
        Plan::Block(at, size) => block(&at, size.map(mm), cx)?.body,
        Plan::Cylinder(at, radius, height) => cylinder(&at, mm(radius), mm(height), cx)?.body,
        Plan::Cone(at, radii, height) => cone(&at, radii.map(mm), mm(height), cx)?.body,
        Plan::Sphere(at, radius) => sphere(&at, mm(radius), cx)?.body,
        Plan::Torus(at, [major, minor]) => torus(&at, mm(major), mm(minor), cx)?.body,
        Plan::Wedge(at, size, ltx) => {
            let top = [mm(0.0), mm(ltx)];
            let along = [mm(0.0), mm(size[2])];
            wedge(&at, size.map(mm), top, along, cx)?.body
        }
    })
}

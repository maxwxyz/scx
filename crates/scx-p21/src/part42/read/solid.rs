// Written for solidcorex. Apache-2.0.
//! The solids a file gives by their construction alone, not by their faces: the primitives of
//! ISO 10303-42 (`block`, `right_circular_cylinder`, ...), read into [`Solid`].
//!
//! What the data alone refuses is refused here: a size that is not above zero, sizes that
//! contradict one another. A size too small for a body, and directions that make no frame, are
//! the kernel's to refuse.

use super::super::geom::{Axis1, Placement, Solid};
use super::{Fields, MAX_SEMI_ANGLE, Reader, Result, entity, invalid, positive, unsupported};
use crate::error::InvalidValue;

impl Reader<'_> {
    /// The solid `#id`, one given by its construction.
    ///
    /// # Errors
    ///
    /// The solid's fault, or that of what it is placed by; [`Unsupported`] for an entity of
    /// another kind.
    ///
    /// [`Unsupported`]: crate::P21Error::Unsupported
    pub fn solid(&self, id: u64) -> Result<Solid> {
        let e = entity(self.ex, id)?;
        let f = Fields::of(id, e);
        let size = |i: usize| {
            let size = self.length(f, i)?;
            positive(id, size, InvalidValue::SolidSize)
        };
        match e.name() {
            // (name, position, x, y, z)
            "BLOCK" => Ok(Solid::Block {
                size: [size(2)?, size(3)?, size(4)?],
                position: self.placed(f)?,
            }),
            // (name, position, height, radius)
            "RIGHT_CIRCULAR_CYLINDER" => Ok(Solid::Cylinder {
                height: size(2)?,
                radius: size(3)?,
                position: self.about(f)?,
            }),
            // (name, position, height, radius, semi_angle)
            "RIGHT_CIRCULAR_CONE" => {
                let height = size(2)?;
                let radius = self.length(f, 3)?;
                let semi_angle = self.angle(f, 4)?;
                // Of no semi-angle it is the cylinder the same numbers give, as a
                // `CONICAL_SURFACE` of none is; without a radius too it is a line.
                let shape = radius >= 0.0
                    && (0.0..MAX_SEMI_ANGLE).contains(&semi_angle)
                    && (radius > 0.0 || semi_angle > 0.0);
                if !shape {
                    return invalid(id, InvalidValue::SolidCone);
                }
                Ok(Solid::Cone {
                    height,
                    radius,
                    semi_angle,
                    position: self.about(f)?,
                })
            }
            // (name, radius, centre)
            "SPHERE" => Ok(Solid::Sphere {
                radius: size(1)?,
                centre: self.point(f.reference(2)?).map_err(|e| e.within(id))?,
            }),
            // (name, position, major_radius, minor_radius)
            "TORUS" => {
                let (major_radius, minor_radius) = (size(2)?, size(3)?);
                if major_radius <= minor_radius {
                    return invalid(id, InvalidValue::SolidTorus);
                }
                Ok(Solid::Torus {
                    major_radius,
                    minor_radius,
                    position: self.about(f)?,
                })
            }
            // (name, position, x, y, z, ltx)
            "RIGHT_ANGULAR_WEDGE" => {
                let size = [size(2)?, size(3)?, size(4)?];
                let ltx = self.length(f, 5)?;
                if !(0.0..size[0]).contains(&ltx) {
                    return invalid(id, InvalidValue::SolidWedge);
                }
                Ok(Solid::Wedge {
                    size,
                    ltx,
                    position: self.placed(f)?,
                })
            }
            name => Err(unsupported(id, name)),
        }
    }

    /// The `AXIS2_PLACEMENT_3D` that a solid's second attribute is.
    fn placed(&self, f: Fields<'_>) -> Result<Placement> {
        self.placement(f.reference(1)?).map_err(|e| e.within(f.id))
    }

    /// The `AXIS1_PLACEMENT` that a solid's second attribute is.
    fn about(&self, f: Fields<'_>) -> Result<Axis1> {
        self.axis1(f.reference(1)?).map_err(|e| e.within(f.id))
    }
}

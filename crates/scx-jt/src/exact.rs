// Written for solidcorex. Apache-2.0.
//! [`Exact::read`]: a part's exact shape as a [`Model`], which `scx-cadir` turns into a body
//! with checks (§7.2, Annex F).
//!
//! Planes, cylinders, cones, balls, rings and B-splines are read, with lines, circles, ellipses,
//! B-splines and pieces of them as edges. Any other surface or curve stands in the model as
//! `Other` with its name, so that whoever builds the body refuses that face and no more.

use scx_cadir_model::Model;

use crate::element::Element;
use crate::error::{Finding, JtError, Unsupported};
use crate::file::{File, SegmentKind};
use crate::guid::Guid;
use crate::kinds;
use crate::limits::Limits;
use crate::structure::Component;
use crate::unit::Unit;

mod body;
mod layout;
mod nodes;
#[cfg(test)]
mod tests;

/// The exact shape in one segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Exact {
    /// The bodies.
    pub model: Model,
    /// The faces' ids in the model, in the order of the mesh's face groups: body by body, by
    /// their identifiers in the file (§11.13).
    pub face_groups: Vec<String>,
}

impl Exact {
    /// Read a segment of type 17. Its lengths are taken to be in `unit`.
    ///
    /// # Errors
    ///
    /// What [`File::segment`] refuses; [`Unsupported`] for a segment of another type or whose
    /// bodies are in another segment, for a wire or general body, for a part with a scale
    /// factor, and for a stream whose nodes the reference does not describe; a [`Refusal`](crate::Refusal) for
    /// one that is not valid.
    pub fn read(
        file: &File<'_>,
        segment: Guid,
        unit: Unit,
        limits: &Limits,
    ) -> Result<Self, JtError> {
        let segment = file.segment(segment, limits)?;
        if segment.kind != SegmentKind::XtBrep {
            return Err(Unsupported::ExactKind.into());
        }
        let element = Element::only(segment.bytes())?;
        if element.type_id != kinds::XT {
            return Err(Unsupported::ExactKind.into());
        }
        let mut at = element.data;
        at.u8()?;
        if at.u8()? != 0 {
            return Err(Unsupported::SharedBodies.into());
        }
        // The version that wrote it, which the reference calls informative.
        at.take(3 * 4)?;
        if at.u8()? != 0 {
            return Err(Unsupported::Encoding.into());
        }
        let length = at.count(1)?;
        let stream = at.take(length)?;
        body::model(&nodes::Nodes::read(stream, limits)?, stream.len(), unit)
    }

    /// Whether every vertex lies in the box the component's mesh states, within the chord
    /// tolerance it states: a finding where one does not, as with a shape in another unit.
    /// `None` too where the component states no box or no tolerance.
    #[must_use]
    pub fn compare(&self, component: &Component) -> Option<Finding> {
        let [low, high] = component.stated_box()?;
        // The box is in single precision.
        let size = low.to_vec().length().max(high.to_vec().length());
        let room = component.chord.first()? + size * f64::from(f32::EPSILON);
        let mm = self.model.units.millimetres();
        let (low, high) = (low.to_array(), high.to_array());
        let inside = self.model.vertices.iter().all(|v| {
            let sides = low.iter().zip(&high).zip(&v.point);
            sides
                .into_iter()
                .all(|((l, h), x)| (l - room..=h + room).contains(&(x * mm)))
        });
        (!inside).then_some(Finding::ExactDiffers)
    }
}

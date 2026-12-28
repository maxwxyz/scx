// Written for solidcorex. Apache-2.0.
//! The editable inputs of a gear, before its tooth outline is worked out.

use scx_teeth::InvoluteRack;

use crate::toothed::Fill;

/// Which tooth outline to make from the rack, independently of the fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GearForm {
    /// Teeth pointing outwards, made by [`InvoluteRack::cut`].
    External,
    /// Teeth pointing inwards, made by [`InvoluteRack::internal`].
    Internal,
}

/// The inputs for rebuilding a [`crate::Gear`]. The application supplies the frame,
/// including the direction of the first tooth, each time it builds the gear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GearParams {
    /// The eight values as supplied: `module` and `thinning` in mm, `teeth` as a count,
    /// `pressure_angle` in radians, and `addendum`, `dedendum`, `shift` and `tip_round`
    /// in multiples of the module.
    pub rack: InvoluteRack,
    /// Whether to make external or internal teeth.
    pub form: GearForm,
    /// Material inside the outline with an optional bore, or outside it up to a rim.
    /// Both radii are in mm. A missing bore stays `None`.
    pub fill: Fill,
    /// The face width along the gear axis, in mm.
    pub width: f64,
    /// The maximum distance of each cubic span from the exact flank, in mm.
    pub within: f64,
}

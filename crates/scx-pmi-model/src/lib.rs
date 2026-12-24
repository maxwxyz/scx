// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The semantic PMI of a part as plain data, on scx-num only, so an application can hold, make
//! and compare it without linking scx's STEP or topology crates.
//!
//! Every record is generic over the item it names: `scx-step` reads a file's onto the file's
//! entity ids and carries them onto the faces, edges and vertices of the imported bodies;
//! another application uses its own. [`Pmi::map`] goes from one to the other.
//!
//! - [`datum`]: [`Datum`], and the [`Compartment`]s of a datum system;
//! - [`datum_modifier`]: the [`DatumModifier`]s of a datum reference;
//! - [`tolerance`]: [`Tolerance`] and its [`ToleranceKind`];
//! - [`zone`]: its [`Zone`], how that is projected and the planes it lies by;
//! - [`modifier`]: its [`ToleranceModifier`]s;
//! - [`per_unit`]: the unit its value holds for;
//! - [`contradiction`]: what a tolerance may not say at once;
//! - [`dimension`]: [`Dimension`], what it [`Measured`] and its [`Limits`];
//! - [`dimension_modifier`]: its [`DimensionModifier`]s and its [`Principle`];
//! - [`format`]: the number [`Format`] of its values and the [`Unit`] they are shown in;
//! - [`target`]: datum [`Target`]s;
//! - [`standard`]: the dimensioning [`Standard`];
//! - [`part`]: [`Pmi`], one part's records together;
//! - [`counts`]: how many records of each kind a part has.
//!
//! Each group of fields has a module of its own; a new group goes in a new one. scx-step
//! re-exports everything, so `scx_step::pmi` paths are unchanged.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

pub mod contradiction;
pub mod counts;
pub mod datum;
pub mod datum_modifier;
pub mod dimension;
pub mod dimension_modifier;
pub mod format;
pub mod modifier;
pub mod part;
pub mod per_unit;
pub mod standard;
pub mod target;
pub mod tolerance;
pub mod zone;

pub use contradiction::Contradiction;
pub use datum::{Compartment, Datum, DatumRef, Material};
pub use datum_modifier::{DatumModifier, DatumValue};
pub use dimension::{
    AngleSide, Bound, Dimension, Formats, Limit, Limits, Location, Measured, Qualifier, Range, Size,
};
pub use dimension_modifier::{DimensionModifier, Principle};
pub use format::{Format, Unit};
pub use modifier::ToleranceModifier;
pub use part::{Pmi, Record};
pub use per_unit::PerUnit;
pub use standard::Standard;
pub use target::{Target, TargetKind, TargetShape};
pub use tolerance::{Tolerance, ToleranceKind};
pub use zone::{AffectedPlane, Projection, Zone};

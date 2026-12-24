// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The semantic PMI of a part as plain data, on scx-num only, so an application can hold, make
//! and compare it without linking scx's STEP or topology crates.
//!
//! Every record is generic over the item it names: `scx-step` reads a file's onto the file's
//! entity ids and carries them onto the faces, edges and vertices of the imported bodies;
//! another application uses its own. [`Pmi::map`] goes from one to the other.
//!
//! - [`datum`]: [`Datum`], and the [`Compartment`]s of a datum system;
//! - [`tolerance`]: [`Tolerance`], its [`ToleranceKind`] and [`Zone`];
//! - [`dimension`]: [`Dimension`], what it [`Measured`] and its [`Limits`];
//! - [`target`]: datum [`Target`]s;
//! - [`general`]: [`General`] tolerances;
//! - [`note`]: text [`Note`]s;
//! - [`standard`]: the dimensioning [`Standard`];
//! - [`symbol`]: surface texture and weld [`Symbol`]s as text;
//! - [`part`]: [`Pmi`], one part's records together;
//! - [`counts`]: how many records of each kind a part has.
//!
//! Each group of fields has a module of its own; a new group goes in a new one. scx-step
//! re-exports everything, so `scx_step::pmi` paths are unchanged.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

pub mod counts;
pub mod datum;
pub mod dimension;
pub mod general;
pub mod note;
pub mod part;
pub mod standard;
pub mod symbol;
pub mod target;
pub mod tolerance;

pub use datum::{Compartment, Datum, DatumRef, Material};
pub use dimension::{Dimension, Limits, Location, Measured, Qualifier, Size};
pub use general::{Allowed, Applies, Cell, General};
pub use note::{Line, Note, NoteOn};
pub use part::{Pmi, Record, Unspecified};
pub use standard::Standard;
pub use symbol::{Symbol, SymbolError};
pub use target::{Target, TargetKind, TargetShape};
pub use tolerance::{Tolerance, ToleranceKind, Zone};

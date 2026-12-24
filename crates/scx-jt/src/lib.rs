// Written for solidcorex. Apache-2.0.
//! solidcorex: files in Siemens' JT data format, version 10, read and written on the standard
//! library alone.
//!
//! The JT Data Format, its data structures and operators and the *JT Data Format Reference*
//! are Copyright 2026 Siemens. This crate uses the list of data structures and operators
//! under the reference's licence terms (its page ii), which ask for this notice. JT is a
//! trademark of Siemens. The crate is written from the reference's description (version 10.6,
//! revision D), not from the program listings in its annexes, and holds none of its text.
//! It interprets a JT file into scx's own types and writes files of JT content alone.
//!
//! - [`File`] opens a file: its header and its contents, every offset and size checked
//!   against the bytes there are.
//! - [`File::segment`] gives one segment's data with its compression removed.
//! - [`Structure::read`] gives the parts and assemblies and where each is placed, with names,
//!   colours, units and properties, and lists every segment that was not read.
//! - [`Exact::read`] gives a part's exact shape as a [`scx_cadir_model::Model`].
//! - [`write::write`] writes parts, assemblies and instances with names, colours, a unit and one
//!   level of detail.
//! - [`Bytes`] reads values in the file's byte order.
//!
//! What the reference leaves open, and what is done about it, is in `docs/research/113-jt.md`.
//!
//! Input is hostile: nothing is allocated from a count read out of the file before the count is
//! checked against the bytes left, and the counts, the depth and the unpacked size are capped by
//! [`Limits`]. A refusal is a [`JtError`], never a panic. Section numbers (§) are the
//! reference's.
//!
//! Modules, bottom to top: `hash`, `guid`, `error`, `limits`, `bytes`, `packed`, `file`, `element`,
//! `kinds`, `unit`, `graph`, `structure`, `out`, `triangles`, `write`,
//! `exact`.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

pub mod bytes;
pub mod element;
pub mod error;
pub mod exact;
pub mod file;
mod graph;
pub mod guid;
pub mod hash;
mod kinds;
pub mod limits;
mod out;
pub mod packed;
pub mod structure;
mod triangles;
pub mod unit;
pub mod write;

pub use bytes::{ByteOrder, Bytes};
pub use error::{Finding, JtError, Limit, MeshFault, Refusal, Unsupported};
pub use exact::Exact;
pub use file::{Entry, File, Segment, SegmentKind, Version};
pub use guid::Guid;
pub use limits::Limits;
pub use structure::{
    Colour, Component, ComponentKind, Occurrence, Property, Shape, Structure, Value,
};
pub use unit::Unit;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod write_tests;

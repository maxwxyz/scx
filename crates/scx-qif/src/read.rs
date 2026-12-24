// Written for solidcorex. Apache-2.0.
//! The readers.
//!
//! A document is hostile input. Its text is taken in with [`scx_xml`]'s limits into a flat list
//! of the elements a reader asks for (`tree`), never more than [`MAX_ELEMENTS`]; what a reader
//! does not ask for is checked for its syntax and passed over. A count the document states is
//! never believed. Nothing recurses.
//!
//! Modules, bottom to top: `error`, `tree`, `units`, `results`; `document`,
//! `geometry`, `requirements`, `model`.

mod document;
mod error;
mod geometry;
mod model;
mod requirements;
mod results;
mod tree;
mod units;

pub use document::{MAX_WORK, Unread};
pub use error::{Malformed, ReadError};
pub use model::{Model, ModelBody, NotRead, model};
pub use results::{
    Measurement, Quantity, Reference, Requirement, ResultSet, Results, Skipped, Status, Unreadable,
    results,
};
pub use tree::{MAX_ELEMENTS, MAX_WORK};

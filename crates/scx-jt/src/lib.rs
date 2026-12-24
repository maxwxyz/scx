// Written for solidcorex. Apache-2.0.
//! solidcorex: files in Siemens' JT data format, version 10, read on the standard library
//! alone.
//!
//! The JT Data Format, its data structures and operators and the *JT Data Format Reference*
//! are Copyright 2026 Siemens. This crate uses the list of data structures and operators
//! under the reference's licence terms (its page ii), which ask for this notice. JT is a
//! trademark of Siemens. The crate is written from the reference's description (version 10.6,
//! revision D), not from the program listings in its annexes, and holds none of its text.
//!
//! - [`coding`]: what a JT file's numbers are packed with: xz, the integer packets, the
//!   quantisers and the check sums. It needs nothing else from the crate.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

pub mod coding;

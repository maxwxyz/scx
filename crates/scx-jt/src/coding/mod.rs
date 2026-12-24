// Written for solidcorex. Apache-2.0.
//! What the numbers in a JT file are packed with (§10): decoders over plain bytes, which need
//! nothing else from this crate.
//!
//! - [`xz`]: whole segments packed with LZMA2 in the xz container (§10.4);
//! - [`packet`]: arrays of integers in one of four codecs, or stored (§10.2.1, §10.2.2);
//! - [`quantise`]: numbers and colours held as whole steps of a range (§10.3.1);
//! - [`normal`]: directions held as a place on a sixth of an eighth of the sphere (§10.3.4);
//! - [`hash`]: the hash a file states for what it holds (§11.7).
//!
//! Input is hostile. Every decoder stops at the caller's cap on what it gives, takes memory
//! only as it fills it, and answers a cut-off or changed input with a [`CodingError`].
//!
//! # What the reference leaves open
//!
//! The reference states some details only in the program listings of its Annex B, which this
//! crate is not written from. Each is decided here, in one place, and is **not confirmed by a
//! file from another program**:
//!
//! - the layout of the bit-length codec's text ([`bitlength`]);
//! - the order the bits of a text are taken in, high bit of each word first ([`bits`]);
//! - the order and sense of the three sign bits of a normal ([`normal`]).

pub mod arithmetic;
pub mod bitlength;
pub mod bits;
pub mod check;
pub mod error;
pub mod hash;
pub mod input;
pub mod lzma;
pub mod normal;
pub mod packet;
pub mod quantise;
pub mod xz;

pub use error::{CodingError, Damage, Unread};
pub use input::Input;

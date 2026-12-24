// Written for solidcorex. Apache-2.0.
//! Deflate data (RFC 1951), raw or in the zlib format (RFC 1950), unpacked and packed, on the
//! standard library alone. For the file formats that pack their parts with it.
//!
//! - [`inflate`] and [`inflate_zlib`] unpack. The input may come from a stranger: the caller
//!   gives the most bytes the output may take, memory grows with what the data really unpacks to,
//!   never with a size it claims, and damaged data is a [`FlateError`], never a panic.
//! - [`deflate`] and [`deflate_zlib`] pack, with the fixed codes and a match search. The same
//!   input gives the same bytes on every platform.
//! - [`adler32`] is zlib's checksum, which [`inflate_zlib`] verifies.
//!
//! Written from the two RFCs; section numbers (§) in the modules are those of RFC 1951 unless
//! RFC 1950 is named. The modules, bottom to top: `error`, `bits`, `tables`, `huffman`,
//! `inflate` and `deflate`, `zlib`.

#![cfg_attr(not(test), deny(clippy::let_underscore_must_use))]

mod bits;
mod deflate;
mod error;
mod huffman;
mod inflate;
mod tables;
mod zlib;

pub use deflate::deflate;
pub use error::{CodeSet, FlateError};
pub use inflate::{Unpacked, inflate};
pub use zlib::{adler32, deflate_zlib, inflate_zlib};

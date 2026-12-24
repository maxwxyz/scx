// Written for solidcorex. Apache-2.0.
//! The zlib format (RFC 1950): Deflate data between a header of two bytes and a checksum.

use crate::deflate::deflate_after;
use crate::error::FlateError;
use crate::inflate::{Unpacked, inflate};

/// The header written: Deflate with a window of 32768 bytes (0x78), made by a fast method, and
/// the check bits that make the two bytes a multiple of 31 (RFC 1950 §2.2).
const HEADER: [u8; 2] = [0x78, 0x5e];

/// Unpacks zlib data (RFC 1950) from the start of `data`, to at most `limit` bytes, and checks
/// its Adler-32.
///
/// The window size the header states is not enforced: a match may reach back the 32768 bytes of
/// Deflate itself.
///
/// # Errors
///
/// Those of [`inflate`], and [`FlateError::ZlibHeader`], [`FlateError::Dictionary`] and
/// [`FlateError::Checksum`].
pub fn inflate_zlib(data: &[u8], limit: usize) -> Result<Unpacked, FlateError> {
    let (&bytes, rest) = data.split_first_chunk().ok_or(FlateError::Truncated)?;
    let [method, flags] = bytes;
    let deflate = method & 15 == 8 && method >> 4 <= 7;
    if !deflate || !u16::from_be_bytes(bytes).is_multiple_of(31) {
        return Err(FlateError::ZlibHeader { bytes });
    }
    if flags & 0x20 != 0 {
        return Err(FlateError::Dictionary);
    }
    let Unpacked { bytes, used } = inflate(rest, limit)?;
    let &stated = rest
        .get(used..)
        .and_then(|after| after.first_chunk())
        .ok_or(FlateError::Truncated)?;
    let stated = u32::from_be_bytes(stated);
    let computed = adler32(&bytes);
    if stated != computed {
        return Err(FlateError::Checksum { stated, computed });
    }
    Ok(Unpacked {
        bytes,
        used: HEADER.len() + used + size_of::<u32>(),
    })
}

/// Packs `data` as zlib data (RFC 1950): [`deflate`](crate::deflate) with a header and a
/// checksum, six bytes more.
#[must_use]
pub fn deflate_zlib(data: &[u8]) -> Vec<u8> {
    let mut out = deflate_after(HEADER.to_vec(), data);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// The Adler-32 checksum of `data` (RFC 1950 §8.2).
#[must_use]
pub fn adler32(data: &[u8]) -> u32 {
    /// The largest prime below 65536.
    const BASE: u32 = 65521;
    /// So many bytes can be added before either sum passes 32 bits: with both at `BASE - 1`
    /// first and every byte 255, the second reaches `255 n (n + 1) / 2 + (n + 1) (BASE - 1)`,
    /// which is 4,294,690,200 for this `n`.
    const RUN: usize = 5552;
    let (mut a, mut b) = (1_u32, 0_u32);
    for run in data.chunks(RUN) {
        for &byte in run {
            a += u32::from(byte);
            b += a;
        }
        a %= BASE;
        b %= BASE;
    }
    b << 16 | a
}

// Written for solidcorex. Apache-2.0.
//! Whole segments packed with LZMA2 in the xz container (§10.4).

use crate::coding::{CodingError, xz};
use crate::error::{JtError, Limit};

/// Unpack an xz stream into at most `cap` bytes.
///
/// # Errors
///
/// [`Limit::Unpacked`] past `cap`; [`Refusal::Coding`](crate::Refusal::Coding) for a stream that is
/// cut off or damaged; [`Unsupported::Packed`](crate::Unsupported::Packed) for one packed by more
/// than LZMA2.
pub fn unpack(packed: &[u8], cap: usize) -> Result<Vec<u8>, JtError> {
    xz::unpack(packed, cap).map_err(|e| match e {
        CodingError::TooLarge => Limit::Unpacked.into(),
        e => e.into(),
    })
}

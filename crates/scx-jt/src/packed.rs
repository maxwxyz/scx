// Written for solidcorex. Apache-2.0.
//! Whole segments packed with LZMA2 in the xz container (§10.4).

use crate::error::{JtError, Unsupported};

/// Unpack an xz stream into at most `cap` bytes.
///
/// # Errors
///
/// [`Unsupported::Packed`]: the decoder is not written yet (issue 432, step 2).
pub fn unpack(packed: &[u8], cap: usize) -> Result<Vec<u8>, JtError> {
    // The stream's length and the cap are what the decoder will need.
    let _ = (packed, cap);
    Err(Unsupported::Packed.into())
}

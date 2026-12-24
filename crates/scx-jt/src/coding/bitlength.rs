// Written for solidcorex. Apache-2.0.
//! The bit-length codec (§10.3.2): each value in as many bits as it needs.
//!
//! The reference describes two forms, fields of one width and fields whose width changes by
//! two bits with a prefix before each value, and the prefix bit by bit. **It does not say** how
//! a text states which form it has, where the width starts, or how a sign is held. Here, and
//! confirmed by no other program's file:
//!
//! - the first bit is 0 for one width and 1 for a changing one, in the order the reference
//!   names them;
//! - the one width follows in 6 bits (7 for 64-bit values), the size the reference gives its
//!   other counts of bits;
//! - the changing width starts at 0;
//! - a value is a two's complement number of its field's width.
//!
//! A text must be used up to its last bit, so one laid out otherwise is refused, not misread,
//! in all but chance cases.

use super::bits::Bits;
use super::error::{CodingError, Damage};

/// How far one step changes the width.
const STEP: u32 = 2;

/// The `n` values of a text of values of `width` bits (32 or 64), each given to `push`.
pub(crate) fn decode(
    text: &mut Bits<'_>,
    n: usize,
    width: u32,
    mut push: impl FnMut(i64) -> Result<(), CodingError>,
) -> Result<(), CodingError> {
    let fault = || CodingError::from(Damage::BitLength);
    if text.bit()? {
        let mut field = 0_u32;
        for _ in 0..n {
            if text.bit()? {
                let up = text.bit()?;
                loop {
                    field = if up {
                        field.checked_add(STEP).filter(|&f| f <= width)
                    } else {
                        field.checked_sub(STEP)
                    }
                    .ok_or_else(fault)?;
                    if text.bit()? != up {
                        break;
                    }
                }
            }
            push(text.signed(field)?)?;
        }
    } else {
        let field = text.take(if width > 32 { 7 } else { 6 })? as u32;
        if field > width {
            return Err(fault());
        }
        for _ in 0..n {
            push(text.signed(field)?)?;
        }
    }
    if text.left() > 0 {
        return Err(fault());
    }
    Ok(())
}

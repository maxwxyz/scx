// Written for solidcorex. Apache-2.0.
//! Compressed data packets (§10.2.1, §10.2.2): an array of 32-bit or 64-bit integers in one of
//! four codecs, or stored. Three of the codecs hold packets of their own.
//!
//! What the reference states in words or figures and what is read into it:
//!
//! - a stored packet's text is its values, a 64-bit one with its low half first, as the
//!   reference has it for every number longer than 32 bits;
//! - the mark of the move-to-front codec that a value is new has no stated number: any offset
//!   outside the window of 16 is taken as it, and the new values must come out even;
//! - `Lag1` predicts the first value as 0.

use super::arithmetic::{self, Table};
use super::bits::{Bits, text};
use super::bitlength;
use super::error::{CodingError, Damage, reserve};
use super::input::Input;

/// The most packets that may lie inside one another, the outer one counted. The format allows
/// a depth of eight.
pub const MAX_DEPTH: usize = 8;

/// The values the move-to-front codec remembers.
const WINDOW: usize = 16;

/// The numbers of the codecs (Table 65).
mod codec {
    pub(super) const STORED: u8 = 0;
    pub(super) const BIT_LENGTH: u8 = 1;
    pub(super) const ARITHMETIC: u8 = 3;
    pub(super) const CHOPPER: u8 = 4;
    pub(super) const MOVE_TO_FRONT: u8 = 5;
}

/// How packets are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packets {
    /// Whether the segment the packets are in is packed as a whole. The values the arithmetic
    /// codec sets aside are then stored plain, and otherwise in a packet of their own.
    pub in_packed_segment: bool,
    /// The most values yet to give, those of packets inside packets counted. A few bytes can
    /// state any number of equal values, so the bytes left bound nothing.
    pub values: usize,
}

/// How each value was predicted before it was packed (Table 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Predictor {
    /// Not at all.
    Null,
    /// As the last one; the difference is held.
    Lag1,
    /// As the last one; the bits that differ are held.
    Xor1,
}

/// `value` cut to `width` bits (32 or 64) and its sign spread.
pub(crate) fn wrap(value: i64, width: u32) -> i64 {
    if width > 32 {
        value
    } else {
        i64::from(value as i32)
    }
}

impl Packets {
    /// Read the next packet of 32-bit integers.
    ///
    /// # Errors
    ///
    /// [`CodingError::TooLarge`] past [`Packets::values`], [`CodingError::TooDeep`] past
    /// [`MAX_DEPTH`], and what a cut-off or damaged packet gives.
    pub fn i32s(
        &mut self,
        input: &mut Input<'_>,
        predictor: Predictor,
    ) -> Result<Vec<i32>, CodingError> {
        let raw = self.packet(input, 32, 1)?;
        let mut out = Vec::new();
        reserve(&mut out, raw.len())?;
        let mut last = 0_i32;
        out.extend(raw.into_iter().map(|r| {
            let r = r as i32;
            last = match predictor {
                Predictor::Null => r,
                Predictor::Lag1 => last.wrapping_add(r),
                Predictor::Xor1 => last ^ r,
            };
            last
        }));
        Ok(out)
    }

    /// Read the next packet of 32-bit integers as numbers without sign.
    ///
    /// # Errors
    ///
    /// As [`Packets::i32s`].
    pub fn u32s(
        &mut self,
        input: &mut Input<'_>,
        predictor: Predictor,
    ) -> Result<Vec<u32>, CodingError> {
        let raw = self.i32s(input, predictor)?;
        Ok(raw.into_iter().map(i32::cast_unsigned).collect())
    }

    /// Read the next packet of 64-bit integers.
    ///
    /// # Errors
    ///
    /// As [`Packets::i32s`].
    pub fn i64s(
        &mut self,
        input: &mut Input<'_>,
        predictor: Predictor,
    ) -> Result<Vec<i64>, CodingError> {
        let mut out = self.packet(input, 64, 1)?;
        let mut last = 0_i64;
        for r in &mut out {
            last = match predictor {
                Predictor::Null => *r,
                Predictor::Lag1 => last.wrapping_add(*r),
                Predictor::Xor1 => last ^ *r,
            };
            *r = last;
        }
        Ok(out)
    }

    /// The packet at `depth`, 1 for the outer one.
    fn packet(
        &mut self,
        input: &mut Input<'_>,
        width: u32,
        depth: usize,
    ) -> Result<Vec<i64>, CodingError> {
        if depth > MAX_DEPTH {
            return Err(CodingError::TooDeep);
        }
        let n = input.count()?;
        if n == 0 {
            return Ok(Vec::new());
        }
        self.values = self.values.checked_sub(n).ok_or(CodingError::TooLarge)?;
        match input.u8()? {
            codec::CHOPPER => self.chopper(input, width, depth, n),
            codec::MOVE_TO_FRONT => self.move_to_front(input, width, depth, n),
            codec @ (codec::STORED | codec::BIT_LENGTH | codec::ARITHMETIC) => {
                let bits = input.count()?;
                let words = input.vec_u32()?;
                if codec == codec::STORED {
                    return stored(&words, width, n);
                }
                if bits > words.len().saturating_mul(32) {
                    return Err(CodingError::CutOff);
                }
                let text = text(&words)?;
                let mut text = Bits::new(&text, bits);
                if codec == codec::ARITHMETIC {
                    return self.arithmetic(input, width, depth, n, &mut text);
                }
                let mut out = Filling::default();
                bitlength::decode(&mut text, n, width, |v| out.push(v))?;
                Ok(out.0)
            }
            other => Err(Damage::Codec(other).into()),
        }
    }

    fn arithmetic(
        &mut self,
        input: &mut Input<'_>,
        width: u32,
        depth: usize,
        n: usize,
        text: &mut Bits<'_>,
    ) -> Result<Vec<i64>, CodingError> {
        let table = Table::read(input, width)?;
        let aside = if self.in_packed_segment {
            self.plain(input, width)?
        } else {
            self.packet(input, width, depth + 1)?
        };
        if text.left() == 0 && aside.len() == n {
            // Nothing could be saved, and every value was set aside.
            return Ok(aside);
        }
        let mut aside = aside.into_iter();
        let mut out = Filling::default();
        arithmetic::decode(text, &table, n, |v| {
            let v = v.or_else(|| aside.next()).ok_or(Damage::OutOfBand)?;
            out.push(v)
        })?;
        if aside.next().is_some() {
            return Err(Damage::OutOfBand.into());
        }
        Ok(out.0)
    }

    /// A count, and a vector (which states its count again) of plain values.
    fn plain(&mut self, input: &mut Input<'_>, width: u32) -> Result<Vec<i64>, CodingError> {
        let n = input.count()?;
        if input.count()? != n {
            return Err(Damage::Count.into());
        }
        if n > input.left() / (width as usize / 8) {
            return Err(CodingError::CutOff);
        }
        self.values = self.values.checked_sub(n).ok_or(CodingError::TooLarge)?;
        let mut out = Vec::new();
        reserve(&mut out, n)?;
        for _ in 0..n {
            out.push(if width > 32 {
                input.u64()?.cast_signed()
            } else {
                i64::from(input.i32()?)
            });
        }
        Ok(out)
    }

    fn chopper(
        &mut self,
        input: &mut Input<'_>,
        width: u32,
        depth: usize,
        n: usize,
    ) -> Result<Vec<i64>, CodingError> {
        let fault = || CodingError::from(Damage::Chopper);
        let chop = u32::from(input.u8()?);
        let bias = if width > 32 {
            input.u64()?.cast_signed()
        } else {
            i64::from(input.i32()?)
        };
        let span = u32::from(input.u8()?);
        if chop == 0 || chop >= width || span > width {
            return Err(fault());
        }
        let low_bits = span.checked_sub(chop).ok_or_else(fault)?;
        let high = self.packet(input, width, depth + 1)?;
        let mut out = self.packet(input, width, depth + 1)?;
        if high.len() != n || out.len() != n {
            return Err(Damage::Count.into());
        }
        for (v, h) in out.iter_mut().zip(high) {
            if *v < 0 || *v >> low_bits != 0 {
                return Err(fault());
            }
            *v = wrap((*v | (h << low_bits)).wrapping_add(bias), width);
        }
        Ok(out)
    }

    fn move_to_front(
        &mut self,
        input: &mut Input<'_>,
        width: u32,
        depth: usize,
        n: usize,
    ) -> Result<Vec<i64>, CodingError> {
        let fault = || CodingError::from(Damage::Window);
        let mut values = self.packet(input, width, depth + 1)?.into_iter();
        let mut out = self.packet(input, width, depth + 1)?;
        if out.len() != n {
            return Err(Damage::Count.into());
        }
        // The newest value first.
        let mut window: Vec<i64> = Vec::with_capacity(WINDOW + 1);
        for v in &mut out {
            let value = match usize::try_from(*v) {
                Ok(i) if i < WINDOW => {
                    if i >= window.len() {
                        return Err(fault());
                    }
                    window.remove(i)
                }
                _ => values.next().ok_or_else(fault)?,
            };
            window.insert(0, value);
            window.truncate(WINDOW);
            *v = value;
        }
        if values.next().is_some() {
            return Err(fault());
        }
        Ok(out)
    }
}

/// The values of a stored packet.
fn stored(words: &[u32], width: u32, n: usize) -> Result<Vec<i64>, CodingError> {
    let each = width as usize / 32;
    if Some(words.len()) != n.checked_mul(each) {
        return Err(Damage::Count.into());
    }
    let mut out = Vec::new();
    reserve(&mut out, n)?;
    out.extend(words.chunks_exact(each).map(|w| match *w {
        [low, high] => (u64::from(low) | (u64::from(high) << 32)).cast_signed(),
        [one, ..] => i64::from(one.cast_signed()),
        [] => 0,
    }));
    Ok(out)
}

/// Values as they come: memory is taken for those there are, not for those stated.
#[derive(Default)]
struct Filling(Vec<i64>);

impl Filling {
    fn push(&mut self, v: i64) -> Result<(), CodingError> {
        if self.0.len() == self.0.capacity() {
            reserve(&mut self.0, 1)?;
        }
        self.0.push(v);
        Ok(())
    }
}

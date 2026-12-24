// Written for solidcorex. Apache-2.0.
//! [`Bits`]: a text of bits, the high bit of each byte first.
//!
//! The words of a codec's text are taken high bit first too, so [`text`] lays them out as
//! bytes, most significant first, whatever the file's byte order. The reference says this of
//! the arithmetic codec alone (§10.3.3); it is taken for every text.

use super::error::{CodingError, reserve};

/// The bytes of a text's words.
pub(crate) fn text(words: &[u32]) -> Result<Vec<u8>, CodingError> {
    let mut out = Vec::new();
    reserve(&mut out, words.len().saturating_mul(4))?;
    for w in words {
        out.extend_from_slice(&w.to_be_bytes());
    }
    Ok(out)
}

/// A place in a text of bits.
#[derive(Clone, Copy, Debug)]
pub struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    end: usize,
}

impl<'a> Bits<'a> {
    /// The first `bits` bits of `data`, or as many as there are.
    #[must_use]
    pub fn new(data: &'a [u8], bits: usize) -> Self {
        Self {
            data,
            at: 0,
            end: bits.min(data.len().saturating_mul(8)),
        }
    }

    /// The bits read so far.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The bits not yet read.
    #[must_use]
    pub const fn left(&self) -> usize {
        self.end - self.at
    }

    /// The next bit.
    pub fn bit(&mut self) -> Result<bool, CodingError> {
        self.take(1).map(|b| b == 1)
    }

    /// The next `n` bits, 64 at the most, as a number without sign.
    pub fn take(&mut self, n: u32) -> Result<u64, CodingError> {
        let n = n.min(64);
        if n as usize > self.left() {
            return Err(CodingError::CutOff);
        }
        let mut out = 0_u64;
        let mut need = n;
        while need > 0 {
            let byte = self
                .data
                .get(self.at / 8)
                .copied()
                .ok_or(CodingError::CutOff)?;
            let have = 8 - (self.at % 8) as u32;
            let now = have.min(need);
            let piece = (u32::from(byte) >> (have - now)) & ((1 << now) - 1);
            out = (out << now) | u64::from(piece);
            self.at += now as usize;
            need -= now;
        }
        Ok(out)
    }

    /// The next `n` bits, 64 at the most, as a two's complement number.
    pub fn signed(&mut self, n: u32) -> Result<i64, CodingError> {
        let raw = self.take(n)?;
        Ok(match n {
            0 => 0,
            n => {
                let up = 64 - n.min(64);
                (raw << up).cast_signed() >> up
            }
        })
    }
}

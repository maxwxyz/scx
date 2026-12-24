// Written for solidcorex. Apache-2.0.
//! [`Input`]: a place in some bytes, for the decoders.

use super::error::{CodingError, Damage};

/// A place in some bytes, whose numbers are in one byte order.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    data: &'a [u8],
    at: usize,
    big: bool,
}

impl<'a> Input<'a> {
    /// The start of `data`; `big` for the most significant byte first.
    #[must_use]
    pub const fn new(data: &'a [u8], big: bool) -> Self {
        Self { data, at: 0, big }
    }

    /// The bytes read so far.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The bytes not yet read.
    #[must_use]
    pub const fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], CodingError> {
        let end = self.at.checked_add(n).ok_or(CodingError::CutOff)?;
        let taken = self.data.get(self.at..end).ok_or(CodingError::CutOff)?;
        self.at = end;
        Ok(taken)
    }

    /// The next `N` bytes.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], CodingError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    /// The next byte.
    pub fn u8(&mut self) -> Result<u8, CodingError> {
        self.array().map(|[b]| b)
    }

    /// The next `u32`.
    pub fn u32(&mut self) -> Result<u32, CodingError> {
        let raw = self.array()?;
        Ok(if self.big {
            u32::from_be_bytes(raw)
        } else {
            u32::from_le_bytes(raw)
        })
    }

    /// The next `i32`.
    pub fn i32(&mut self) -> Result<i32, CodingError> {
        self.u32().map(u32::cast_signed)
    }

    /// The next `u64`.
    pub fn u64(&mut self) -> Result<u64, CodingError> {
        let raw = self.array()?;
        Ok(if self.big {
            u64::from_be_bytes(raw)
        } else {
            u64::from_le_bytes(raw)
        })
    }

    /// The next `f32`.
    pub fn f32(&mut self) -> Result<f32, CodingError> {
        self.u32().map(f32::from_bits)
    }

    /// The next `i32` as a count, which is not negative.
    pub fn count(&mut self) -> Result<usize, CodingError> {
        usize::try_from(self.i32()?).map_err(|_| Damage::Count.into())
    }

    /// The next vector of `u32`: a count and as many values, checked against the bytes left
    /// before memory is taken.
    pub fn vec_u32(&mut self) -> Result<Vec<u32>, CodingError> {
        let n = self.count()?;
        if n > self.left() / 4 {
            return Err(CodingError::CutOff);
        }
        let mut out = Vec::new();
        super::error::reserve(&mut out, n)?;
        for _ in 0..n {
            out.push(self.u32()?);
        }
        Ok(out)
    }
}

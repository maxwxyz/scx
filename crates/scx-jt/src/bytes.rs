// Written for solidcorex. Apache-2.0.
//! [`Bytes`]: values read from a file in its byte order, each checked against the bytes left
//! (§3.2).

use crate::error::{JtError, Limit, Refusal};
use crate::guid::Guid;

/// A file's byte order (§4.1.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ByteOrder {
    /// Least significant byte first.
    #[default]
    Little,
    /// Most significant byte first.
    Big,
}

/// A place in some bytes, and the order their values are in.
#[derive(Clone, Copy, Debug)]
pub struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
    order: ByteOrder,
}

macro_rules! numbers {
    ($($name:ident $ty:ty, $size:literal;)*) => {$(
        #[doc = concat!("The next `", stringify!($ty), "`.")]
        pub fn $name(&mut self) -> Result<$ty, JtError> {
            let raw = self.array::<$size>()?;
            Ok(match self.order {
                ByteOrder::Little => <$ty>::from_le_bytes(raw),
                ByteOrder::Big => <$ty>::from_be_bytes(raw),
            })
        }
    )*};
}

impl<'a> Bytes<'a> {
    /// The start of `data`.
    #[must_use]
    pub const fn new(data: &'a [u8], order: ByteOrder) -> Self {
        Self { data, at: 0, order }
    }

    /// Where the next value starts.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The byte order.
    #[must_use]
    pub const fn order(&self) -> ByteOrder {
        self.order
    }

    /// The bytes not yet read.
    #[must_use]
    pub const fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], JtError> {
        let taken = self
            .at
            .checked_add(n)
            .and_then(|end| self.data.get(self.at..end));
        let Some(taken) = taken else {
            return Err(Refusal::CutOff {
                at: self.at,
                need: n,
                left: self.left(),
            }
            .into());
        };
        self.at += n;
        Ok(taken)
    }

    /// The next `N` bytes, in file order.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], JtError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    numbers! {
        u8 u8, 1;
        i8 i8, 1;
        u16 u16, 2;
        i16 i16, 2;
        u32 u32, 4;
        i32 i32, 4;
        u64 u64, 8;
        i64 i64, 8;
        f32 f32, 4;
        f64 f64, 8;
    }

    /// The next identifier.
    pub fn guid(&mut self) -> Result<Guid, JtError> {
        Ok(Guid(self.u32()?, self.u16()?, self.u16()?, self.array()?))
    }

    /// The next `i32` as the count of things that take at least `each` bytes: refused when
    /// negative, or when the bytes left cannot hold as many. `each` of 0 counts as 1.
    pub fn count(&mut self, each: usize) -> Result<usize, JtError> {
        let at = self.at;
        let count = self.i32()?;
        usize::try_from(count)
            .ok()
            .filter(|&n| n <= self.left() / each.max(1))
            .ok_or_else(|| {
                Refusal::Count {
                    at,
                    count: count.into(),
                }
                .into()
            })
    }

    /// The next `n` values, `each` bytes apiece at least, read by `read`. The bytes are checked
    /// before memory is taken.
    pub fn many<T>(
        &mut self,
        n: usize,
        each: usize,
        mut read: impl FnMut(&mut Self) -> Result<T, JtError>,
    ) -> Result<Vec<T>, JtError> {
        let need = n.saturating_mul(each.max(1));
        if need > self.left() {
            return Err(Refusal::CutOff {
                at: self.at,
                need,
                left: self.left(),
            }
            .into());
        }
        let mut out = Vec::new();
        out.try_reserve_exact(n).map_err(|_| Limit::Memory)?;
        for _ in 0..n {
            out.push(read(self)?);
        }
        Ok(out)
    }

    /// The next vector of `i32`: a count and as many values.
    pub fn vec_i32(&mut self) -> Result<Vec<i32>, JtError> {
        let n = self.count(4)?;
        self.many(n, 4, Self::i32)
    }

    /// The next vector of `u32`: a count and as many values.
    pub fn vec_u32(&mut self) -> Result<Vec<u32>, JtError> {
        let n = self.count(4)?;
        self.many(n, 4, Self::u32)
    }

    /// The next vector of `f32`: a count and as many values.
    pub fn vec_f32(&mut self) -> Result<Vec<f32>, JtError> {
        let n = self.count(4)?;
        self.many(n, 4, Self::f32)
    }

    /// The next vector of `f64`: a count and as many values.
    pub fn vec_f64(&mut self) -> Result<Vec<f64>, JtError> {
        let n = self.count(8)?;
        self.many(n, 8, Self::f64)
    }

    /// The next `N` values of `f32`.
    pub fn f32s<const N: usize>(&mut self) -> Result<[f32; N], JtError> {
        let mut out = [0.0; N];
        for x in &mut out {
            *x = self.f32()?;
        }
        Ok(out)
    }

    /// The next UTF-16 text: a count of 16-bit units and the units. A lone surrogate reads as
    /// U+FFFD.
    pub fn text(&mut self) -> Result<String, JtError> {
        let n = self.count(2)?;
        let units = self.many(n, 2, Self::u16)?;
        Ok(String::from_utf16_lossy(&units))
    }
}

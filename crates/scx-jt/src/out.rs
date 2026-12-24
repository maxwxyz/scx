// Written for solidcorex. Apache-2.0.
//! [`Out`]: values written in a file's byte order.

use crate::bytes::ByteOrder;
use crate::error::{JtError, Limit};
use crate::guid::Guid;

/// Bytes being written, and the order their values are in.
#[derive(Clone, Debug)]
pub(crate) struct Out {
    pub(crate) order: ByteOrder,
    pub(crate) bytes: Vec<u8>,
}

macro_rules! numbers {
    ($($name:ident $ty:ty;)*) => {$(
        pub(crate) fn $name(&mut self, x: $ty) {
            match self.order {
                ByteOrder::Little => self.bytes.extend_from_slice(&x.to_le_bytes()),
                ByteOrder::Big => self.bytes.extend_from_slice(&x.to_be_bytes()),
            }
        }
    )*};
}

impl Out {
    pub(crate) const fn new(order: ByteOrder) -> Self {
        Self {
            order,
            bytes: Vec::new(),
        }
    }

    numbers! {
        u8 u8;
        i16 i16;
        u16 u16;
        i32 i32;
        u32 u32;
        u64 u64;
        f32 f32;
        f64 f64;
    }

    pub(crate) fn f32s(&mut self, xs: &[f32]) {
        for &x in xs {
            self.f32(x);
        }
    }

    pub(crate) fn guid(&mut self, g: Guid) {
        self.u32(g.0);
        self.u16(g.1);
        self.u16(g.2);
        self.bytes.extend_from_slice(&g.3);
    }

    /// A length or a count.
    pub(crate) fn count(&mut self, n: usize) -> Result<(), JtError> {
        self.i32(i32::try_from(n).map_err(|_| Limit::Written)?);
        Ok(())
    }

    /// A count and as many `i32`.
    pub(crate) fn list(&mut self, xs: &[i32]) -> Result<(), JtError> {
        self.count(xs.len())?;
        for &x in xs {
            self.i32(x);
        }
        Ok(())
    }

    /// A text in UTF-16.
    pub(crate) fn text(&mut self, text: &str) -> Result<(), JtError> {
        self.count(text.encode_utf16().count())?;
        for unit in text.encode_utf16() {
            self.u16(unit);
        }
        Ok(())
    }

    /// Integers as a packet of codec 0, which stores them as they are (§10.2.1).
    pub(crate) fn packet(&mut self, xs: impl ExactSizeIterator<Item = u32>) -> Result<(), JtError> {
        let n = xs.len();
        self.count(n)?;
        if n > 0 {
            self.u8(0);
            // The code text's length in bits, then the code text: a count and as many words.
            self.count(n.checked_mul(32).ok_or(Limit::Written)?)?;
            self.count(n)?;
            for x in xs {
                self.u32(x);
            }
        }
        Ok(())
    }

    /// Integers as the packet of each one's difference from the one before, the first's from 0.
    pub(crate) fn packet_of_steps(
        &mut self,
        xs: impl ExactSizeIterator<Item = u32>,
    ) -> Result<(), JtError> {
        let mut last = 0_u32;
        self.packet(xs.map(|x| {
            let step = x.wrapping_sub(last);
            last = x;
            step
        }))
    }
}

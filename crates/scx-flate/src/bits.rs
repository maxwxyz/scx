// Written for solidcorex. Apache-2.0.
//! Bits read from and written to bytes, the first bit in each byte's lowest place (§3.1.1).

use crate::error::FlateError;

/// Reads bits from a byte slice.
pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    /// The first byte not yet taken into `held`.
    next: usize,
    /// Bits taken from `data` and not yet used, the next one lowest; zero above `count`.
    held: u64,
    count: u32,
}

impl<'a> BitReader<'a> {
    pub(crate) const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            next: 0,
            held: 0,
            count: 0,
        }
    }

    /// Takes whole bytes while they fit: afterwards at least 57 bits are held, or all there are.
    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.data.get(self.next) else {
                return;
            };
            self.held |= u64::from(byte) << self.count;
            self.count += 8;
            self.next += 1;
        }
    }

    /// The next bits, lowest first, and how many of them (at most 64) are data: zeros follow.
    /// At least 32 are, unless the data ends sooner.
    pub(crate) fn peek(&mut self) -> (u64, u32) {
        if self.count < 32 {
            self.fill();
        }
        (self.held, self.count)
    }

    /// Passes over `n` bits, at most 32.
    pub(crate) fn skip(&mut self, n: u32) -> Result<(), FlateError> {
        if self.count < n {
            self.fill();
        }
        self.count = self.count.checked_sub(n).ok_or(FlateError::Truncated)?;
        self.held >>= n;
        Ok(())
    }

    /// The next `n` bits as a number, at most 16, its lowest bit first.
    pub(crate) fn take(&mut self, n: u32) -> Result<u16, FlateError> {
        let (held, _) = self.peek();
        self.skip(n)?;
        Ok((held & ((1 << n) - 1)) as u16)
    }

    /// Passes over what is left of a byte begun.
    pub(crate) fn align(&mut self) {
        let part = self.count % 8;
        self.held >>= part;
        self.count -= part;
    }

    /// How many bytes have been used, one begun counted whole.
    pub(crate) const fn used(&self) -> usize {
        self.next - (self.count / 8) as usize
    }

    /// The next `n` whole bytes, after [`BitReader::align`].
    pub(crate) fn bytes(&mut self, n: usize) -> Result<&'a [u8], FlateError> {
        let start = self.used();
        let bytes = start
            .checked_add(n)
            .and_then(|end| self.data.get(start..end))
            .ok_or(FlateError::Truncated)?;
        self.next = start + n;
        self.held = 0;
        self.count = 0;
        Ok(bytes)
    }
}

/// Writes bits to bytes.
pub(crate) struct BitWriter {
    out: Vec<u8>,
    /// Bits not yet written, the first one lowest; fewer than 8 between calls.
    held: u64,
    count: u32,
}

impl BitWriter {
    /// Writes after the bytes of `out`.
    pub(crate) const fn after(out: Vec<u8>) -> Self {
        Self {
            out,
            held: 0,
            count: 0,
        }
    }

    /// Writes the lowest `n` bits of `value`, at most 16, lowest first; it has no others.
    pub(crate) fn put(&mut self, value: u16, n: u32) {
        self.held |= u64::from(value) << self.count;
        self.count += n;
        while self.count >= 8 {
            self.out.push((self.held & 0xff) as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    /// Writes a prefix code of `n` bits, at most 16, its highest bit first (§3.1.1).
    pub(crate) fn put_code(&mut self, code: u16, n: u32) {
        self.put(reversed(code, n), n);
    }

    /// The bytes, the last one filled up with zeros.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.out.push((self.held & 0xff) as u8);
        }
        self.out
    }
}

/// The lowest `n` bits of `code` (1 to 16) in the opposite order.
pub(crate) const fn reversed(code: u16, n: u32) -> u16 {
    code.reverse_bits() >> (16 - n)
}

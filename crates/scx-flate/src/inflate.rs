// Written for solidcorex. Apache-2.0.
//! Unpacking Deflate data (§3.2.3).

use crate::bits::BitReader;
use crate::error::{CodeSet, FlateError};
use crate::huffman::Decoder;
use crate::tables::{
    CODE_LENGTH_ORDER, DISTANCES, END_OF_BLOCK, FIXED_DISTANCE_LENGTHS, LENGTHS, Range,
    fixed_literal_lengths,
};

/// What packed data unpacks to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unpacked {
    /// The unpacked bytes.
    pub bytes: Vec<u8>,
    /// How many bytes of the input the stream took. More may follow it, which is the caller's to
    /// judge: a file format often puts something there.
    pub used: usize,
}

/// Unpacks raw Deflate data (RFC 1951) from the start of `data`, to at most `limit` bytes.
///
/// Raw data carries no checksum, so damage that still reads as Deflate gives wrong bytes and no
/// error; [`inflate_zlib`](crate::inflate_zlib) can tell.
///
/// # Errors
///
/// [`FlateError::OutputLimit`] as soon as the output would pass `limit`, before any memory is
/// taken for what is past it; [`FlateError::Truncated`] when `data` ends before the stream; any
/// other for data that is not Deflate.
pub fn inflate(data: &[u8], limit: usize) -> Result<Unpacked, FlateError> {
    let mut bits = BitReader::new(data);
    let mut out = Output::new(limit);
    blocks(&mut bits, &mut out)?;
    Ok(Unpacked {
        bytes: out.bytes,
        used: bits.used(),
    })
}

/// The unpacked bytes so far, never more than the limit.
struct Output {
    bytes: Vec<u8>,
    limit: usize,
}

impl Output {
    const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }

    /// Makes room for `n` more bytes, which the data has already given.
    fn grow(&mut self, n: usize) -> Result<(), FlateError> {
        if n > self.limit - self.bytes.len() {
            return Err(FlateError::OutputLimit { limit: self.limit });
        }
        self.bytes
            .try_reserve(n)
            .map_err(|_| FlateError::OutOfMemory)
    }

    fn literal(&mut self, byte: u8) -> Result<(), FlateError> {
        self.grow(1)?;
        self.bytes.push(byte);
        Ok(())
    }

    fn stored(&mut self, bytes: &[u8]) -> Result<(), FlateError> {
        self.grow(bytes.len())?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    /// Repeats `length` bytes from `distance` (at least 1) back. They may run into the bytes
    /// being written (§3.2.3), which then repeat with that period.
    fn repeat(&mut self, length: usize, distance: usize) -> Result<(), FlateError> {
        let written = self.bytes.len();
        let start = written
            .checked_sub(distance)
            .ok_or(FlateError::DistanceTooFar { distance, written })?;
        self.grow(length)?;
        let mut left = length;
        while left > 0 {
            // All from `start` on has the period, so each round can copy twice the last one's.
            let n = left.min(self.bytes.len() - start);
            self.bytes.extend_from_within(start..start + n);
            left -= n;
        }
        Ok(())
    }
}

/// Unpacks blocks up to and with the one marked as the last.
fn blocks(bits: &mut BitReader<'_>, out: &mut Output) -> Result<(), FlateError> {
    // Made once: a file can hold a fixed block every ten bits.
    let mut fixed: Option<(Decoder, Decoder)> = None;
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored(bits, out)?,
            1 => {
                let (literals, distances) = match &mut fixed {
                    Some(codes) => codes,
                    none => none.insert((
                        Decoder::new(&fixed_literal_lengths(), CodeSet::Literals)?,
                        Decoder::new(&FIXED_DISTANCE_LENGTHS, CodeSet::Distances)?,
                    )),
                };
                packed(bits, out, literals, distances)?;
            }
            2 => {
                let (literals, distances) = codes(bits)?;
                packed(bits, out, &literals, &distances)?;
            }
            _ => return Err(FlateError::BlockType),
        }
        if last {
            return Ok(());
        }
    }
}

/// A block of bytes as they are (§3.2.4).
fn stored(bits: &mut BitReader<'_>, out: &mut Output) -> Result<(), FlateError> {
    bits.align();
    let length = bits.take(16)?;
    let complement = bits.take(16)?;
    if length != !complement {
        return Err(FlateError::StoredLength { length, complement });
    }
    out.stored(bits.bytes(usize::from(length))?)
}

/// The codes a block brings along (§3.2.7): of literals and lengths, and of distances.
fn codes(bits: &mut BitReader<'_>) -> Result<(Decoder, Decoder), FlateError> {
    let literals = usize::from(bits.take(5)?) + 257;
    let distances = usize::from(bits.take(5)?) + 1;
    let given = usize::from(bits.take(4)?) + 4;
    if literals > 286 {
        return Err(FlateError::TooManyCodes { stated: literals });
    }

    let mut lengths = [0_u8; CODE_LENGTH_ORDER.len()];
    for &symbol in CODE_LENGTH_ORDER.iter().take(given) {
        let length = bits.take(3)? as u8;
        if let Some(slot) = lengths.get_mut(usize::from(symbol)) {
            *slot = length;
        }
    }
    let code = Decoder::new(&lengths, CodeSet::CodeLengths)?;

    // One run of lengths for both codes: a repeat may go from the first into the second.
    let total = literals + distances;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let (length, times) = match code.read(bits)? {
            16 => {
                let &before = lengths.last().ok_or(FlateError::CodeLengthRepeat)?;
                (before, 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        let times = usize::from(times);
        if times > total - lengths.len() {
            return Err(FlateError::CodeLengthRepeat);
        }
        lengths.resize(lengths.len() + times, length);
    }
    if lengths.get(usize::from(END_OF_BLOCK)) == Some(&0) {
        return Err(FlateError::NoEndOfBlock);
    }
    let (literals, distances) = lengths
        .split_at_checked(literals)
        .ok_or(FlateError::CodeLengthRepeat)?;
    Ok((
        Decoder::new(literals, CodeSet::Literals)?,
        Decoder::new(distances, CodeSet::Distances)?,
    ))
}

/// The literals and matches of a block, up to its end (§3.2.5).
fn packed(
    bits: &mut BitReader<'_>,
    out: &mut Output,
    literals: &Decoder,
    distances: &Decoder,
) -> Result<(), FlateError> {
    loop {
        let symbol = literals.read(bits)?;
        if let Ok(byte) = u8::try_from(symbol) {
            out.literal(byte)?;
            continue;
        }
        if symbol == END_OF_BLOCK {
            return Ok(());
        }
        let length = value(
            bits,
            LENGTHS.get(usize::from(symbol - END_OF_BLOCK - 1)),
            CodeSet::Literals,
        )?;
        let symbol = distances.read(bits)?;
        let distance = value(
            bits,
            DISTANCES.get(usize::from(symbol)),
            CodeSet::Distances,
        )?;
        out.repeat(length, distance)?;
    }
}

/// The value of a symbol with the range `range`, by its extra bits.
fn value(
    bits: &mut BitReader<'_>,
    range: Option<&Range>,
    set: CodeSet,
) -> Result<usize, FlateError> {
    let range = range.ok_or(FlateError::BadSymbol(set))?;
    Ok(usize::from(range.first) + usize::from(bits.take(range.extra)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The memory taken is what the test is about, so it looks at the output an error leaves
    /// behind, which [`inflate`] drops.
    #[test]
    fn a_million_zeros_stop_at_the_limit_without_the_memory_for_them() {
        let packed = crate::deflate(&vec![0; 1_000_000]);
        let mut out = Output::new(1000);
        let result = blocks(&mut BitReader::new(&packed), &mut out);
        assert_eq!(result, Err(FlateError::OutputLimit { limit: 1000 }));
        assert!(out.bytes.len() <= 1000);
        assert!(out.bytes.capacity() <= 2000, "{}", out.bytes.capacity());
    }

    /// A stored block that claims 65535 bytes and has one takes no memory for the rest.
    #[test]
    fn a_claimed_length_takes_no_memory() {
        let mut out = Output::new(usize::MAX);
        let result = blocks(
            &mut BitReader::new(&[1, 0xff, 0xff, 0, 0, b'x']),
            &mut out,
        );
        assert_eq!(result, Err(FlateError::Truncated));
        assert_eq!(out.bytes.capacity(), 0);
    }
}

// Written for solidcorex. Apache-2.0.
//! Packing as Deflate data: one block with the fixed codes (§3.2.6), its matches found through
//! chains of earlier places that start with the same three bytes (§4).

use crate::bits::BitWriter;
use crate::tables::{DISTANCES, END_OF_BLOCK, LENGTHS, MAX_MATCH, MIN_MATCH, Range, WINDOW};

/// How many earlier places are tried for a match: more pack a little tighter and take longer.
const TRIES: usize = 64;
/// The size of the hash of three bytes, in bits.
const HASH_BITS: u32 = 15;

/// Packs `data` as raw Deflate data (RFC 1951).
///
/// The same input gives the same bytes. Text gets smaller; bytes without repeats can grow, by an
/// eighth, rounded up, and two bytes at the most.
#[must_use]
pub fn deflate(data: &[u8]) -> Vec<u8> {
    deflate_after(Vec::new(), data)
}

/// Packs `data` behind the bytes of `out`.
pub(crate) fn deflate_after(out: Vec<u8>, data: &[u8]) -> Vec<u8> {
    let mut bits = BitWriter::after(out);
    // The last block, of type 1.
    bits.put(1, 1);
    bits.put(1, 2);
    let mut places = Places::new();
    let mut at = 0;
    while let Some(&byte) = data.get(at) {
        let taken = if let Some((length, distance)) = places.longest_match(data, at) {
            put_match(&mut bits, length, distance);
            length
        } else {
            put_symbol(&mut bits, u16::from(byte));
            1
        };
        for place in at..at + taken {
            places.add(data, place);
        }
        at += taken;
    }
    put_symbol(&mut bits, END_OF_BLOCK);
    bits.finish()
}

/// Writes a symbol of the fixed literal and length code (the table of §3.2.6).
fn put_symbol(bits: &mut BitWriter, symbol: u16) {
    match symbol {
        0..=143 => bits.put_code(0b0011_0000 + symbol, 8),
        144..=255 => bits.put_code(0b1_1001_0000 + (symbol - 144), 9),
        256..=279 => bits.put_code(symbol - 256, 7),
        _ => bits.put_code(0b1100_0000 + (symbol - 280), 8),
    }
}

/// Writes a match of `length` bytes (3 to 258) from `distance` back (1 to 32768).
fn put_match(bits: &mut BitWriter, length: usize, distance: usize) {
    let (symbol, rest, extra) = in_ranges(&LENGTHS, length);
    put_symbol(bits, END_OF_BLOCK + 1 + symbol);
    bits.put(rest, extra);
    let (symbol, rest, extra) = in_ranges(&DISTANCES, distance);
    bits.put_code(symbol, 5);
    bits.put(rest, extra);
}

/// The range that holds `value`: its index, how far into it the value is, and the bits that is
/// written in.
fn in_ranges(ranges: &[Range], value: usize) -> (u16, u16, u32) {
    let index = ranges
        .partition_point(|range| usize::from(range.first) <= value)
        .saturating_sub(1);
    let (first, extra) = ranges
        .get(index)
        .map_or((0, 0), |range| (range.first, range.extra));
    (index as u16, (value - usize::from(first)) as u16, extra)
}

/// The places passed, chained by the hash of the three bytes they start with.
struct Places {
    /// By hash: one more than the last place with it, or 0 for none.
    last: Vec<usize>,
    /// By place modulo [`WINDOW`]: how far back the place before it in its chain is, or 0 when
    /// there is none within the window.
    back: Vec<u16>,
}

impl Places {
    fn new() -> Self {
        Self {
            last: vec![0; 1 << HASH_BITS],
            back: vec![0; WINDOW],
        }
    }

    /// The hash of the three bytes at `at`; none where fewer are left.
    fn hash(data: &[u8], at: usize) -> Option<usize> {
        let &[a, b, c] = data.get(at..)?.first_chunk()?;
        // Multiplied by 2^32 over the golden ratio, whose high bits depend on every byte.
        let spread = u32::from_le_bytes([a, b, c, 0]).wrapping_mul(0x9e37_79b9);
        Some((spread >> (32 - HASH_BITS)) as usize)
    }

    /// Adds the place `at`, the next after the last one added.
    fn add(&mut self, data: &[u8], at: usize) {
        let Some(last) = Self::hash(data, at).and_then(|hash| self.last.get_mut(hash)) else {
            return;
        };
        let before = core::mem::replace(last, at + 1);
        if let Some(back) = self.back.get_mut(at % WINDOW) {
            *back = match before {
                0 => 0,
                before => u16::try_from(at + 1 - before)
                    .ok()
                    .filter(|&distance| usize::from(distance) <= WINDOW)
                    .unwrap_or(0),
            };
        }
    }

    /// The longest match for the bytes at `at` among the places tried, as length and distance;
    /// the nearest of equal ones.
    fn longest_match(&self, data: &[u8], at: usize) -> Option<(usize, usize)> {
        let here = data.get(at..)?;
        let mut place = self.last.get(Self::hash(data, at)?)?.checked_sub(1)?;
        let mut best: Option<(usize, usize)> = None;
        for _ in 0..TRIES {
            let distance = at - place;
            if distance > WINDOW {
                break;
            }
            let length = data
                .get(place..)?
                .iter()
                .zip(here.iter().take(MAX_MATCH))
                .take_while(|(a, b)| a == b)
                .count();
            // Different bytes can share a hash, so even the third byte may differ.
            if length >= MIN_MATCH && best.is_none_or(|(longest, _)| length > longest) {
                best = Some((length, distance));
                if length == MAX_MATCH {
                    break;
                }
            }
            match self.back.get(place % WINDOW) {
                Some(&back) if back != 0 => place -= usize::from(back),
                _ => break,
            }
        }
        best
    }
}

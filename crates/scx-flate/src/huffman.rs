// Written for solidcorex. Apache-2.0.
//! Prefix codes from their lengths (§3.2.2), and reading a symbol.

use crate::bits::{BitReader, reversed};
use crate::error::{CodeSet, FlateError};

/// The longest code, in bits.
const MAX_BITS: usize = 15;
/// Codes up to this length are read with one look-up. The table is small because a hostile file
/// can ask for a new one every few bytes.
const FAST_BITS: u32 = 9;

/// A prefix code, ready to read symbols with.
pub(crate) struct Decoder {
    set: CodeSet,
    /// By the next [`FAST_BITS`] bits: the symbol times 16 plus its code's length, or 0 where
    /// the code is longer or there is none.
    fast: [u16; 1 << FAST_BITS],
    /// How many codes there are of each length; none of length 0.
    counts: [u16; MAX_BITS + 1],
    /// The symbols that have a code, in the codes' order.
    symbols: Vec<u16>,
}

/// The first code of each length, by the algorithm of §3.2.2 step 2. The lengths must leave no
/// code out of room.
fn first_codes(counts: &[u16; MAX_BITS + 1]) -> [u16; MAX_BITS + 1] {
    let mut code = 0;
    let mut shorter = 0;
    counts.map(|count| {
        code = (code + shorter) << 1;
        shorter = count;
        code
    })
}

impl Decoder {
    /// The code whose symbol `i` has a code of `lengths[i]` bits, at most 15, or none for 0.
    ///
    /// The lengths must use up the room for codes exactly. Two exceptions, of §3.2.7: a lone
    /// code of one bit, and no code at all, where a block has only literals. Then the bits that
    /// are no code are refused when they are met.
    pub(crate) fn new(lengths: &[u8], set: CodeSet) -> Result<Self, FlateError> {
        let bad = FlateError::BadCode(set);
        let mut counts = [0_u16; MAX_BITS + 1];
        for &length in lengths.iter().filter(|&&length| length != 0) {
            *counts.get_mut(usize::from(length)).ok_or(bad)? += 1;
        }
        // The room left, in codes of the length at hand.
        let mut room = 1_u32;
        for &count in counts.iter().skip(1) {
            room = (room * 2).checked_sub(u32::from(count)).ok_or(bad)?;
        }
        let codes: u16 = counts.iter().sum();
        let lone = codes == 1 && counts.get(1) == Some(&1);
        if room != 0 && codes != 0 && !lone {
            return Err(bad);
        }

        let mut next = first_codes(&counts);
        let mut coded: Vec<(u8, u16)> = (0_u16..)
            .zip(lengths)
            .filter(|&(_, &length)| length != 0)
            .map(|(symbol, &length)| (length, symbol))
            .collect();
        // By length, then by symbol: the codes' own order.
        coded.sort_unstable();
        let mut fast = [0_u16; 1 << FAST_BITS];
        for &(length, symbol) in &coded {
            let bits = u32::from(length);
            if bits > FAST_BITS {
                break;
            }
            let Some(code) = next.get_mut(usize::from(length)) else {
                break;
            };
            // Every index whose lowest bits are the code, as it is read first bit first.
            let start = usize::from(reversed(*code, bits));
            for entry in fast.iter_mut().skip(start).step_by(1 << bits) {
                *entry = symbol << 4 | u16::from(length);
            }
            *code += 1;
        }
        Ok(Self {
            set,
            fast,
            counts,
            symbols: coded.into_iter().map(|(_, symbol)| symbol).collect(),
        })
    }

    /// Reads one symbol.
    pub(crate) fn read(&self, bits: &mut BitReader<'_>) -> Result<u16, FlateError> {
        let (held, count) = bits.peek();
        let index = (held & ((1 << FAST_BITS) - 1)) as usize;
        if let Some(&entry) = self.fast.get(index).filter(|&&entry| entry != 0) {
            bits.skip(u32::from(entry & 15))?;
            return Ok(entry >> 4);
        }
        self.read_long(bits, held, count)
    }

    /// Reads a symbol bit by bit, from the next bits `held`, of which `count` are data.
    fn read_long(
        &self,
        bits: &mut BitReader<'_>,
        held: u64,
        count: u32,
    ) -> Result<u16, FlateError> {
        // `code` is the bits so far, less the first code of their length; `before` counts the
        // symbols of shorter codes.
        let mut code = 0_usize;
        let mut before = 0_usize;
        for (length, &codes) in (1_u32..).zip(self.counts.iter().skip(1)) {
            code = code * 2 + (held >> (length - 1) & 1) as usize;
            let codes = usize::from(codes);
            if code < codes {
                bits.skip(length)?;
                return self
                    .symbols
                    .get(before + code)
                    .copied()
                    .ok_or(FlateError::BadSymbol(self.set));
            }
            code -= codes;
            before += codes;
        }
        // No code starts so. With fewer bits than the longest code, the data may just end here.
        Err(if (count as usize) < MAX_BITS {
            FlateError::Truncated
        } else {
            FlateError::BadSymbol(self.set)
        })
    }
}

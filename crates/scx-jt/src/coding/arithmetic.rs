// Written for solidcorex. Apache-2.0.
//! The arithmetic codec (§10.3.3) in the 16-bit whole numbers the reference describes, and
//! its table of probabilities (§10.2.1, §10.2.2).
//!
//! The values share the line from 0 to 1 in the table's order. A text ends where its encoder
//! had said enough; the bits after it read as zeros.

use super::bits::Bits;
use super::error::{CodingError, Damage, reserve};
use super::input::Input;

/// The top bit of the registers.
const TOP: u32 = 1 << 15;
/// The bit below it.
const NEXT: u32 = 1 << 14;

/// A table's entry.
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// Where its share of the line starts, and where the next one's does.
    low: u32,
    high: u32,
    /// The value, or `None` for the mark that the next value was set aside.
    value: Option<i64>,
}

/// How often each value occurs, scaled.
#[derive(Clone, Debug)]
pub(crate) struct Table {
    entries: Vec<Entry>,
    total: u32,
}

impl Table {
    /// Read the table of a packet of values of `width` bits (32 or 64).
    pub(crate) fn read(input: &mut Input<'_>, width: u32) -> Result<Self, CodingError> {
        let fault = || CodingError::from(Damage::Probabilities);
        let mut rest = *input;
        let data = rest.take(rest.left())?;
        let mut bits = Bits::new(data, usize::MAX);
        let n = bits.take(16)? as usize;
        let count_bits = bits.take(6)? as u32;
        let value_bits = bits.take(7)? as u32;
        // A number of more than 32 bits has its low 32 first.
        let long = |bits: &mut Bits<'_>, n: u32| -> Result<u64, CodingError> {
            let low = bits.take(n.min(32))?;
            Ok(low | (bits.take(n.saturating_sub(32))? << 32))
        };
        let least = long(&mut bits, width)?;
        if count_bits > 32 || value_bits > width || n == 0 {
            return Err(fault());
        }
        if n * (1 + count_bits + value_bits) as usize > bits.left() {
            return Err(CodingError::CutOff);
        }
        let mut entries = Vec::new();
        reserve(&mut entries, n)?;
        let (mut total, mut escaped) = (0_u32, false);
        for _ in 0..n {
            let escape = bits.bit()?;
            let count = bits.take(count_bits)? as u32;
            let value = long(&mut bits, value_bits)?.wrapping_add(least);
            if escape && core::mem::replace(&mut escaped, true) {
                return Err(fault());
            }
            let low = total;
            total = total.checked_add(count).ok_or_else(fault)?;
            entries.push(Entry {
                low,
                high: total,
                value: (!escape).then(|| super::packet::wrap(value.cast_signed(), width)),
            });
        }
        // The registers tell at the most 2^16 shares apart.
        if total == 0 || total > 1 << 16 {
            return Err(fault());
        }
        input.take(bits.at().div_ceil(8))?;
        Ok(Self { entries, total })
    }

    /// The entry whose share holds `at`.
    fn at(&self, at: u32) -> Option<Entry> {
        let i = self.entries.partition_point(|e| e.high <= at);
        self.entries.get(i).copied()
    }
}

/// The `n` symbols of a text, each given to `push`: a value, or `None` where the value was set
/// aside.
pub(crate) fn decode(
    text: &mut Bits<'_>,
    table: &Table,
    n: usize,
    mut push: impl FnMut(Option<i64>) -> Result<(), CodingError>,
) -> Result<(), CodingError> {
    let mut next = || {
        if text.left() > 0 {
            text.take(1).map(|b| b as u32)
        } else {
            Ok(0)
        }
    };
    let (mut low, mut high) = (0_u32, 0xffff_u32);
    let mut code = 0;
    for _ in 0..16 {
        code = (code << 1) | next()?;
    }
    for _ in 0..n {
        let range = u64::from(high - low) + 1;
        let total = u64::from(table.total);
        let place = ((u64::from(code - low) + 1) * total - 1) / range;
        let entry = table.at(place as u32).ok_or(Damage::Probabilities)?;
        let share = |part: u32| (range * u64::from(part) / total) as u32;
        high = (low + share(entry.high))
            .checked_sub(1)
            .ok_or(Damage::Probabilities)?;
        low += share(entry.low);
        if !(low..=high).contains(&code) {
            return Err(Damage::Probabilities.into());
        }
        push(entry.value)?;
        loop {
            if (low ^ high) & TOP != 0 {
                if low & NEXT == 0 || high & NEXT != 0 {
                    break;
                }
                // The two close in on the middle: drop the second bit, which differs from the
                // first in both.
                low &= NEXT - 1;
                high |= NEXT;
                code ^= NEXT;
            }
            low = (low << 1) & 0xffff;
            high = ((high << 1) & 0xffff) | 1;
            code = ((code << 1) & 0xffff) | next()?;
        }
    }
    Ok(())
}

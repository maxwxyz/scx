// Written for solidcorex. Apache-2.0.
//! LZMA2: chunks of LZMA data or of plain bytes. Written from the public LZMA specification
//! (Igor Pavlov, in the public domain) and the LZMA2 chunk layout the xz format uses.

use super::error::{CodingError, Damage, reserve};
use super::input::Input;

/// The number of states the decoder can be in, by the last few things it met.
const STATES: usize = 12;
/// The states below this follow a literal.
const AFTER_LITERAL: usize = 7;
/// The most positions, of 2^pb, a probability can depend on.
const POSITIONS: usize = 1 << 4;
/// Half, as a probability out of 2^11.
const HALF: u16 = 1 << 10;
/// The shortest match.
const SHORTEST: usize = 2;

// Where each kind of probability starts in the one table of them.
const IS_MATCH: usize = 0;
const IS_REP: usize = IS_MATCH + STATES * POSITIONS;
const IS_REP0: usize = IS_REP + STATES;
const IS_REP1: usize = IS_REP0 + STATES;
const IS_REP2: usize = IS_REP1 + STATES;
const IS_LONG: usize = IS_REP2 + STATES;
/// The slot of a distance: 6 bits, by the match's length up to 5.
const SLOT: usize = IS_LONG + STATES * POSITIONS;
/// The low bits of a distance in slots 4 to 13.
const SPECIAL: usize = SLOT + 4 * 64;
/// The low four bits of a longer distance.
const ALIGN: usize = SPECIAL + 128;
const MATCH_LENGTH: usize = ALIGN + 16;
const REP_LENGTH: usize = MATCH_LENGTH + LENGTHS;
const LITERAL: usize = REP_LENGTH + LENGTHS;
/// The probabilities of a length: two choices, 3 bits by position twice, 8 bits.
const LENGTHS: usize = 2 + 2 * 8 * POSITIONS + 256;
/// The probabilities of a literal in one context.
const LITERALS: usize = 0x300;

/// A bit the text gives with a stated probability, the arithmetic of one chunk.
struct Range<'a> {
    text: Input<'a>,
    range: u32,
    code: u32,
}

impl<'a> Range<'a> {
    fn new(chunk: &'a [u8]) -> Result<Self, CodingError> {
        let mut text = Input::new(chunk, true);
        if text.u8()? != 0 {
            return Err(Damage::Lzma.into());
        }
        let code = text.u32()?;
        Ok(Self {
            text,
            range: u32::MAX,
            code,
        })
    }

    fn fill(&mut self) -> Result<(), CodingError> {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = (self.code << 8) | u32::from(self.text.u8()?);
        }
        Ok(())
    }

    fn bit(&mut self, p: &mut u16) -> Result<usize, CodingError> {
        self.fill()?;
        let bound = (self.range >> 11) * u32::from(*p);
        if self.code < bound {
            self.range = bound;
            *p += (2048 - *p) >> 5;
            Ok(0)
        } else {
            self.range -= bound;
            self.code -= bound;
            *p -= *p >> 5;
            Ok(1)
        }
    }

    /// `n` bits as likely one as zero.
    fn even(&mut self, n: u32) -> Result<usize, CodingError> {
        let mut out = 0;
        for _ in 0..n {
            self.fill()?;
            self.range >>= 1;
            let one = self.code >= self.range;
            if one {
                self.code -= self.range;
            }
            out = (out << 1) | usize::from(one);
        }
        Ok(out)
    }

    /// Whether the chunk was used up and ended as an encoder ends it.
    fn finished(&mut self) -> Result<bool, CodingError> {
        self.fill()?;
        Ok(self.text.left() == 0 && self.code == 0)
    }
}

/// What the chunks carry from one to the next.
struct Lzma {
    probabilities: Vec<u16>,
    state: usize,
    /// The last four distances, less one, the newest first.
    reps: [usize; 4],
    lc: u32,
    lp: u32,
    pb: u32,
}

impl Lzma {
    /// The parameters of a properties byte.
    fn set(&mut self, byte: u8) -> Result<(), CodingError> {
        let byte = u32::from(byte);
        let (lc, lp, pb) = (byte % 9, byte / 9 % 5, byte / 45);
        if pb > 4 || lc + lp > 4 {
            return Err(Damage::Lzma2.into());
        }
        (self.lc, self.lp, self.pb) = (lc, lp, pb);
        Ok(())
    }

    /// The state at the start.
    fn reset(&mut self) -> Result<(), CodingError> {
        let size = LITERAL + (LITERALS << (self.lc + self.lp));
        self.probabilities.clear();
        reserve(&mut self.probabilities, size)?;
        self.probabilities.resize(size, HALF);
        self.state = 0;
        self.reps = [0; 4];
        Ok(())
    }

    fn bit(&mut self, r: &mut Range<'_>, at: usize) -> Result<usize, CodingError> {
        r.bit(self.probabilities.get_mut(at).ok_or(Damage::Lzma)?)
    }

    /// `n` bits, the high one first, each with a probability by those before it.
    fn tree(&mut self, r: &mut Range<'_>, at: usize, n: u32) -> Result<usize, CodingError> {
        let mut m = 1;
        for _ in 0..n {
            m = (m << 1) | self.bit(r, at + m)?;
        }
        Ok(m - (1 << n))
    }

    /// `n` bits, the low one first.
    fn reverse_tree(&mut self, r: &mut Range<'_>, at: usize, n: u32) -> Result<usize, CodingError> {
        let (mut m, mut out) = (1, 0);
        for i in 0..n {
            let bit = self.bit(r, at + m)?;
            m = (m << 1) | bit;
            out |= bit << i;
        }
        Ok(out)
    }

    /// A match's length less the shortest.
    fn length(&mut self, r: &mut Range<'_>, at: usize, pos: usize) -> Result<usize, CodingError> {
        if self.bit(r, at)? == 0 {
            return self.tree(r, at + 2 + 8 * pos, 3);
        }
        if self.bit(r, at + 1)? == 0 {
            return Ok(8 + self.tree(r, at + 2 + 8 * (POSITIONS + pos), 3)?);
        }
        Ok(16 + self.tree(r, at + 2 + 16 * POSITIONS, 8)?)
    }

    /// A new match's distance less one.
    fn distance(&mut self, r: &mut Range<'_>, length: usize) -> Result<usize, CodingError> {
        let slot = self.tree(r, SLOT + 64 * length.min(3), 6)?;
        if slot < 4 {
            return Ok(slot);
        }
        let low = (slot >> 1) as u32 - 1;
        let base = (2 | (slot & 1)) << low;
        if slot < 14 {
            // The trees of these slots lie one after another: the one of slot 4 starts at 1.
            return Ok(base + self.reverse_tree(r, SPECIAL + base - slot, low)?);
        }
        let high = r.even(low - 4)? << 4;
        Ok(base + high + self.reverse_tree(r, ALIGN, 4)?)
    }

    fn literal(&mut self, r: &mut Range<'_>, out: &Output) -> Result<u8, CodingError> {
        let pos = out.since_reset() & ((1 << self.lp) - 1);
        let before = usize::from(out.back(0).unwrap_or(0));
        let context = (pos << self.lc) + (before >> (8 - self.lc));
        let at = LITERAL + LITERALS * context;
        let mut m = 1;
        if self.state >= AFTER_LITERAL {
            // After a match, by the byte that would have followed it as long as they agree.
            let [rep, ..] = self.reps;
            let mut other = usize::from(out.back(rep).ok_or(Damage::Lzma)?);
            while m < 0x100 {
                other <<= 1;
                let theirs = other & 0x100;
                let bit = self.bit(r, at + 0x100 + theirs + m)?;
                m = (m << 1) | bit;
                if theirs != bit << 8 {
                    break;
                }
            }
        }
        while m < 0x100 {
            m = (m << 1) | self.bit(r, at + m)?;
        }
        Ok(m as u8)
    }

    /// A chunk's `size` bytes.
    fn chunk(&mut self, chunk: &[u8], size: usize, out: &mut Output) -> Result<(), CodingError> {
        let mut r = Range::new(chunk)?;
        let end = out.bytes.len() + size;
        while out.bytes.len() < end {
            let pos = out.since_reset() & ((1 << self.pb) - 1);
            let by_pos = self.state * POSITIONS + pos;
            if self.bit(&mut r, IS_MATCH + by_pos)? == 0 {
                let byte = self.literal(&mut r, out)?;
                out.bytes.push(byte);
                self.state = match self.state {
                    0..=3 => 0,
                    s @ 4..=9 => s - 3,
                    s => s - 6,
                };
                continue;
            }
            let after = usize::from(self.state >= AFTER_LITERAL) * 3;
            let length = if self.bit(&mut r, IS_REP + self.state)? == 0 {
                let length = self.length(&mut r, MATCH_LENGTH, pos)?;
                let distance = self.distance(&mut r, length)?;
                let [a, b, c, _] = self.reps;
                self.reps = [distance, a, b, c];
                self.state = 7 + after;
                length
            } else {
                let [a, b, c, d] = self.reps;
                if self.bit(&mut r, IS_REP0 + self.state)? == 0 {
                    if self.bit(&mut r, IS_LONG + by_pos)? == 0 {
                        self.state = if after == 0 { 9 } else { 11 };
                        out.copy(a, 1, end)?;
                        continue;
                    }
                } else if self.bit(&mut r, IS_REP1 + self.state)? == 0 {
                    self.reps = [b, a, c, d];
                } else if self.bit(&mut r, IS_REP2 + self.state)? == 0 {
                    self.reps = [c, a, b, d];
                } else {
                    self.reps = [d, a, b, c];
                }
                self.state = 8 + after;
                self.length(&mut r, REP_LENGTH, pos)?
            };
            let [rep, ..] = self.reps;
            out.copy(rep, length + SHORTEST, end)?;
        }
        if r.finished()? {
            Ok(())
        } else {
            Err(Damage::Lzma.into())
        }
    }
}

/// The bytes unpacked so far, which matches copy from.
struct Output<'a> {
    bytes: &'a mut Vec<u8>,
    /// Where the dictionary starts: nothing before it can be copied.
    start: usize,
    /// The dictionary's size: nothing farther back can be copied.
    dictionary: usize,
}

impl Output<'_> {
    fn since_reset(&self) -> usize {
        self.bytes.len() - self.start
    }

    /// The byte `distance + 1` back.
    fn back(&self, distance: usize) -> Option<u8> {
        if distance >= self.since_reset() || distance >= self.dictionary {
            return None;
        }
        self.bytes.get(self.bytes.len() - 1 - distance).copied()
    }

    /// Copy `n` bytes from `distance + 1` back, up to the chunk's `end`.
    fn copy(&mut self, distance: usize, n: usize, end: usize) -> Result<(), CodingError> {
        if self.back(distance).is_none() || self.bytes.len() + n > end {
            return Err(Damage::Lzma.into());
        }
        // The two may overlap: a copied byte can be one this copy wrote.
        for _ in 0..n {
            let byte = self.back(distance).ok_or(Damage::Lzma)?;
            self.bytes.push(byte);
        }
        Ok(())
    }
}

/// The size of the dictionary an xz filter's one byte of properties states.
pub(crate) fn dictionary(byte: u8) -> Result<usize, CodingError> {
    let size = match byte {
        0..=39 => (2 | u64::from(byte & 1)) << (byte / 2 + 11),
        40 => u64::from(u32::MAX),
        _ => return Err(Damage::XzBlock.into()),
    };
    Ok(usize::try_from(size).unwrap_or(usize::MAX))
}

/// Unpack the LZMA2 chunks at `input` up to their end mark onto `out`, which grows to `cap`
/// bytes at the most. A match reaches back `dictionary` bytes at the most, and never past
/// where these chunks start.
///
/// # Errors
///
/// [`CodingError::TooLarge`] past `cap`, before the bytes are written; [`CodingError::CutOff`]
/// and [`CodingError::Damaged`] for data that is not whole.
pub fn unpack(
    input: &mut Input<'_>,
    dictionary: usize,
    cap: usize,
    out: &mut Vec<u8>,
) -> Result<(), CodingError> {
    let start = out.len();
    let mut out = Output {
        bytes: out,
        start,
        dictionary,
    };
    let mut lzma = Lzma {
        probabilities: Vec::new(),
        state: 0,
        reps: [0; 4],
        lc: 0,
        lp: 0,
        pb: 0,
    };
    let (mut need_dictionary, mut need_properties) = (true, true);
    let u16_be = |input: &mut Input<'_>| input.array().map(|b| usize::from(u16::from_be_bytes(b)));
    loop {
        let control = input.u8()?;
        match control {
            0 => return Ok(()),
            1 | 0xe0.. => {
                out.start = out.bytes.len();
                need_dictionary = false;
                need_properties = true;
            }
            _ if need_dictionary => return Err(Damage::Lzma2.into()),
            2 | 0x80.. => {}
            _ => return Err(Damage::Lzma2.into()),
        }
        let low = u16_be(input)?;
        let size = 1 + low + (usize::from(control & 0x1f) << 16) * usize::from(control >= 0x80);
        if size > cap.saturating_sub(out.bytes.len()) {
            return Err(CodingError::TooLarge);
        }
        if control < 0x80 {
            let plain = input.take(size)?;
            reserve(out.bytes, size)?;
            out.bytes.extend_from_slice(plain);
            continue;
        }
        let packed = 1 + u16_be(input)?;
        if control >= 0xc0 {
            lzma.set(input.u8()?)?;
            need_properties = false;
        } else if need_properties {
            return Err(Damage::Lzma2.into());
        }
        if control >= 0xa0 {
            lzma.reset()?;
        }
        let chunk = input.take(packed)?;
        reserve(out.bytes, size)?;
        lzma.chunk(chunk, size, &mut out)?;
    }
}

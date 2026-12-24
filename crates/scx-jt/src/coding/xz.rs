// Written for solidcorex. Apache-2.0.
//! The xz container (§10.4), from its public format description, version 1.2.1
//! (tukaani.org/xz/xz-file-format.txt): streams of blocks packed with LZMA2, each block with a
//! check sum, and an index that states every block's sizes again.
//!
//! Everything the container states twice is compared. A block packed with another filter
//! before LZMA2 is [`Unread::XzFilter`]: JT files name LZMA2 alone.

use super::check::{crc32, crc64, sha256};
use super::error::{CodingError, Damage, Unread, reserve};
use super::input::Input;
use super::lzma;

const MAGIC: [u8; 6] = [0xfd, b'7', b'z', b'X', b'Z', 0];
const END_MAGIC: [u8; 2] = *b"YZ";
/// The number of the LZMA2 filter.
const LZMA2: u64 = 0x21;

/// Which check sum follows each block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    None,
    Crc32,
    Crc64,
    Sha256,
}

impl Check {
    /// The check two bytes of stream flags name.
    fn of(flags: [u8; 2]) -> Result<Self, CodingError> {
        match flags {
            [0, 0] => Ok(Self::None),
            [0, 1] => Ok(Self::Crc32),
            [0, 4] => Ok(Self::Crc64),
            [0, 10] => Ok(Self::Sha256),
            [0, id @ ..16] => Err(Unread::XzCheck(id).into()),
            _ => Err(Damage::XzStream.into()),
        }
    }

    const fn size(self) -> usize {
        match self {
            Self::None => 0,
            Self::Crc32 => 4,
            Self::Crc64 => 8,
            Self::Sha256 => 32,
        }
    }

    fn holds(self, data: &[u8], stated: &[u8]) -> bool {
        match self {
            Self::None => stated.is_empty(),
            Self::Crc32 => crc32(data).to_le_bytes() == stated,
            Self::Crc64 => crc64(data).to_le_bytes() == stated,
            Self::Sha256 => sha256(data) == stated,
        }
    }
}

/// A number of seven bits to a byte, the low ones first, in its shortest form.
fn number(input: &mut Input<'_>, fault: Damage) -> Result<u64, CodingError> {
    let mut out = 0;
    for i in 0..9 {
        let byte = input.u8()?;
        out |= u64::from(byte & 0x7f) << (7 * i);
        if byte < 0x80 {
            if byte == 0 && i > 0 {
                break;
            }
            return Ok(out);
        }
    }
    Err(fault.into())
}

/// Take zeros up to the next multiple of four bytes from `start`.
fn pad(input: &mut Input<'_>, start: usize, fault: Damage) -> Result<(), CodingError> {
    while !(input.at() - start).is_multiple_of(4) {
        if input.u8()? != 0 {
            return Err(fault.into());
        }
    }
    Ok(())
}

/// The bytes from `start` to where `input` is, and their CRC32 next in it.
fn sealed(
    packed: &[u8],
    input: &mut Input<'_>,
    start: usize,
    fault: Damage,
) -> Result<(), CodingError> {
    let bytes = packed.get(start..input.at()).ok_or(CodingError::CutOff)?;
    if input.u32()? == crc32(bytes) {
        Ok(())
    } else {
        Err(fault.into())
    }
}

/// The sizes a block's header states, where it does, and its dictionary's size.
struct Header {
    packed: Option<u64>,
    unpacked: Option<u64>,
    dictionary: usize,
}

/// A block's header, whose first byte was `size`.
fn header(raw: &[u8]) -> Result<Header, CodingError> {
    const FAULT: Damage = Damage::XzBlock;
    let mut input = Input::new(raw, false);
    input.u8()?;
    let flags = input.u8()?;
    if flags & 0x3c != 0 {
        return Err(FAULT.into());
    }
    let packed = (flags & 0x40 != 0)
        .then(|| number(&mut input, FAULT))
        .transpose()?;
    let unpacked = (flags & 0x80 != 0)
        .then(|| number(&mut input, FAULT))
        .transpose()?;
    let id = number(&mut input, FAULT)?;
    if flags & 3 != 0 || id != LZMA2 {
        return Err(Unread::XzFilter(id).into());
    }
    if number(&mut input, FAULT)? != 1 {
        return Err(FAULT.into());
    }
    let dictionary = lzma::dictionary(input.u8()?)?;
    if input.take(input.left())?.iter().any(|&b| b != 0) {
        return Err(FAULT.into());
    }
    Ok(Header {
        packed,
        unpacked,
        dictionary,
    })
}

/// The next block: its size without padding and its unpacked size.
fn block(
    packed: &[u8],
    input: &mut Input<'_>,
    check: Check,
    cap: usize,
    out: &mut Vec<u8>,
) -> Result<(u64, u64), CodingError> {
    const FAULT: Damage = Damage::XzBlock;
    let start = input.at();
    let size = 4 * usize::from(packed.get(start).copied().ok_or(CodingError::CutOff)?);
    let raw = input.take(size)?;
    sealed(packed, input, start, FAULT)?;
    let header = header(raw).map_err(|e| match e {
        // The header is whole: a field that runs past its end contradicts its size.
        CodingError::CutOff => FAULT.into(),
        e => e,
    })?;
    let (data, before) = (input.at(), out.len());
    if header
        .unpacked
        .is_some_and(|n| n > cap.saturating_sub(before) as u64)
    {
        return Err(CodingError::TooLarge);
    }
    lzma::unpack(input, header.dictionary, cap, out)?;
    let (taken, gave) = ((input.at() - data) as u64, (out.len() - before) as u64);
    if header.packed.is_some_and(|n| n != taken) || header.unpacked.is_some_and(|n| n != gave) {
        return Err(FAULT.into());
    }
    let padded = input.at();
    pad(input, start, FAULT)?;
    let padding = (input.at() - padded) as u64;
    let stated = input.take(check.size())?;
    if !check.holds(out.get(before..).unwrap_or_default(), stated) {
        return Err(Damage::XzCheck.into());
    }
    Ok(((input.at() - start) as u64 - padding, gave))
}

/// One stream, onto `out`.
fn stream(
    packed: &[u8],
    input: &mut Input<'_>,
    cap: usize,
    out: &mut Vec<u8>,
) -> Result<(), CodingError> {
    const INDEX: Damage = Damage::XzIndex;
    if input.array()? != MAGIC {
        return Err(Damage::XzStream.into());
    }
    let at = input.at();
    let flags = input.array()?;
    sealed(packed, input, at, Damage::XzStream)?;
    let check = Check::of(flags)?;

    let mut blocks = Vec::new();
    loop {
        // A block starts with its header's size, the index with a zero.
        match packed.get(input.at()) {
            None => return Err(CodingError::CutOff),
            Some(0) => break,
            Some(_) => {
                let sizes = block(packed, input, check, cap, out)?;
                reserve(&mut blocks, 1)?;
                blocks.push(sizes);
            }
        }
    }

    let start = input.at();
    input.u8()?;
    if number(input, INDEX)? != blocks.len() as u64 {
        return Err(INDEX.into());
    }
    for sizes in blocks {
        if (number(input, INDEX)?, number(input, INDEX)?) != sizes {
            return Err(INDEX.into());
        }
    }
    pad(input, start, INDEX)?;
    sealed(packed, input, start, INDEX)?;
    let index = (input.at() - start) as u64;

    let sum = input.u32()?;
    let at = input.at();
    let backward = input.u32()?;
    let again: [u8; 2] = input.array()?;
    let end = input.array::<2>()?;
    let sealed = packed.get(at..at + 6).map(crc32) == Some(sum);
    if !sealed || (u64::from(backward) + 1) * 4 != index || again != flags || end != END_MAGIC {
        return Err(Damage::XzStream.into());
    }
    Ok(())
}

/// Unpack every stream of `packed`, all of it, into at most `cap` bytes.
///
/// Memory is taken as the bytes come, so a short input that states a large size takes little.
///
/// # Errors
///
/// [`CodingError::TooLarge`] past `cap`; [`CodingError::Unread`] for a filter other than LZMA2 or
/// a check sum the format has reserved; [`CodingError::CutOff`] and [`CodingError::Damaged`] for
/// data that is not whole.
pub fn unpack(packed: &[u8], cap: usize) -> Result<Vec<u8>, CodingError> {
    let mut out = Vec::new();
    let mut input = Input::new(packed, false);
    loop {
        stream(packed, &mut input, cap, &mut out)?;
        // Between and after streams there may be zeros, four at a time.
        while packed.get(input.at()) == Some(&0) {
            if input.array()? != [0; 4] {
                return Err(Damage::XzStream.into());
            }
        }
        if input.left() == 0 {
            return Ok(out);
        }
    }
}

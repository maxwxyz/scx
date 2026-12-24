// Written for solidcorex. Apache-2.0.
//! [`CodingError`]: why packed data could not be unpacked.

use core::fmt;

use scx_num::error::ErrorKind;

/// Why packed data could not be unpacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CodingError {
    /// The data ends before what it states is complete.
    CutOff,
    /// The data contradicts itself or its format.
    Damaged(Damage),
    /// Valid data of a kind this crate does not unpack.
    Unread(Unread),
    /// More output than the caller's cap.
    TooLarge,
    /// More packets inside one another than the format allows.
    TooDeep,
    /// The machine has not the memory.
    Memory,
}

/// What in the data contradicts itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Damage {
    /// The xz stream's header or footer.
    XzStream,
    /// An xz block's header, sizes or padding.
    XzBlock,
    /// The xz index, or its disagreement with the blocks.
    XzIndex,
    /// The unpacked bytes do not have their stated check sum.
    XzCheck,
    /// The order or header of the LZMA2 chunks.
    Lzma2,
    /// The LZMA data of a chunk.
    Lzma,
    /// A negative count, or one the data around it contradicts.
    Count,
    /// A codec number the format does not define.
    Codec(u8),
    /// The bit fields of the chopper codec.
    Chopper,
    /// The window of the move-to-front codec.
    Window,
    /// The table of probabilities of the arithmetic codec, or a text outside it.
    Probabilities,
    /// The text of the bit-length codec.
    BitLength,
    /// The values set aside by the arithmetic codec are more or fewer than it asks for.
    OutOfBand,
    /// A quantiser's range or number of bits.
    Quantiser,
    /// A code outside its quantiser's range.
    Code,
}

/// Valid data of a kind this crate does not unpack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unread {
    /// An xz filter other than LZMA2 alone, by its number.
    XzFilter(u64),
    /// An xz check sum the format has reserved, by its number.
    XzCheck(u8),
}

impl CodingError {
    /// The class of the error (docs/01-architecture.md §5.1).
    #[must_use]
    pub const fn kind(self) -> ErrorKind {
        match self {
            Self::CutOff | Self::Damaged(_) => ErrorKind::Refused,
            Self::Unread(_) => ErrorKind::Unsupported,
            Self::TooLarge | Self::TooDeep | Self::Memory => ErrorKind::Exhausted,
        }
    }
}

impl From<Damage> for CodingError {
    fn from(d: Damage) -> Self {
        Self::Damaged(d)
    }
}

impl From<Unread> for CodingError {
    fn from(u: Unread) -> Self {
        Self::Unread(u)
    }
}

impl core::error::Error for CodingError {}

impl fmt::Display for CodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CutOff => f.write_str("the packed data ends too early"),
            Self::Damaged(d) => write!(f, "damaged packed data: {d}"),
            Self::Unread(u) => write!(f, "{u}"),
            Self::TooLarge => f.write_str("the data unpacks to more than the limit"),
            Self::TooDeep => f.write_str("more than eight packets inside one another"),
            Self::Memory => f.write_str("not enough memory to unpack"),
        }
    }
}

impl fmt::Display for Damage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::XzStream => "the header or footer of the xz stream",
            Self::XzBlock => "an xz block",
            Self::XzIndex => "the xz index",
            Self::XzCheck => "the check sum of the unpacked bytes",
            Self::Lzma2 => "the LZMA2 chunks",
            Self::Lzma => "the LZMA data",
            Self::Count => "a count",
            Self::Codec(c) => return write!(f, "{c} names no codec"),
            Self::Chopper => "the bit fields of the chopper codec",
            Self::Window => "the window of the move-to-front codec",
            Self::Probabilities => "the table of the arithmetic codec",
            Self::BitLength => "the text of the bit-length codec",
            Self::OutOfBand => "the values set aside by the arithmetic codec",
            Self::Quantiser => "a quantiser's range",
            Self::Code => "a code outside its quantiser's range",
        })
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::XzFilter(id) => write!(f, "the xz filter {id:#x} is not read"),
            Self::XzCheck(id) => write!(f, "the xz check sum {id} is not read"),
        }
    }
}

/// `n` more places in `out`, or [`CodingError::Memory`].
pub(crate) fn reserve<T>(out: &mut Vec<T>, n: usize) -> Result<(), CodingError> {
    out.try_reserve(n).map_err(|_| CodingError::Memory)
}

// Written for solidcorex. Apache-2.0.
//! The crate's one error type, [`FlateError`].

use core::fmt;

/// Which of a block's codes an error is about (§3.2.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeSet {
    /// The code the other two codes' lengths are written in.
    CodeLengths,
    /// The code of literals, match lengths and the end of the block.
    Literals,
    /// The code of match distances.
    Distances,
}

impl fmt::Display for CodeSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CodeLengths => "code length",
            Self::Literals => "literal and length",
            Self::Distances => "distance",
        })
    }
}

/// Why data could not be unpacked.
///
/// In the classes of docs/01-architecture.md §5.1, [`FlateError::OutputLimit`] and
/// [`FlateError::OutOfMemory`] are `Exhausted`, [`FlateError::Dictionary`] is `Unsupported`, and
/// every other one is `Refused`. The crate has no `kind()`, as `ErrorKind` is `scx-num`'s and
/// this crate depends on nothing: a caller maps the variants into its own error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FlateError {
    /// The data ends before the stream does.
    Truncated,
    /// The data unpacks to more than the caller's limit.
    OutputLimit {
        /// The limit, in bytes.
        limit: usize,
    },
    /// The machine has no memory for output that is within the limit.
    OutOfMemory,
    /// A block of the reserved type 3.
    BlockType,
    /// A stored block's length and its complement do not agree.
    StoredLength {
        /// The length, `LEN`.
        length: u16,
        /// What should be its complement, `NLEN`.
        complement: u16,
    },
    /// A block states more literal and length codes than the 286 there are.
    TooManyCodes {
        /// The number stated.
        stated: usize,
    },
    /// A repeated code length with none before it, or a repeat past the last code.
    CodeLengthRepeat,
    /// Code lengths that give no usable prefix code: more codes than the lengths have room
    /// for, or room left over.
    BadCode(CodeSet),
    /// A block whose code has no symbol for its end.
    NoEndOfBlock,
    /// Bits that are no code of the set, or the code of a symbol that has no meaning.
    BadSymbol(CodeSet),
    /// A match that starts before the first byte of the output.
    DistanceTooFar {
        /// How far back the match starts.
        distance: usize,
        /// The bytes unpacked so far.
        written: usize,
    },
    /// The first two bytes are not a zlib header for Deflate data (RFC 1950 §2.2).
    ZlibHeader {
        /// The two bytes.
        bytes: [u8; 2],
    },
    /// The zlib data needs a preset dictionary, which this crate does not take.
    Dictionary,
    /// The unpacked bytes do not have the checksum the zlib data states.
    Checksum {
        /// The Adler-32 the data states.
        stated: u32,
        /// The Adler-32 of the bytes.
        computed: u32,
    },
}

impl FlateError {
    /// The stable name of the cause.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Truncated => "truncated",
            Self::OutputLimit { .. } => "output_limit",
            Self::OutOfMemory => "out_of_memory",
            Self::BlockType => "block_type",
            Self::StoredLength { .. } => "stored_length",
            Self::TooManyCodes { .. } => "too_many_codes",
            Self::CodeLengthRepeat => "code_length_repeat",
            Self::BadCode(_) => "bad_code",
            Self::NoEndOfBlock => "no_end_of_block",
            Self::BadSymbol(_) => "bad_symbol",
            Self::DistanceTooFar { .. } => "distance_too_far",
            Self::ZlibHeader { .. } => "zlib_header",
            Self::Dictionary => "dictionary",
            Self::Checksum { .. } => "checksum",
        }
    }
}

impl fmt::Display for FlateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("the packed data ends too early"),
            Self::OutputLimit { limit } => {
                write!(
                    f,
                    "the data unpacks to more than the limit of {limit} bytes"
                )
            }
            Self::OutOfMemory => f.write_str("no memory for the unpacked data"),
            Self::BlockType => f.write_str("a block of the reserved type 3"),
            Self::StoredLength { length, complement } => write!(
                f,
                "a stored block's length {length:#06x} does not agree with its complement {complement:#06x}"
            ),
            Self::TooManyCodes { stated } => {
                write!(
                    f,
                    "a block states {stated} literal and length codes, more than 286"
                )
            }
            Self::CodeLengthRepeat => {
                f.write_str("a code length repeated with none before it or past the last code")
            }
            Self::BadCode(set) => write!(f, "the lengths of the {set} code give no prefix code"),
            Self::NoEndOfBlock => f.write_str("a block's code has no symbol for its end"),
            Self::BadSymbol(set) => write!(f, "bits that are no {set} code"),
            Self::DistanceTooFar { distance, written } => write!(
                f,
                "a match starts {distance} bytes back, with {written} bytes unpacked"
            ),
            Self::ZlibHeader { bytes: [a, b] } => {
                write!(f, "{a:#04x} {b:#04x} is no zlib header")
            }
            Self::Dictionary => f.write_str("the zlib data needs a preset dictionary"),
            Self::Checksum { stated, computed } => write!(
                f,
                "the unpacked data has the checksum {computed:08x}, not the stated {stated:08x}"
            ),
        }
    }
}

impl core::error::Error for FlateError {}

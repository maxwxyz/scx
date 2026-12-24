// Written for solidcorex. Apache-2.0.
//! The format's constants: match lengths and distances as symbols (§3.2.5), and the fixed code
//! lengths (§3.2.6).

/// The symbol of the literal and length code that ends a block.
pub(crate) const END_OF_BLOCK: u16 = 256;
/// The shortest and the longest match.
pub(crate) const MIN_MATCH: usize = 3;
pub(crate) const MAX_MATCH: usize = 258;
/// The furthest a match reaches back.
pub(crate) const WINDOW: usize = 32768;

/// A range of values that share a symbol: the first of them, and how many extra bits after the
/// symbol say which one it is.
#[derive(Clone, Copy)]
pub(crate) struct Range {
    pub(crate) first: u16,
    pub(crate) extra: u32,
}

/// Pairs two columns of a table of §3.2.5.
const fn ranges<const N: usize>(first: [u16; N], extra: [u32; N]) -> [Range; N] {
    let mut out = [Range { first: 0, extra: 0 }; N];
    let mut i = 0;
    // Evaluated by the compiler only, where an index out of range is a build error.
    #[allow(clippy::indexing_slicing)]
    while i < N {
        out[i] = Range {
            first: first[i],
            extra: extra[i],
        };
        i += 1;
    }
    out
}

/// The match lengths of the symbols 257 to 285.
pub(crate) const LENGTHS: [Range; 29] = ranges(
    [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ],
);

/// The match distances of the symbols 0 to 29.
pub(crate) const DISTANCES: [Range; 30] = ranges(
    [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ],
    [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ],
);

/// The order in which a block gives the lengths of the code length code (§3.2.7).
pub(crate) const CODE_LENGTH_ORDER: [u8; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The lengths of the fixed literal and length code. 286 and 287 take part in the code and
/// never occur.
pub(crate) fn fixed_literal_lengths() -> [u8; 288] {
    core::array::from_fn(|symbol| match symbol {
        0..=143 | 280..=287 => 8,
        144..=255 => 9,
        _ => 7,
    })
}

/// The lengths of the fixed distance code. 30 and 31 take part in the code and never occur.
pub(crate) const FIXED_DISTANCE_LENGTHS: [u8; 32] = [5; 32];

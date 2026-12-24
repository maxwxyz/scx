// Written for solidcorex. Apache-2.0.
//! Unpacking against streams made by hand from RFC 1951 and RFC 1950, refusals by cause, damage
//! (every prefix, every flipped bit, random bytes) and round trips.

#![allow(clippy::unwrap_used)] // a failed unwrap is a failed test

use scx_flate::{
    CodeSet, FlateError, Unpacked, adler32, deflate, deflate_zlib, inflate, inflate_zlib,
};

/// More than any test here unpacks.
const PLENTY: usize = 1 << 20;

/// Bytes from bits in the order of the stream; anything but `0` and `1` only parts them. A
/// prefix code stands as the RFC prints it, a number with its lowest bit first.
fn stream(bits: &str) -> Vec<u8> {
    let bits: Vec<u8> = bits
        .bytes()
        .filter(|b| matches!(b, b'0' | b'1'))
        .map(|b| b - b'0')
        .collect();
    bits.chunks(8)
        .map(|byte| byte.iter().rev().fold(0, |sum, bit| sum << 1 | bit))
        .collect()
}

fn unpacked(packed: &[u8]) -> Vec<u8> {
    let Unpacked { bytes, used } = inflate(packed, PLENTY).unwrap();
    assert_eq!(used, packed.len());
    bytes
}

fn refusal(bits: &str) -> FlateError {
    inflate(&stream(bits), PLENTY).unwrap_err()
}

/// `SplitMix64`: random bytes that are the same in every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// `n` bytes, each one of `kinds` values.
    fn bytes(&mut self, n: usize, kinds: usize) -> Vec<u8> {
        (0..n).map(|_| self.below(kinds) as u8).collect()
    }
}

/// The head of a block with its own codes. The lengths of `a`, `b`, 256 (the end) and 257 (length
/// 3) are 2, so their codes are 00, 01, 10 and 11; distance 2 alone has a code, 0.
///
/// The code length code gives 0, 1, 2 and 18 two bits each: 00, 01, 10 and 11.
const OWN_CODES: &str = "1 01  10000 10000 0111
    000 000 010 010 000 000 000 000 000 000 000 000 000 000 000 010 000 010
    11 0110101  10 10  11 1111111  11 0001000  10 10  00 01";

/// A zlib stream around a block with its own codes that unpacks to `ababa`.
fn own_codes_zlib() -> Vec<u8> {
    let mut packed = vec![0x78, 0x9c];
    packed.extend(stream(&format!("{OWN_CODES} 00 01 11 0 10")));
    // a = 1 + 97 + 98 + 97 + 98 + 97 = 488; b = 98 + 196 + 293 + 391 + 488 = 1466.
    packed.extend([0x05, 0xba, 0x01, 0xe8]);
    packed
}

#[test]
fn a_stored_block() {
    assert_eq!(
        unpacked(&[0b001, 3, 0, 0xfc, 0xff, b'a', b'b', b'c']),
        b"abc"
    );
    // Two, the first not the last one, and the second empty.
    assert_eq!(
        unpacked(&[0, 1, 0, 0xfe, 0xff, b'x', 1, 0, 0, 0xff, 0xff]),
        b"x"
    );
}

#[test]
fn a_block_with_the_fixed_codes() {
    // `a` is 0x30 + 97, 256 seven zeros.
    let packed = stream("1 10  10010001 0000000");
    assert_eq!(packed, [0x4b, 0x04, 0x00]);
    assert_eq!(unpacked(&packed), b"a");
    // Then length 9 (symbol 263) from distance 1: the match runs into its own bytes.
    let packed = stream("1 10  10010001 0000111 00000 0000000");
    assert_eq!(packed, [0x4b, 0x84, 0x03, 0x00]);
    assert_eq!(unpacked(&packed), b"aaaaaaaaaa");
    // Nine-bit literals: 0x90 is 0x190, 0xff is 0x1ff.
    assert_eq!(
        unpacked(&stream("1 10  110010000 111111111 0000000")),
        [0x90, 0xff]
    );
}

#[test]
fn a_block_with_its_own_codes() {
    assert_eq!(
        unpacked(&stream(&format!("{OWN_CODES} 00 01 11 0 10"))),
        b"ababa"
    );
    let packed = own_codes_zlib();
    let whole = inflate_zlib(&packed, PLENTY).unwrap();
    assert_eq!((whole.bytes, whole.used), (b"ababa".to_vec(), packed.len()));
}

#[test]
fn the_longest_match_and_the_furthest_distance() {
    // `a`, then length 258 (symbol 285) from distance 1.
    assert_eq!(
        unpacked(&stream("1 10  10010001 11000101 00000 0000000")),
        [b'a'; 259]
    );
    // 32768 stored bytes, then length 3 from distance 32768 (symbol 29, all 13 extra bits set).
    let first = Random(1).bytes(32768, 256);
    let mut packed = vec![0, 0x00, 0x80, 0xff, 0x7f];
    packed.extend(&first);
    packed.extend(stream("1 10  0000001 11101 1111111111111 0000000"));
    let bytes = unpacked(&packed);
    assert_eq!(bytes[..32768], first);
    assert_eq!(bytes[32768..], first[..3]);
}

#[test]
fn what_follows_the_stream_is_left() {
    let whole = inflate(&[0x4b, 0x04, 0x00, 1, 2, 3], PLENTY).unwrap();
    assert_eq!((whole.bytes, whole.used), (b"a".to_vec(), 3));
    let mut packed = own_codes_zlib();
    let length = packed.len();
    packed.extend([7; 20]);
    assert_eq!(inflate_zlib(&packed, PLENTY).unwrap().used, length);
}

#[test]
fn adler32_of_known_data() {
    assert_eq!(adler32(b""), 1);
    assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    // By the definition, reduced after every byte: long runs of 255 come closest to overflow.
    let bytes = vec![255; 100_000];
    let (mut a, mut b) = (1_u64, 0_u64);
    for &byte in &bytes {
        a = (a + u64::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    assert_eq!(u64::from(adler32(&bytes)), b << 16 | a);
}

#[test]
fn the_limit_is_the_most_bytes_given() {
    let zeros = vec![0; 1_000_000];
    let packed = deflate_zlib(&zeros);
    assert_eq!(
        inflate_zlib(&packed, 1000),
        Err(FlateError::OutputLimit { limit: 1000 })
    );
    assert_eq!(
        inflate_zlib(&packed, 999_999),
        Err(FlateError::OutputLimit { limit: 999_999 })
    );
    assert_eq!(inflate_zlib(&packed, 1_000_000).unwrap().bytes, zeros);
    // The same for a stored block and for literals.
    let stored = [1, 2, 0, 0xfd, 0xff, b'a', b'b'];
    assert_eq!(
        inflate(&stored, 1),
        Err(FlateError::OutputLimit { limit: 1 })
    );
    assert_eq!(inflate(&stored, 2).unwrap().bytes, b"ab");
    assert_eq!(
        inflate(&[0x4b, 0x04, 0x00], 0),
        Err(FlateError::OutputLimit { limit: 0 })
    );
    assert_eq!(inflate(&deflate(b""), 0).unwrap().bytes, b"");
}

#[test]
fn damaged_blocks_are_refused_by_cause() {
    assert_eq!(refusal(""), FlateError::Truncated);
    assert_eq!(refusal("1 11"), FlateError::BlockType);
    assert_eq!(
        inflate(&[1, 3, 0, 0xfc, 0xfe], PLENTY),
        Err(FlateError::StoredLength {
            length: 3,
            complement: 0xfefc
        })
    );
    assert_eq!(
        refusal("1 10  10010001 0000001 00001 0000000"),
        FlateError::DistanceTooFar {
            distance: 2,
            written: 1
        }
    );
    // The fixed codes of 286 and of distance 30 have no meaning.
    assert_eq!(
        refusal("1 10  11000110 00000 0000000"),
        FlateError::BadSymbol(CodeSet::Literals)
    );
    assert_eq!(
        refusal("1 10  10010001 0000001 11110 0000000"),
        FlateError::BadSymbol(CodeSet::Distances)
    );
}

#[test]
fn damaged_codes_are_refused_by_cause() {
    // 287 literal and length codes.
    assert_eq!(
        refusal("1 01  01111 00000 0000"),
        FlateError::TooManyCodes { stated: 287 }
    );
    // The lengths of 16, 17, 18 and 0: three codes of one bit, then one of two bits only.
    assert_eq!(
        refusal("1 01  00000 00000 0000  100 100 100 000"),
        FlateError::BadCode(CodeSet::CodeLengths)
    );
    assert_eq!(
        refusal("1 01  00000 00000 0000  010 000 000 000"),
        FlateError::BadCode(CodeSet::CodeLengths)
    );
    // 16 (code 0) first, with no length to repeat; then 18 (code 1) twice, 276 of 258 lengths.
    let head = "1 01  00000 00000 0000  100 000 100 000";
    assert_eq!(
        refusal(&format!("{head}  0 00")),
        FlateError::CodeLengthRepeat
    );
    assert_eq!(
        refusal(&format!("{head}  1 1111111 1 1111111")),
        FlateError::CodeLengthRepeat
    );
    // 138 and 120 lengths of 0: none for the end of the block.
    assert_eq!(
        refusal(&format!("{head}  1 1111111 1 1011011")),
        FlateError::NoEndOfBlock
    );
    // A distance other than the one with a code.
    assert_eq!(
        refusal(&format!("{OWN_CODES} 00 01 11 1 10 00000000 00000000")),
        FlateError::BadSymbol(CodeSet::Distances)
    );
}

#[test]
fn damaged_zlib_data_is_refused_by_cause() {
    let good = own_codes_zlib();
    let with = |at: usize, byte: u8| {
        let mut packed = good.clone();
        packed[at] = byte;
        inflate_zlib(&packed, PLENTY).unwrap_err()
    };
    let bytes = [0x78, 0x9d];
    assert_eq!(with(1, 0x9d), FlateError::ZlibHeader { bytes });
    // A dictionary asked for: 0x78bb is a multiple of 31 with bit 5 set.
    assert_eq!(with(1, 0xbb), FlateError::Dictionary);
    // Method 7 and a window of 65536 bytes, each with fitting check bits.
    for bytes in [[0x77, 0x09], [0x88, 0x1c]] {
        assert_eq!(u16::from_be_bytes(bytes) % 31, 0);
        assert_eq!(
            inflate_zlib(&bytes, PLENTY),
            Err(FlateError::ZlibHeader { bytes })
        );
    }
    assert_eq!(
        with(good.len() - 1, 0xe9),
        FlateError::Checksum {
            stated: 0x05ba_01e9,
            computed: 0x05ba_01e8
        }
    );
}

/// Streams of each kind of block, in the zlib format.
fn samples() -> Vec<(Vec<u8>, Vec<u8>)> {
    let text = b"a flange, a second flange and a third flange: 3 flanges".to_vec();
    let mut stored = vec![0x78, 0x9c, 1, 55, 0, !55, 0xff];
    stored.extend(&text);
    stored.extend(adler32(&text).to_be_bytes());
    vec![
        (stored, text.clone()),
        (deflate_zlib(&text), text),
        (own_codes_zlib(), b"ababa".to_vec()),
        (deflate_zlib(&[0; 3000]), vec![0; 3000]),
    ]
}

#[test]
fn every_prefix_is_truncated() {
    for (packed, bytes) in samples() {
        assert_eq!(inflate_zlib(&packed, PLENTY).unwrap().bytes, bytes);
        let raw = &packed[2..packed.len() - 4];
        assert_eq!(unpacked(raw), bytes);
        for end in 0..packed.len() {
            assert_eq!(
                inflate_zlib(&packed[..end], PLENTY),
                Err(FlateError::Truncated),
                "{end}"
            );
        }
        for end in 0..raw.len() {
            assert_eq!(
                inflate(&raw[..end], PLENTY),
                Err(FlateError::Truncated),
                "{end}"
            );
        }
    }
}

#[test]
fn every_flipped_bit_is_an_error_or_changes_nothing() {
    for (mut packed, bytes) in samples() {
        for bit in 0..packed.len() * 8 {
            packed[bit / 8] ^= 1 << (bit % 8);
            if let Ok(whole) = inflate_zlib(&packed, PLENTY) {
                assert_eq!(whole.bytes, bytes, "bit {bit}");
            }
            // Raw data has no checksum, so here the answer may be wrong, but there is one.
            if let Ok(whole) = inflate(&packed[2..], PLENTY) {
                assert!(whole.used <= packed.len() - 2);
            }
            packed[bit / 8] ^= 1 << (bit % 8);
        }
    }
}

/// Random bytes behind each kind of block's head, so that they are read as every part of one.
#[test]
fn random_bytes_never_panic() {
    let mut random = Random(2);
    for _ in 0..200_000 {
        let length = random.below(80);
        let mut data = random.bytes(length, 256);
        if let Some(first) = data.first_mut() {
            // Types 0 to 2, as the reserved one ends at once.
            *first = *first & !6 | (random.below(3) as u8) << 1;
        }
        if let Ok(whole) = inflate(&data, 5000) {
            assert!(whole.bytes.len() <= 5000 && whole.used <= data.len());
        }
    }
}

#[test]
fn random_bytes_come_back() {
    let mut random = Random(3);
    let mut lengths: Vec<usize> = (0..300).collect();
    lengths.extend([5551, 5552, 5553, 32767, 32768, 32769, 65536, 200_000]);
    for length in lengths {
        // From no repeats to hardly anything else.
        for kinds in [256, 17, 2, 1] {
            let bytes = random.bytes(length, kinds);
            let packed = deflate(&bytes);
            assert_eq!(unpacked(&packed), bytes);
            // The bound `deflate` states: nine bits a byte, and ten for the block.
            assert!(
                packed.len() <= length + length.div_ceil(8) + 2,
                "{length} {kinds}"
            );
            let packed = deflate_zlib(&bytes);
            let whole = inflate_zlib(&packed, length).unwrap();
            assert_eq!((whole.bytes, whole.used), (bytes, packed.len()));
        }
    }
}

/// Seven literals of nine bits and the block's ten are 73 bits: the bound `deflate` states, met.
#[test]
fn seven_bytes_grow_to_the_bound() {
    let bytes = [144, 145, 146, 147, 148, 149, 150];
    let packed = deflate(&bytes);
    assert_eq!(packed.len(), 7 + 1 + 2);
    assert_eq!(unpacked(&packed), bytes);
}

/// A repeat exactly as far back as a match reaches, and one byte further.
#[test]
fn a_repeat_at_the_edge_of_the_window() {
    for (gap, packs) in [(32768, true), (32769, false)] {
        let start = Random(4).bytes(gap, 256);
        let twice = [start.as_slice(), &start].concat();
        let packed = deflate(&twice);
        assert_eq!(unpacked(&packed), twice);
        assert_eq!(packed.len() < gap * 5 / 4, packs, "{gap}: {}", packed.len());
    }
}

#[test]
fn the_packed_bytes_are_the_known_ones() {
    assert_eq!(deflate(b""), stream("1 10  0000000"));
    assert_eq!(deflate(b"a"), [0x4b, 0x04, 0x00]);
    assert_eq!(deflate(b"aaaaaaaaaa"), [0x4b, 0x84, 0x03, 0x00]);
    assert_eq!(
        deflate_zlib(b"a"),
        [0x78, 0x5e, 0x4b, 0x04, 0x00, 0x00, 0x62, 0x00, 0x62]
    );
    let text = "#10=CARTESIAN_POINT('',(0.,0.,1.));\n#11=DIRECTION('',(0.,0.,1.));\n".repeat(40);
    assert!(deflate(text.as_bytes()).len() * 10 < text.len());
}

#[test]
fn an_error_says_what_is_wrong() {
    let error = FlateError::OutputLimit { limit: 1000 };
    assert_eq!(error.name(), "output_limit");
    assert_eq!(
        error.to_string(),
        "the data unpacks to more than the limit of 1000 bytes"
    );
    assert_eq!(
        FlateError::BadCode(CodeSet::Distances).to_string(),
        "the lengths of the distance code give no prefix code"
    );
}

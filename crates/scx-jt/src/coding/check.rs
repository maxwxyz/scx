// Written for solidcorex. Apache-2.0.
//! The check sums of the xz container: CRC32, CRC64 and SHA-256, as its format description
//! (version 1.2.1, §6) and FIPS 180-4 give them.

/// The reflected polynomial of CRC32 (IEEE 802.3).
const CRC32: u64 = 0xedb8_8320;
/// The reflected polynomial of CRC64 (ECMA-182).
const CRC64: u64 = 0xc96c_5795_d787_0f42;

/// The table of a reflected polynomial.
const fn table(polynomial: u64) -> [u64; 256] {
    let mut out = [0; 256];
    let mut rest: &mut [u64] = &mut out;
    let mut byte = 0_u64;
    while let [first, more @ ..] = rest {
        let mut r = byte;
        let mut bit = 0;
        while bit < 8 {
            r = if r & 1 == 1 {
                (r >> 1) ^ polynomial
            } else {
                r >> 1
            };
            bit += 1;
        }
        *first = r;
        byte += 1;
        rest = more;
    }
    out
}

static TABLE32: [u64; 256] = table(CRC32);
static TABLE64: [u64; 256] = table(CRC64);

fn crc(table: &[u64; 256], start: u64, data: &[u8]) -> u64 {
    data.iter().fold(start, |r, &b| {
        let entry = table
            .get(usize::from((r as u8) ^ b))
            .copied()
            .unwrap_or_default();
        entry ^ (r >> 8)
    })
}

/// The CRC32 of `data`.
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    !(crc(&TABLE32, 0xffff_ffff, data) as u32)
}

/// The CRC64 of `data`.
#[must_use]
pub fn crc64(data: &[u8]) -> u64 {
    !crc(&TABLE64, u64::MAX, data)
}

/// The first 32 bits of the fractional parts of the cube roots of the first 64 primes.
const ROUND: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The first 32 bits of the fractional parts of the square roots of the first eight primes.
const START: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// One block of 64 bytes, a shorter one read as if zeros followed it.
fn sha256_block(state: &mut [u32; 8], block: &[u8]) {
    let mut last = [0_u32; 16];
    for (w, bytes) in last.iter_mut().zip(block.chunks(4)) {
        *w = bytes
            .iter()
            .chain(&[0; 4])
            .take(4)
            .fold(0, |w, &b| (w << 8) | u32::from(b));
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for k in ROUND {
        // `last` holds the sixteen words from this round's on.
        let [w, w1, .., w9, _, _, _, _, w14, _] = last;
        let s0 = w1.rotate_right(7) ^ w1.rotate_right(18) ^ (w1 >> 3);
        let s1 = w14.rotate_right(17) ^ w14.rotate_right(19) ^ (w14 >> 10);
        let next = w.wrapping_add(s0).wrapping_add(w9).wrapping_add(s1);
        last.rotate_left(1);
        if let Some(end) = last.last_mut() {
            *end = next;
        }
        let e1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let t1 = h
            .wrapping_add(e1)
            .wrapping_add((e & f) ^ (!e & g))
            .wrapping_add(k)
            .wrapping_add(w);
        let a0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let t2 = a0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
        (h, g, f, e) = (g, f, e, d.wrapping_add(t1));
        (d, c, b, a) = (c, b, a, t1.wrapping_add(t2));
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

/// The SHA-256 of `data`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = START;
    let (blocks, rest) = data.as_chunks::<64>();
    for block in blocks {
        sha256_block(&mut state, block);
    }
    // The last bytes, a one bit, zeros, and the length in bits in the last eight bytes.
    let mut end = rest.to_vec();
    end.push(0x80);
    while end.len() % 64 != 56 {
        end.push(0);
    }
    end.extend_from_slice(&(data.len() as u64).wrapping_mul(8).to_be_bytes());
    for block in end.chunks(64) {
        sha256_block(&mut state, block);
    }
    let mut out = [0; 32];
    for (o, s) in out.chunks_mut(4).zip(state) {
        o.copy_from_slice(&s.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // The check value of the "123456789" of the CRC catalogue, and FIPS 180-4's examples.
    #[test]
    fn the_sums_of_the_published_examples() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc64(b"123456789"), 0x995d_c9bb_df19_39fa);
        let hex = |d: [u8; 32]| {
            let (high, low) = d.split_at(16);
            let half = |b: &[u8]| b.iter().fold(0_u128, |n, &b| (n << 8) | u128::from(b));
            format!("{:032x}{:032x}", half(high), half(low))
        };
        assert_eq!(
            hex(sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}

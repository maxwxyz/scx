// Written for solidcorex. Apache-2.0.
//! The hash a JT file states for what it holds (§11.7): the one Bob Jenkins published in Dr.
//! Dobb's Journal in 1997, whose program `lookup2.c` its author put in the public domain
//! (burtleburtle.net/bob/c/lookup2.c). Written from that program, not from Annex C.
//!
//! The hash is of bytes. A JT file hashes arrays of 32-bit and 16-bit values; here each value
//! counts as its bytes with the least significant first, whatever the file's byte order. For
//! 32-bit values that is `lookup2.c`'s own `hash2`. For 16-bit values, which only the flags of
//! a mesh's faces have, the reference does not say it in words.

const GOLDEN: u32 = 0x9e37_79b9;

fn mix(a: &mut u32, b: &mut u32, c: &mut u32) {
    for [x, y, z] in [[13, 8, 13], [12, 16, 5], [3, 10, 15]] {
        *a = a.wrapping_sub(*b).wrapping_sub(*c) ^ (*c >> x);
        *b = b.wrapping_sub(*c).wrapping_sub(*a) ^ (*a << y);
        *c = c.wrapping_sub(*a).wrapping_sub(*b) ^ (*b >> z);
    }
}

/// The hash of `values`, from the hash of what came before them (0 for nothing).
#[must_use]
pub fn hash32(values: &[u32], seed: u32) -> u32 {
    let (mut a, mut b, mut c) = (GOLDEN, GOLDEN, seed);
    let mut threes = values.chunks_exact(3);
    for three in &mut threes {
        if let [x, y, z] = *three {
            a = a.wrapping_add(x);
            b = b.wrapping_add(y);
            c = c.wrapping_add(z);
            mix(&mut a, &mut b, &mut c);
        }
    }
    c = c.wrapping_add((values.len() as u32) << 2);
    let mut rest = threes.remainder().iter();
    a = a.wrapping_add(rest.next().copied().unwrap_or_default());
    b = b.wrapping_add(rest.next().copied().unwrap_or_default());
    mix(&mut a, &mut b, &mut c);
    c
}

/// The hash of `values` of 16 bits, from the hash of what came before them.
#[must_use]
pub fn hash16(values: &[u16], seed: u32) -> u32 {
    let word = |pair: &[u16]| {
        pair.iter()
            .rev()
            .fold(0_u32, |w, &v| (w << 16) | u32::from(v))
    };
    let (mut a, mut b, mut c) = (GOLDEN, GOLDEN, seed);
    let mut sixes = values.chunks_exact(6);
    for six in &mut sixes {
        let mut words = six.chunks(2).map(word);
        a = a.wrapping_add(words.next().unwrap_or_default());
        b = b.wrapping_add(words.next().unwrap_or_default());
        c = c.wrapping_add(words.next().unwrap_or_default());
        mix(&mut a, &mut b, &mut c);
    }
    c = c.wrapping_add((values.len() as u32) << 1);
    let mut words = sixes.remainder().chunks(2).map(word);
    a = a.wrapping_add(words.next().unwrap_or_default());
    b = b.wrapping_add(words.next().unwrap_or_default());
    // The low byte of the third word is the length's: the bytes left start above it.
    c = c.wrapping_add(words.next().unwrap_or_default() << 8);
    mix(&mut a, &mut b, &mut c);
    c
}

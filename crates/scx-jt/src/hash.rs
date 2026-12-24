// Written for solidcorex. Apache-2.0.
//! The check values stored beside a mesh (§11.7): Bob Jenkins' hash of 32-bit words, as he
//! published it in Dr Dobb's Journal in 1997, whose program `lookup2.c` he gave to the public
//! domain. Written from that, not from Annex C.

/// The golden ratio's bits, the start of two of the three words the hash mixes.
const START: u32 = 0x9e37_79b9;

/// Stir three words so that every bit of each depends on all of them.
const fn mix([mut a, mut b, mut c]: [u32; 3]) -> [u32; 3] {
    // Three rounds of three steps: each word less the two others, then crossed with a shift of
    // the one before it.
    let rounds = [[13, 8, 13], [12, 16, 5], [3, 10, 15]];
    let [r0, r1, r2] = rounds;
    let mut i = 0;
    while i < 3 {
        let [x, y, z] = match i {
            0 => r0,
            1 => r1,
            _ => r2,
        };
        a = a.wrapping_sub(b).wrapping_sub(c) ^ (c >> x);
        b = b.wrapping_sub(c).wrapping_sub(a) ^ (a << y);
        c = c.wrapping_sub(a).wrapping_sub(b) ^ (b >> z);
        i += 1;
    }
    [a, b, c]
}

/// The hash of `words`, going on from the hash `seed` of what stands before them; 0 at the
/// start.
#[must_use]
pub fn words(words: &[u32], seed: u32) -> u32 {
    let mut state = [START, START, seed];
    let (chunks, rest) = words.as_chunks::<3>();
    for chunk in chunks {
        for (s, &w) in state.iter_mut().zip(chunk) {
            *s = s.wrapping_add(w);
        }
        state = mix(state);
    }
    // At most two words are left; the third word of the state takes the count of all
    // the words' bytes.
    for (s, &w) in state.iter_mut().zip(rest) {
        *s = s.wrapping_add(w);
    }
    let [a, b, c] = state;
    let [_, _, hash] = mix([a, b, c.wrapping_add((words.len() as u32) << 2)]);
    hash
}

/// The hash of 16-bit `values`, going on from `seed`.
///
/// The reference names a hash of 16-bit values and leaves open how they make up words. Here
/// each value is a word of its own.
#[must_use]
pub fn halves(values: &[u16], seed: u32) -> u32 {
    let wide: Vec<u32> = values.iter().map(|&v| v.into()).collect();
    words(&wide, seed)
}

#[cfg(test)]
mod tests {
    use super::{halves, words};

    #[test]
    fn the_hash_is_the_published_programs() {
        // What `lookup2.c`'s `hash2` gives for the first n words, compiled and run.
        let all = [1, 2, 3, 0xdead_beef, 5, 6, 0x7fff_ffff];
        let want = [
            0xbd49_d10d,
            0xfa8b_d2a8,
            0x6f9c_b46a,
            0x23a7_138f,
            0x67d4_653d,
            0x42f4_7843,
            0x33be_fd2c,
            0x5d2c_aa0e,
        ];
        for (n, want) in want.into_iter().enumerate() {
            assert_eq!(words(&all[..n], 0), want, "{n} words");
        }
        assert_eq!(words(&all, words(&all[..5], 0)), 0xe4d3_0267);
    }

    #[test]
    fn the_hash_goes_on_from_what_stands_before() {
        let all: Vec<u32> = (0..20).collect();
        for n in 0..all.len() {
            // Every word counts, and so does the number of them.
            let mut other = all[..=n].to_vec();
            other[n] ^= 1 << 31;
            assert_ne!(words(&all[..=n], 0), words(&other, 0));
            assert_ne!(words(&all[..n], 0), words(&all[..=n], 0));
        }
        assert_ne!(words(&[1], words(&[2], 0)), words(&[2], words(&[1], 0)));
        assert_eq!(halves(&[1, 2, 3], 9), words(&[1, 2, 3], 9));
    }
}

// Written for solidcorex. Apache-2.0.
//! The check values stored beside a mesh (§11.7), by the names the writer uses. The hash itself
//! is [`crate::coding::hash`].

use crate::coding::hash::hash32;

/// The hash of `words`, going on from the hash `seed` of what stands before them; 0 at the
/// start.
#[must_use]
pub fn words(words: &[u32], seed: u32) -> u32 {
    hash32(words, seed)
}

/// The hash of 16-bit `values`, going on from `seed`.
///
/// The reference names a hash of 16-bit values and leaves open how they make up words. Here
/// each value is a word of its own. A read takes this or
/// [`hash16`](crate::coding::hash::hash16), which has them two to a word.
#[must_use]
pub fn halves(values: &[u16], seed: u32) -> u32 {
    let wide: Vec<u32> = values.iter().map(|&v| v.into()).collect();
    words(&wide, seed)
}

#[cfg(test)]
mod tests {
    use super::{halves, words};

    #[test]
    fn the_hash_goes_on_from_what_stands_before() {
        // The value the published function gives for no data and a seed of 0.
        assert_eq!(words(&[], 0), 0xbd49_d10d);
        // And for one word: it counts the words' bytes.
        assert_eq!(words(&[1], 0), 0xfa8b_d2a8);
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

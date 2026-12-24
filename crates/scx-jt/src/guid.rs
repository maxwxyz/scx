// Written for solidcorex. Apache-2.0.
//! [`Guid`]: the 16-byte identifier of a segment or an object type.

use core::fmt;

/// A 16-byte identifier: a four-byte word, two two-byte words and eight bytes (§3.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

impl Guid {
    /// The bytes it takes in a file.
    pub const SIZE: usize = 16;
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08x}-{:04x}-{:04x}-", self.0, self.1, self.2)?;
        for (i, b) in self.3.iter().enumerate() {
            if i == 2 {
                f.write_str("-")?;
            }
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

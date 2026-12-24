// Written for solidcorex. Apache-2.0.
//! [`Element`]: a typed object in a segment's data (§4.1.3).
//!
//! The reference says in one place that an element's length counts its object data, and in
//! another that a reader which has read the type identifier skips the length and one byte
//! more, which counts the object's number as well. A length may also count the whole header.
//! So a segment is walked by each [`Counts`] in turn, and the one by which its elements add up to
//! its size is taken: no two can both add up.

use crate::bytes::Bytes;
use crate::error::{JtError, Limit, Refusal};
use crate::guid::Guid;
use crate::limits::Limits;

/// The type that ends a list of elements (Annex A).
pub const END: Guid = Guid(0xffff_ffff, 0xffff, 0xffff, [0xff; 8]);

/// The bytes of an element's header after its length: type, base type and number.
pub(crate) const HEADER: usize = Guid::SIZE + 1 + 4;

/// The most lists of elements in one segment.
const LISTS: usize = 8;

/// What an element's length counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    /// The object's data: what the length's own description says, and what is written.
    Data,
    /// The object's number and data.
    NumberAndData,
    /// The whole header after the length, and the data.
    HeaderAndData,
}

impl Counts {
    const ALL: [Self; 3] = [Self::Data, Self::NumberAndData, Self::HeaderAndData];

    /// The data's size for an element of this `length`.
    fn data(self, length: usize) -> Option<usize> {
        length.checked_sub(match self {
            Self::Data => 0,
            Self::NumberAndData => 4,
            Self::HeaderAndData => HEADER,
        })
    }
}

/// A typed object: its type, its number in the file and its data.
#[derive(Clone, Copy, Debug)]
pub struct Element<'a> {
    /// The object's type (Annex A).
    pub type_id: Guid,
    /// The number of its base type.
    pub base: u8,
    /// The number other objects name it by.
    pub id: i32,
    /// The start of its data.
    pub data: Bytes<'a>,
}

impl<'a> Element<'a> {
    /// The element a segment holds alone, as a shape's does.
    ///
    /// # Errors
    ///
    /// [`Refusal::Elements`] when its length fits the segment by no [`Counts`].
    pub fn only(mut at: Bytes<'a>) -> Result<Self, JtError> {
        let length = usize::try_from(at.i32()?).map_err(|_| Refusal::Elements)?;
        let type_id = at.guid()?;
        let (base, id) = (at.u8()?, at.i32()?);
        let size = at.left();
        if !Counts::ALL.iter().any(|c| c.data(length) == Some(size)) {
            return Err(Refusal::Elements.into());
        }
        Ok(Self {
            type_id,
            base,
            id,
            data: Bytes::new(at.take(size)?, at.order()),
        })
    }

    /// The elements of a segment that holds lists of them, each ended by [`END`], and what
    /// `rest` makes of the bytes after the last list. `rest` gives `None` for bytes it does not
    /// take whole; they are then read as another list.
    ///
    /// # Errors
    ///
    /// [`Refusal::Elements`] when the elements and the rest do not add up to the data by any
    /// [`Counts`]; [`Limit::Elements`] past the limit.
    pub fn lists<T>(
        data: Bytes<'a>,
        limits: &Limits,
        rest: impl Fn(Bytes<'a>) -> Option<T>,
    ) -> Result<(Vec<Self>, T), JtError> {
        let mut limited = false;
        for counts in Counts::ALL {
            // The mark that ends a list has a type; the reference does not say whether the rest
            // of an element's header follows it.
            for mark in [HEADER, Guid::SIZE] {
                match Self::walk(data, limits.elements, counts, mark, &rest) {
                    Ok(done) => return Ok(done),
                    Err(e) => limited |= e == JtError::Exhausted(Limit::Elements),
                }
            }
        }
        Err(if limited {
            Limit::Elements.into()
        } else {
            Refusal::Elements.into()
        })
    }

    /// [`Element::lists`] by one [`Counts`], the mark's header taking `mark` bytes.
    fn walk<T>(
        mut at: Bytes<'a>,
        limit: usize,
        counts: Counts,
        mark: usize,
        rest: &impl Fn(Bytes<'a>) -> Option<T>,
    ) -> Result<(Vec<Self>, T), JtError> {
        let mut out = Vec::new();
        for _ in 0..LISTS {
            loop {
                let length = usize::try_from(at.i32()?).map_err(|_| Refusal::Elements)?;
                let type_id = at.guid()?;
                if type_id == END {
                    at.take(mark - Guid::SIZE)?;
                    break;
                }
                let (base, id) = (at.u8()?, at.i32()?);
                let size = counts.data(length).ok_or(Refusal::Elements)?;
                let data = Bytes::new(at.take(size)?, at.order());
                if out.len() >= limit {
                    return Err(Limit::Elements.into());
                }
                out.push(Self {
                    type_id,
                    base,
                    id,
                    data,
                });
            }
            if let Some(done) = rest(at) {
                return Ok((out, done));
            }
        }
        Err(Refusal::Elements.into())
    }
}

// Written for solidcorex. Apache-2.0.
//! The edition of AP242 a file is written in: which one it is, and what the file says of it.
//!
//! **Which.** With [`EditionChoice::LowestThatFits`], the default, it is the lowest edition that
//! holds everything given to write; nothing is left out for its sake, and where no edition holds
//! it all the write is refused ([`WriteError::NoEdition`]). A named edition
//! ([`EditionChoice::Named`]) is taken as it is, also where a lower one would do; what it does
//! not hold is left out, with what would be wrong without it, and each is listed with its cause
//! in [`Written::omitted`](super::Written::omitted).
//!
//! It is settled before the first instance, since the second states the protocol's year. So
//! whatever came with a later edition is reported to [`Needs::add`] first, with the first edition
//! that holds it, and is written only where [`Taken::holds`] that edition. An edition can also
//! drop an entity (the fourth has no `SEAM_EDGE` any more); none that the writer uses, so the
//! first edition says enough.
//!
//! **What the file says**: the object identifier after the schema's name in `FILE_SCHEMA`, and
//! the year of its `APPLICATION_PROTOCOL_DEFINITION`. The schema's name is the same in every
//! edition. Nothing else of a file depends on the edition.
//!
//! **What edition 1 holds.** Every entity the writer has a form for, with the same attributes in
//! the same order as in editions 2, 3 and 4 (docs/research/100-step-pmi.md, "The editions of
//! AP242"). One value is wider than its long form allows: the validation property of a tolerance
//! or a size is a `PROPERTY_DEFINITION` on that record, and `definition` takes one only from
//! edition 2 on (`characterized_item`). These properties are written in edition 1 as they always
//! were and ask for no other; one of NIST's six edition 1 files (CTC 04) has them too.

use scx_p21::protocol::Ap242Edition;

use super::WriteError;
use crate::pmi::Record;

/// The schema's name, shared by every edition.
const NAME: &str = "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF";

/// Which edition of AP242 a file is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditionChoice {
    /// The lowest that holds everything given to write. Nothing is left out for the edition's
    /// sake: where none holds it all, the write is refused ([`WriteError::NoEdition`]).
    #[default]
    LowestThatFits,
    /// This one, also where a lower one would do. What it does not hold is left out, with what
    /// would be wrong without it (a tolerance without its datum), and listed in
    /// [`Written::omitted`](super::Written::omitted) with the cause.
    Named(Ap242Edition),
}

/// One thing given to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Element {
    /// A record of a part's semantic PMI.
    Pmi {
        /// The part.
        part: usize,
        /// The record in its PMI.
        record: Record,
    },
}

/// Something a file holds that edition 1 of AP242 does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// What it is.
    pub element: Element,
    /// The first edition that holds it.
    pub first: Ap242Edition,
}

/// What is given to write that edition 1 does not hold.
#[derive(Debug, Default)]
pub(super) struct Needs {
    needs: Vec<Need>,
    /// What no edition holds.
    unheld: Vec<Element>,
}

impl Needs {
    /// `element` is given to write, and `first` is the first edition that holds it: `None`
    /// where none of the four does.
    pub fn add(&mut self, element: Element, first: impl Into<Option<Ap242Edition>>) {
        match first.into() {
            Some(Ap242Edition::First) => {}
            Some(first) => self.needs.push(Need { element, first }),
            None => self.unheld.push(element),
        }
    }

    /// The edition the file is written in.
    pub fn take(self, choice: EditionChoice) -> Result<Taken, WriteError> {
        let edition = match choice {
            EditionChoice::Named(edition) => edition,
            EditionChoice::LowestThatFits if !self.unheld.is_empty() => {
                return Err(WriteError::NoEdition {
                    elements: self.unheld,
                });
            }
            EditionChoice::LowestThatFits => {
                let firsts = self.needs.iter().map(|n| n.first);
                firsts.max().unwrap_or(Ap242Edition::First)
            }
        };
        Ok(Taken {
            edition,
            needs: self.needs,
        })
    }
}

/// The edition a file is written in.
#[derive(Debug)]
pub(super) struct Taken {
    pub edition: Ap242Edition,
    needs: Vec<Need>,
}

impl Taken {
    /// Whether the file holds what `first` is the first edition to hold.
    pub fn holds(&self, first: Option<Ap242Edition>) -> bool {
        first.is_some_and(|f| f <= self.edition)
    }

    /// What is in the file that edition 1 does not hold: `left_out` says what is not in it,
    /// though its edition would hold it.
    pub fn needing(self, left_out: impl Fn(Element) -> bool) -> Vec<Need> {
        let mut needs = self.needs;
        needs.retain(|n| n.first <= self.edition && !left_out(n.element));
        needs
    }
}

/// The `FILE_SCHEMA` entry of a file in `edition`: the name and the edition's object
/// identifier, which [`scx_p21::protocol::declared`] reads back.
pub(super) fn schema(edition: Ap242Edition) -> String {
    // The long form's version in ISO/TS 10303-442, not the edition's number.
    let version = match edition {
        Ap242Edition::First => 1,
        Ap242Edition::Second => 3,
        Ap242Edition::Third => 4,
        Ap242Edition::Fourth => 7,
    };
    format!("{NAME} {{ 1 0 10303 442 {version} 1 4 }}")
}

/// The year ISO 10303-242 was published in `edition`: its `application_protocol_year`.
pub(super) const fn year(edition: Ap242Edition) -> i64 {
    match edition {
        Ap242Edition::First => 2014,
        Ap242Edition::Second => 2020,
        Ap242Edition::Third => 2022,
        Ap242Edition::Fourth => 2025,
    }
}

#[cfg(test)]
mod tests;

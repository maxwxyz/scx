// Written for solidcorex. Apache-2.0.
//! Why a document is not read.

use std::fmt;

use scx_brep::{Located, Locus};
use scx_num::error::{ErrorKind, chain};
use scx_xml::{Position, XmlError};

/// What is wrong with an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Malformed {
    /// An element the schema requires is missing in it.
    Missing(&'static str),
    /// An `id` that is no number from 1 to 2^32 - 1.
    Id,
    /// An `id` an earlier element has.
    RepeatedId,
    /// A `QPId` that is no UUID.
    Uuid,
    /// A unit without a name, or with a factor that is no number above 0.
    Unit,
}

impl Malformed {
    /// The stable name of the cause.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing(_) => "qif_missing",
            Self::Id => "qif_id",
            Self::RepeatedId => "qif_repeated_id",
            Self::Uuid => "qif_uuid",
            Self::Unit => "qif_unit",
        }
    }
}

/// Why a document is not read.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ReadError {
    /// It is no XML that can be read, or beyond a limit.
    Xml(XmlError),
    /// Its root is no `QIFDocument` of QIF 3: another format, or another version's namespace.
    NotQif,
    /// It states a version other than 3.
    Version(String),
    /// More elements than [`MAX_ELEMENTS`](super::MAX_ELEMENTS).
    TooManyElements,
    /// An element without which nothing is to be trusted is wrong.
    Malformed {
        /// Where it starts.
        at: Position,
        /// What is wrong.
        what: Malformed,
    },
}

impl ReadError {
    /// The class of the error (01 §5).
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::Xml(XmlError::Unsupported { .. }) | Self::Version(_) => ErrorKind::Unsupported,
            Self::Xml(XmlError::Exhausted { .. }) | Self::TooManyElements => ErrorKind::Exhausted,
            Self::Xml(_) | Self::NotQif | Self::Malformed { .. } => ErrorKind::Refused,
        }
    }

    /// The stable name of the cause.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Xml(e) => e.name(),
            Self::NotQif => "qif_not_qif",
            Self::Version(_) => "qif_version",
            Self::TooManyElements => "qif_too_many_elements",
            Self::Malformed { what, .. } => what.name(),
        }
    }

    /// The error with its causes on one line.
    pub fn one_line(&self) -> impl fmt::Display + '_ {
        chain(self)
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(_) => f.write_str("the document cannot be read as XML"),
            Self::NotQif => f.write_str("the document is not QIF 3"),
            Self::Version(v) => write!(f, "QIF version `{v}` is not read"),
            Self::TooManyElements => f.write_str("the document has too many elements"),
            Self::Malformed { at, what } => {
                write!(f, "line {}, column {}: ", at.line, at.column)?;
                match what {
                    Malformed::Missing(name) => write!(f, "{name} is missing"),
                    Malformed::Id => f.write_str("the id is not a number QIF allows"),
                    Malformed::RepeatedId => f.write_str("the id is used before"),
                    Malformed::Uuid => f.write_str("the QPId is not a UUID"),
                    Malformed::Unit => f.write_str("the unit has no name or a wrong factor"),
                }
            }
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Xml(e) => Some(e),
            _ => None,
        }
    }
}

impl From<XmlError> for ReadError {
    fn from(e: XmlError) -> Self {
        Self::Xml(e)
    }
}

impl Located for ReadError {
    fn loci(&self) -> Vec<Locus> {
        match self {
            Self::Xml(_)
            | Self::NotQif
            | Self::Version(_)
            | Self::TooManyElements
            | Self::Malformed { .. } => Vec::new(),
        }
    }
}

// Written for solidcorex. Apache-2.0.
//! Why a document is not written: one typed cause each.

use std::fmt;

use scx_brep::{Entity, Located, Locus};
use scx_num::error::{ErrorKind, chain};
use scx_step::write::BodyCause;
use scx_xml::WriteError;

/// Why a document is not written.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum QifError {
    /// Nothing to write: no body with a face.
    Nothing,
    /// Text that is no UUID where one belongs.
    Uuid(String),
    /// A time that is no `xs:dateTime`.
    Time(String),
    /// A body that does not write (the STEP writer's causes: the forms are the same).
    Body {
        /// The body's index.
        body: usize,
        /// Why.
        cause: BodyCause,
    },
    /// An identifier for an entity the body does not have.
    NoSuchEntity {
        /// The body's index.
        body: usize,
        /// The entity named.
        at: Entity,
    },
    /// Two identifiers for one entity.
    TwoIdentifiers {
        /// The body's index.
        body: usize,
        /// The entity named twice.
        at: Entity,
    },
    /// More elements than a document has numbers for (`QIFIdType`, 32 bits).
    TooMany,
    /// Text the document cannot hold.
    Text(WriteError),
}

impl QifError {
    /// The class of the error (01 §5).
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Nothing
            | Self::Uuid(_)
            | Self::Time(_)
            | Self::NoSuchEntity { .. }
            | Self::TwoIdentifiers { .. }
            | Self::Text(_) => ErrorKind::Refused,
            Self::Body { cause, .. } => cause.kind(),
            Self::TooMany => ErrorKind::Exhausted,
        }
    }

    /// The stable name of the cause.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Nothing => "qif_nothing",
            Self::Uuid(_) => "qif_uuid",
            Self::Time(_) => "qif_time",
            Self::Body { cause, .. } => cause.name(),
            Self::NoSuchEntity { .. } => "qif_no_such_entity",
            Self::TwoIdentifiers { .. } => "qif_two_identifiers",
            Self::TooMany => "qif_too_many",
            Self::Text(_) => "qif_text",
        }
    }

    /// The error with its causes on one line.
    pub fn one_line(&self) -> impl fmt::Display + '_ {
        chain(self)
    }
}

impl fmt::Display for QifError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => f.write_str("no body with a face to write"),
            Self::Uuid(text) => write!(f, "`{text}` is not a UUID"),
            Self::Time(text) => write!(f, "`{text}` is not a date and time"),
            Self::Body { body, .. } => write!(f, "body {body} does not write"),
            Self::NoSuchEntity { body, at } => {
                write!(f, "body {body} has no {} to identify", at.kind().name())
            }
            Self::TwoIdentifiers { body, at } => {
                write!(
                    f,
                    "a {} of body {body} has two identifiers",
                    at.kind().name()
                )
            }
            Self::TooMany => f.write_str("the document has more elements than QIF can number"),
            Self::Text(_) => f.write_str("the document cannot hold a text"),
        }
    }
}

impl std::error::Error for QifError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Body { cause, .. } => Some(cause),
            Self::Text(e) => Some(e),
            _ => None,
        }
    }
}

impl From<WriteError> for QifError {
    fn from(e: WriteError) -> Self {
        Self::Text(e)
    }
}

impl Located for QifError {
    fn loci(&self) -> Vec<Locus> {
        match self {
            Self::Body { cause, .. } => cause.loci(),
            Self::NoSuchEntity { .. }
            | Self::TwoIdentifiers { .. }
            | Self::Nothing
            | Self::Uuid(_)
            | Self::Time(_)
            | Self::TooMany
            | Self::Text(_) => Vec::new(),
        }
    }
}

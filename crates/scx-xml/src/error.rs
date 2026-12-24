// Written for solidcorex. Apache-2.0.
//! Why a document could not be read ([`XmlError`]) or written ([`WriteError`]).
//!
//! `Display` strings are for people; the variants are the interface. [`XmlError`] prints
//! where, and its `source()` is the cause; [`XmlError::one_line`] prints both.

use core::fmt;

/// A place in a document. Lines end as §2.11 says: at a line feed, a carriage return, or the two
/// together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The line, counted from 1.
    pub line: usize,
    /// The column in characters, counted from 1. A byte order mark is not counted.
    pub column: usize,
}

impl Position {
    /// The first character of a document.
    pub const START: Self = Self { line: 1, column: 1 };
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// Why a document could not be read, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum XmlError {
    /// The document is not well-formed, or breaks a namespace constraint.
    Refused {
        /// Where.
        at: Position,
        /// What is wrong.
        cause: Refusal,
    },
    /// The document may be well-formed, but uses something this crate does not read.
    Unsupported {
        /// Where.
        at: Position,
        /// What it uses.
        cause: Unsupported,
    },
    /// The document is beyond one of the caller's [`Limits`](crate::Limits).
    Exhausted {
        /// Where the limit was passed.
        at: Position,
        /// The limit.
        cause: Limit,
    },
}

impl XmlError {
    /// Where the document is at fault.
    #[must_use]
    pub const fn position(&self) -> Position {
        match self {
            Self::Refused { at, .. }
            | Self::Unsupported { at, .. }
            | Self::Exhausted { at, .. } => *at,
        }
    }

    /// The stable name of the cause, unique in the crate.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Refused { cause, .. } => cause.name(),
            Self::Unsupported { cause, .. } => cause.name(),
            Self::Exhausted { cause, .. } => cause.name(),
        }
    }

    /// The error on one line: "XML input refused: line 2, column 5: the document ends too early".
    #[must_use]
    pub fn one_line(&self) -> impl fmt::Display + '_ {
        OneLine(self)
    }
}

/// [`XmlError::one_line`].
struct OneLine<'a>(&'a XmlError);

impl fmt::Display for OneLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            XmlError::Refused { at, cause } => write!(f, "XML input refused: {at}: {cause}"),
            XmlError::Unsupported { at, cause } => {
                write!(f, "XML input not supported: {at}: {cause}")
            }
            XmlError::Exhausted { at, cause } => {
                write!(f, "XML input beyond a limit: {at}: {cause}")
            }
        }
    }
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "XML at {}", self.position())
    }
}

impl std::error::Error for XmlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Refused { cause, .. } => cause,
            Self::Unsupported { cause, .. } => cause,
            Self::Exhausted { cause, .. } => cause,
        })
    }
}

/// An encoding this crate reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8.
    Utf8,
    /// UTF-16, in either byte order.
    Utf16,
}

impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Utf8 => "UTF-8",
            Self::Utf16 => "UTF-16",
        })
    }
}

/// How a document breaks XML 1.0 or Namespaces in XML 1.0.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The bytes are not valid in the encoding they are in.
    InvalidBytes(Encoding),
    /// The declaration names one encoding and the bytes are in another (§4.3.3), or one byte
    /// order of UTF-16 and they are in the other.
    EncodingMismatch {
        /// The name declared.
        declared: String,
        /// What the bytes are in.
        found: Encoding,
    },
    /// The document ends inside its root element or inside markup.
    UnexpectedEnd,
    /// The document has no root element.
    NoRoot,
    /// Text or a second element outside the root element.
    OutsideRoot,
    /// Something else stands where the grammar wants this.
    Expected(&'static str),
    /// Not a name, or not one with at most one colon between two names (NS §4).
    InvalidName,
    /// A character no document may hold (§2.2), written out or as a reference.
    InvalidCharacter(char),
    /// A character reference that is no number of a character (§4.1).
    InvalidReference,
    /// A reference to an entity that is not one of the five predefined ones (§4.6).
    UndeclaredEntity(String),
    /// `]]>` in text (§2.4).
    SectionEndInText,
    /// `--` in a comment (§2.5).
    HyphensInComment,
    /// `<` in an attribute's value (§3.1).
    LessThanInValue,
    /// A processing instruction called `xml` (§2.6), or an XML declaration that is not at the
    /// very start.
    ReservedTarget,
    /// An end tag that does not name the element it would close.
    MismatchedEnd {
        /// The open element, as its start tag writes it.
        open: String,
        /// The name in the end tag.
        found: String,
    },
    /// An attribute or namespace declaration given twice in a tag, by its name or by its
    /// namespace and local name (NS §6.3).
    DuplicateAttribute(String),
    /// A prefix no declaration in scope binds.
    UndeclaredPrefix(String),
    /// A declaration that binds `xml` or `xmlns`, or binds their namespaces (NS §3).
    ReservedNamespace,
    /// A prefix bound to the empty name (NS §5).
    EmptyNamespace(String),
}

impl Refusal {
    /// The cause's stable name, unique in the crate.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::InvalidBytes(_) => "invalid_bytes",
            Self::EncodingMismatch { .. } => "encoding_mismatch",
            Self::UnexpectedEnd => "unexpected_end",
            Self::NoRoot => "no_root",
            Self::OutsideRoot => "outside_root",
            Self::Expected(_) => "expected",
            Self::InvalidName => "invalid_name",
            Self::InvalidCharacter(_) => "invalid_character",
            Self::InvalidReference => "invalid_reference",
            Self::UndeclaredEntity(_) => "undeclared_entity",
            Self::SectionEndInText => "section_end_in_text",
            Self::HyphensInComment => "hyphens_in_comment",
            Self::LessThanInValue => "less_than_in_value",
            Self::ReservedTarget => "reserved_target",
            Self::MismatchedEnd { .. } => "mismatched_end",
            Self::DuplicateAttribute(_) => "duplicate_attribute",
            Self::UndeclaredPrefix(_) => "undeclared_prefix",
            Self::ReservedNamespace => "reserved_namespace",
            Self::EmptyNamespace(_) => "empty_namespace",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBytes(e) => write!(f, "the bytes are not valid {e}"),
            // Of the names of UTF-16 only one that gives a byte order can be at odds with it.
            Self::EncodingMismatch {
                declared,
                found: Encoding::Utf16,
            } if !declared.eq_ignore_ascii_case("UTF-8") => write!(
                f,
                "the document declares {declared} but is in the other byte order"
            ),
            Self::EncodingMismatch { declared, found } => {
                write!(f, "the document declares {declared} but is in {found}")
            }
            Self::UnexpectedEnd => f.write_str("the document ends too early"),
            Self::NoRoot => f.write_str("the document has no root element"),
            Self::OutsideRoot => f.write_str("content outside the root element"),
            Self::Expected(what) => write!(f, "expected {what}"),
            Self::InvalidName => f.write_str("not a valid name"),
            Self::InvalidCharacter(c) => {
                write!(f, "the character U+{:04X} is not allowed", u32::from(*c))
            }
            Self::InvalidReference => f.write_str("not a valid character reference"),
            Self::UndeclaredEntity(name) => write!(f, "the entity {name} is not declared"),
            Self::SectionEndInText => f.write_str("]]> in text"),
            Self::HyphensInComment => f.write_str("-- in a comment"),
            Self::LessThanInValue => f.write_str("< in an attribute's value"),
            Self::ReservedTarget => f.write_str("a processing instruction may not be called xml"),
            Self::MismatchedEnd { open, found } => {
                write!(f, "the end tag {found} does not close the element {open}")
            }
            Self::DuplicateAttribute(name) => write!(f, "the attribute {name} is given twice"),
            Self::UndeclaredPrefix(prefix) => write!(f, "the prefix {prefix} is not declared"),
            Self::ReservedNamespace => {
                f.write_str("the prefixes xml and xmlns and their namespaces are reserved")
            }
            Self::EmptyNamespace(prefix) => {
                write!(f, "the prefix {prefix} is bound to an empty name")
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// What a document uses that this crate does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsupported {
    /// A document type declaration, `<!DOCTYPE`: it could declare entities that grow without
    /// bound or name other files.
    DocumentType,
    /// An encoding other than UTF-8 and UTF-16.
    Encoding(String),
}

impl Unsupported {
    /// The cause's stable name, unique in the crate.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::DocumentType => "document_type",
            Self::Encoding(_) => "encoding",
        }
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocumentType => f.write_str("a document type declaration is not read"),
            Self::Encoding(name) => write!(f, "the encoding {name} is not read"),
        }
    }
}

impl std::error::Error for Unsupported {}

/// The limit a document is beyond, with its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// Elements nested deeper than [`Limits::depth`](crate::Limits::depth).
    Depth(usize),
    /// An element with more than [`Limits::attributes`](crate::Limits::attributes).
    Attributes(usize),
    /// A name longer than [`Limits::name`](crate::Limits::name).
    NameLength(usize),
    /// More nodes than [`Limits::nodes`](crate::Limits::nodes).
    Nodes(usize),
}

impl Limit {
    /// The cause's stable name, unique in the crate.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Depth(_) => "depth",
            Self::Attributes(_) => "attributes",
            Self::NameLength(_) => "name_length",
            Self::Nodes(_) => "nodes",
        }
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depth(n) => write!(f, "elements nested more than {n} deep"),
            Self::Attributes(n) => write!(f, "more than {n} attributes on an element"),
            Self::NameLength(n) => write!(f, "a name longer than {n} bytes"),
            Self::Nodes(n) => write!(f, "more than {n} nodes"),
        }
    }
}

impl std::error::Error for Limit {}

/// Why a [`Writer`](crate::Writer) call was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteError {
    /// Not a name XML can write there.
    InvalidName(String),
    /// A character no document may hold (§2.2), not even as a reference.
    InvalidCharacter(char),
    /// An attribute or namespace declaration given twice on the open start tag.
    DuplicateAttribute(String),
    /// A prefix no declaration in scope binds.
    UndeclaredPrefix(String),
    /// A declaration that binds `xml` or `xmlns`, or binds their namespaces (NS §3).
    ReservedNamespace,
    /// A prefix bound to the empty name (NS §5).
    EmptyNamespace(String),
    /// An attribute or namespace declaration with no start tag open to hold it.
    NoStartTag,
    /// Text, a second root element or an end tag with no element open.
    OutsideRoot,
    /// The document is finished with this many elements still open.
    Unclosed(usize),
    /// The document is finished without a root element.
    NoRoot,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => write!(f, "{name} is not a valid XML name"),
            Self::InvalidCharacter(c) => {
                write!(f, "XML cannot hold the character U+{:04X}", u32::from(*c))
            }
            Self::DuplicateAttribute(name) => write!(f, "the attribute {name} is given twice"),
            Self::UndeclaredPrefix(prefix) => write!(f, "the prefix {prefix} is not declared"),
            Self::ReservedNamespace => {
                f.write_str("the prefixes xml and xmlns and their namespaces are reserved")
            }
            Self::EmptyNamespace(prefix) => {
                write!(f, "the prefix {prefix} is bound to an empty name")
            }
            Self::NoStartTag => f.write_str("no start tag is open for an attribute"),
            Self::OutsideRoot => f.write_str("content outside the root element"),
            Self::Unclosed(n) => write!(f, "{n} elements are still open"),
            Self::NoRoot => f.write_str("the document has no root element"),
        }
    }
}

impl std::error::Error for WriteError {}

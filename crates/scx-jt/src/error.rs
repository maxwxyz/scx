// Written for solidcorex. Apache-2.0.
//! The crate's one error type, [`JtError`], its typed causes, and the [`Finding`]s of a read
//! that succeeded.

use core::fmt;

use scx_num::error::ErrorKind;

use crate::coding::{CodingError, Unread};
use crate::guid::Guid;

/// Why a file could not be read or written.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum JtError {
    /// The input is not valid.
    Refused(Refusal),
    /// The input is beyond one of the caller's [`Limits`](crate::Limits).
    Exhausted(Limit),
    /// Valid input this crate does not read.
    Unsupported(Unsupported),
}

/// Why an input is not valid. Offsets are bytes from the start of the data being read: the
/// file, or one segment's unpacked data.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Refusal {
    /// The file does not start with a JT version text.
    NotJt,
    /// The five characters that end the version text were changed, as a transfer in text mode
    /// does.
    TextTransfer,
    /// The byte order is neither 0 nor 1.
    ByteOrder(u8),
    /// The data ends inside a value.
    CutOff {
        /// Where the value starts.
        at: usize,
        /// The bytes it needs.
        need: usize,
        /// The bytes there are.
        left: usize,
    },
    /// A count is negative or more than the bytes left can hold.
    Count {
        /// Where the count stands.
        at: usize,
        /// The count.
        count: i64,
    },
    /// The contents lie outside the file.
    ContentsOutside {
        /// Their offset.
        offset: u64,
        /// The file's size.
        size: usize,
    },
    /// A segment lies outside the file.
    SegmentOutside {
        /// The segment.
        id: Guid,
        /// Its offset.
        offset: u64,
        /// Its length.
        length: u32,
        /// The file's size.
        size: usize,
    },
    /// The contents name one segment and its own header another.
    SegmentHeader {
        /// The segment as the contents name it.
        listed: Guid,
        /// The segment as its header names it.
        found: Guid,
    },
    /// The contents list a segment twice.
    SegmentTwice(Guid),
    /// The contents list no such segment.
    NoSegment(Guid),
    /// The file has no scene graph segment.
    NoSceneGraph,
    /// A segment's compression fields contradict each other or its length.
    Compression {
        /// The compression flag.
        flag: u32,
        /// The compression algorithm.
        algorithm: u8,
    },
    /// A segment's elements do not add up to its length.
    Elements,
    /// Packed data cannot be unpacked.
    Coding(CodingError),
    /// Values of a mesh do not have the hash the file states for them.
    Hash(Checked),
    /// The arrays of a mesh do not have the lengths they give each other.
    MeshCounts,
    /// A point, normal or colour of a mesh is not finite.
    NotFinite,
    /// An object of the scene graph cannot be read.
    Object {
        /// Its number.
        id: i32,
        /// Why.
        source: Box<JtError>,
    },
    /// Two objects have one number.
    ObjectTwice,
    /// The scene graph has no object of a number another object names.
    NoObject,
    /// The scene graph's first object is no node.
    NoRoot,
    /// A node holds itself.
    Cycle,
    /// A placement that is not finite, flattens space or is a projection.
    Transform,
    /// A property's value is of a type the format does not have.
    PropertyType,
}

/// Which of the caller's limits ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// [`Limits::segments`](crate::Limits::segments).
    Segments,
    /// [`Limits::unpacked`](crate::Limits::unpacked).
    Unpacked,
    /// [`Limits::elements`](crate::Limits::elements).
    Elements,
    /// [`Limits::depth`](crate::Limits::depth).
    Depth,
    /// [`Limits::visits`](crate::Limits::visits).
    Visits,
    /// [`Limits::mesh`](crate::Limits::mesh).
    Mesh,
    /// Eight packets inside one another, the format's own limit.
    Packets,
    /// The machine has not the memory.
    Memory,
}

/// Valid input this crate does not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsupported {
    /// A major version other than 10.
    Version {
        /// The major version.
        major: u32,
        /// The minor version.
        minor: u32,
    },
    /// Data packed by more than LZMA2.
    Packed(Unread),
    /// A shape that holds no triangles or polygons, by the type of its data: lines, points,
    /// primitives or nothing.
    ShapeData(Guid),
    /// The connections of a mesh do not come out. The reference describes their coding only in
    /// part (`docs/research/113-jt.md`): the file is damaged, or its writer coded them by rules
    /// this crate has guessed differently.
    Topology(TopologyFault),
}

/// What a read that succeeded noticed.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Finding {
    /// A minor version older than 10.5 or newer than 10.6: the reference describes 10.6 and
    /// what changed since 10.5.
    OtherVersion {
        /// The major version.
        major: u32,
        /// The minor version.
        minor: u32,
    },
    /// The contents and the segment's own header disagree on its type or length; the contents
    /// are taken.
    SegmentDiffers(Guid),
    /// Objects of the scene graph of a type this crate does not read, such as textures and
    /// lights.
    ObjectsNotRead {
        /// Their type.
        type_id: Guid,
        /// How many there are.
        count: usize,
    },
    /// An object of the scene graph that another names was left out, or what it names was.
    LeftOut {
        /// Its number.
        id: i32,
        /// Why.
        cause: JtError,
    },
    /// A component with shapes for which the file names no unit: its lengths are as the file
    /// gives them. The number is its place in [`Structure::components`](crate::Structure).
    NoUnit(usize),
    /// A unit's name that is none of the format's.
    UnknownUnit(String),
    /// Most of a mesh's normals point away from the outer side of their triangles: the file's
    /// are odd, or this crate has the signs of packed normals wrong.
    NormalsAgainst,
    /// The colours of a mesh are as the file gives them and do not have their stated hash. The
    /// reference's own formula for that hash reads past its data.
    ColourHash,
    /// Texture coordinates, flags or other data at a mesh's points were not read.
    PointData,
}

impl JtError {
    /// The class of the error (docs/01-architecture.md §5.1).
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::Refused(_) => ErrorKind::Refused,
            Self::Exhausted(_) => ErrorKind::Exhausted,
            Self::Unsupported(_) => ErrorKind::Unsupported,
        }
    }
}

impl From<Refusal> for JtError {
    fn from(r: Refusal) -> Self {
        Self::Refused(r)
    }
}

impl From<Limit> for JtError {
    fn from(l: Limit) -> Self {
        Self::Exhausted(l)
    }
}

impl From<Unsupported> for JtError {
    fn from(u: Unsupported) -> Self {
        Self::Unsupported(u)
    }
}

impl From<CodingError> for JtError {
    fn from(e: CodingError) -> Self {
        match e {
            CodingError::Unread(u) => Unsupported::Packed(u).into(),
            CodingError::TooLarge => Limit::Mesh.into(),
            CodingError::TooDeep => Limit::Packets.into(),
            CodingError::Memory => Limit::Memory.into(),
            e @ (CodingError::CutOff | CodingError::Damaged(_)) => Refusal::Coding(e).into(),
        }
    }
}

impl From<TopologyFault> for JtError {
    fn from(f: TopologyFault) -> Self {
        Unsupported::Topology(f).into()
    }
}

impl core::error::Error for JtError {}

impl fmt::Display for JtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(r) => write!(f, "JT input refused: {r}"),
            Self::Exhausted(l) => write!(f, "JT input beyond a limit: {l}"),
            Self::Unsupported(u) => write!(f, "JT input not supported: {u}"),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotJt => f.write_str("the file does not start with a JT version text"),
            Self::TextTransfer => {
                f.write_str("the version text's end was changed, as by a transfer in text mode")
            }
            Self::ByteOrder(b) => write!(f, "byte order {b} is neither 0 nor 1"),
            Self::CutOff { at, need, left } => {
                write!(
                    f,
                    "a value at byte {at} needs {need} bytes and {left} are left"
                )
            }
            Self::Count { at, count } => {
                write!(
                    f,
                    "the count {count} at byte {at} does not fit the bytes left"
                )
            }
            Self::ContentsOutside { offset, size } => {
                write!(
                    f,
                    "the contents at byte {offset} lie outside the file of {size} bytes"
                )
            }
            Self::SegmentOutside {
                id,
                offset,
                length,
                size,
            } => write!(
                f,
                "segment {id}, {length} bytes at byte {offset}, lies outside the file of {size} bytes"
            ),
            Self::SegmentHeader { listed, found } => {
                write!(
                    f,
                    "the contents name segment {listed} and its header {found}"
                )
            }
            Self::SegmentTwice(id) => write!(f, "the contents list segment {id} twice"),
            Self::NoSegment(id) => write!(f, "the contents list no segment {id}"),
            Self::NoSceneGraph => f.write_str("the file has no scene graph segment"),
            Self::Compression { flag, algorithm } => {
                write!(
                    f,
                    "compression flag {flag} with algorithm {algorithm} is not valid"
                )
            }
            Self::Elements => f.write_str("a segment's elements do not add up to its length"),
            Self::Coding(e) => fmt::Display::fmt(e, f),
            Self::Hash(what) => write!(f, "{what} do not have their stated hash"),
            Self::MeshCounts => f.write_str("the arrays of a mesh differ in length"),
            Self::NotFinite => f.write_str("a mesh has a number that is not finite"),
            Self::Object { id, source } => write!(f, "object {id}: {source}"),
            Self::ObjectTwice => f.write_str("another object has this number"),
            Self::NoObject => f.write_str("there is no object of this number"),
            Self::NoRoot => f.write_str("the scene graph's first object is no node"),
            Self::Cycle => f.write_str("the node holds itself"),
            Self::Transform => f.write_str("a placement is not a regular affine map"),
            Self::PropertyType => f.write_str("a property's value has an unknown type"),
        }
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Segments => "segments",
            Self::Unpacked => "unpacked size of a segment",
            Self::Elements => "elements of the scene graph",
            Self::Depth => "depth of the scene graph",
            Self::Visits => "visits to the scene graph",
            Self::Mesh => "points or triangles of a shape",
            Self::Packets => "packets inside one another",
            Self::Memory => "memory",
        })
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version { major, minor } => write!(f, "version {major}.{minor}"),
            Self::Packed(what) => fmt::Display::fmt(what, f),
            Self::ShapeData(kind) => write!(f, "a shape of type {kind}, which has no triangles"),
            Self::Topology(fault) => write!(
                f,
                "the connections of a mesh, damaged or coded by other rules: {fault}"
            ),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherVersion { major, minor } => {
                write!(f, "version {major}.{minor} was read as version 10.6")
            }
            Self::SegmentDiffers(id) => write!(
                f,
                "the contents and the header of segment {id} differ in type or length"
            ),
            Self::ObjectsNotRead { type_id, count } => {
                write!(f, "{count} objects of type {type_id} were not read")
            }
            Self::LeftOut { id, cause } => write!(f, "object {id} was left out: {cause}"),
            Self::NoUnit(component) => {
                write!(f, "the file names no unit for component {component}")
            }
            Self::UnknownUnit(name) => write!(f, "\"{name}\" is no unit of the format"),
            Self::NormalsAgainst => {
                f.write_str("most normals of the mesh point away from its triangles' outer side")
            }
            Self::ColourHash => f.write_str("the mesh's colours do not have their stated hash"),
            Self::PointData => {
                f.write_str("texture coordinates, flags or other data at the points were not read")
            }
        }
    }
}

/// Which values of a mesh a hash is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Checked {
    /// The points.
    Points,
    /// The normals.
    Normals,
    /// The colours.
    Colours,
}

/// Why the connections of a mesh do not come out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TopologyFault {
    /// The arrays do not have their stated hash.
    Hash,
    /// An array ends too early or is not used up.
    Symbols,
    /// Two ways round a point, or round a polygon, disagree.
    Rings,
    /// A point met again names one that is not open there.
    Split,
    /// A mask has bits past its point's degree, or a drawn polygon no record.
    Masks,
}

impl fmt::Display for Checked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Points => "a mesh's points",
            Self::Normals => "a mesh's normals",
            Self::Colours => "a mesh's colours",
        })
    }
}

impl fmt::Display for TopologyFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Hash => "they do not have their stated hash",
            Self::Symbols => "an array of them is too short or too long",
            Self::Rings => "two ways round a point or polygon disagree",
            Self::Split => "a point met again is not open there",
            Self::Masks => "the records at a point do not fit its polygons",
        })
    }
}

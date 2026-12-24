// Written for solidcorex. Apache-2.0.
//! [`File`]: a file's header, its contents and its segments (§4.1).

use std::borrow::Cow;
use std::collections::HashMap;

use scx_num::hash::FixedState;

use crate::bytes::{ByteOrder, Bytes};
use crate::error::{Finding, JtError, Limit, Refusal, Unsupported};
use crate::guid::Guid;
use crate::limits::Limits;
use crate::packed;

/// The length of the version text.
pub(crate) const VERSION_TEXT: usize = 80;
/// The characters the version text ends in, which a transfer in text mode changes.
pub(crate) const VERSION_END: &[u8; 5] = b" \n\r\n ";
/// The bytes an entry of the contents takes.
pub(crate) const ENTRY_SIZE: usize = Guid::SIZE + 8 + 4 + 4;
/// The bytes a segment's own header takes.
pub(crate) const SEGMENT_HEADER: usize = Guid::SIZE + 4 + 4;
/// The compression flag, and the algorithm, of a segment packed with LZMA2.
const PACKED: u32 = 3;

/// A file's version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// The major version: 10.
    pub major: u32,
    /// The minor version.
    pub minor: u32,
}

impl Version {
    /// The major and minor version a version text starts with.
    fn read(text: &[u8]) -> Option<Self> {
        let text = text.strip_prefix(b"Version ")?;
        let end = text.iter().position(|c| !matches!(c, b'0'..=b'9' | b'.'))?;
        let (major, minor) = core::str::from_utf8(text.get(..end)?)
            .ok()?
            .split_once('.')?;
        Some(Self {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
        })
    }
}

/// What a segment holds (§4.1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SegmentKind {
    /// Type 1: the scene graph.
    SceneGraph,
    /// Type 2: an exact shape in JT's own old form.
    JtBrep,
    /// Type 3: PMI in its old form.
    Pmi,
    /// Type 4: properties or PMI.
    MetaData,
    /// Types 6 to 16: a shape. The level of detail, 0 the finest, is `None` for type 6.
    Shape(Option<u8>),
    /// Type 17: an exact shape as XT data.
    XtBrep,
    /// Type 18: exact curves.
    Wireframe,
    /// Type 20: a nearly exact shape.
    Ulp,
    /// Type 23: a light form of an exact shape's topology.
    Stt,
    /// Type 24: the analytic surfaces of a part.
    Lwpa,
    /// Type 30: the exact shapes of several parts as XT data.
    MultiXtBrep,
    /// Type 31: who wrote the file, as text.
    Info,
    /// Type 33: an exact shape as STEP, which the reference names and does not describe.
    StepBrep,
    /// A type the reference does not name.
    Other(u32),
}

impl SegmentKind {
    /// The kind of a segment type's number.
    #[must_use]
    pub const fn from_code(code: u32) -> Self {
        match code {
            1 => Self::SceneGraph,
            2 => Self::JtBrep,
            3 => Self::Pmi,
            4 => Self::MetaData,
            6 => Self::Shape(None),
            7..=16 => Self::Shape(Some((code - 7) as u8)),
            17 => Self::XtBrep,
            18 => Self::Wireframe,
            20 => Self::Ulp,
            23 => Self::Stt,
            24 => Self::Lwpa,
            30 => Self::MultiXtBrep,
            31 => Self::Info,
            33 => Self::StepBrep,
            other => Self::Other(other),
        }
    }

    /// The segment type's number. A level of detail past 9 is 9's.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::SceneGraph => 1,
            Self::JtBrep => 2,
            Self::Pmi => 3,
            Self::MetaData => 4,
            Self::Shape(None) => 6,
            Self::Shape(Some(level)) => 7 + if level < 9 { level as u32 } else { 9 },
            Self::XtBrep => 17,
            Self::Wireframe => 18,
            Self::Ulp => 20,
            Self::Stt => 23,
            Self::Lwpa => 24,
            Self::MultiXtBrep => 30,
            Self::Info => 31,
            Self::StepBrep => 33,
            Self::Other(code) => code,
        }
    }

    /// A short name for people.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SceneGraph => "scene graph",
            Self::JtBrep => "exact shape in the old JT form",
            Self::Pmi => "PMI in the old form",
            Self::MetaData => "properties or PMI",
            Self::Shape(_) => "shape",
            Self::XtBrep => "exact shape (XT)",
            Self::Wireframe => "wireframe",
            Self::Ulp => "nearly exact shape (ULP)",
            Self::Stt => "smart topology table (STT)",
            Self::Lwpa => "analytic surfaces (LWPA)",
            Self::MultiXtBrep => "exact shapes of several parts (XT)",
            Self::Info => "authoring information",
            Self::StepBrep => "exact shape (STEP)",
            Self::Other(_) => "unknown",
        }
    }

    /// Whether a segment of this kind starts with the three compression fields.
    #[must_use]
    pub const fn can_be_packed(self) -> bool {
        !matches!(self, Self::Shape(_) | Self::Other(_))
    }
}

/// One line of a file's contents: a segment and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The segment's identifier.
    pub id: Guid,
    /// What it holds.
    pub kind: SegmentKind,
    /// Its first byte.
    pub offset: usize,
    /// Its length in bytes, its header included.
    pub length: usize,
}

/// One segment's data, unpacked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    /// The segment's identifier.
    pub id: Guid,
    /// What it holds.
    pub kind: SegmentKind,
    /// The bytes after the segment's header and its compression fields.
    pub data: Cow<'a, [u8]>,
    /// The order the data's values are in.
    pub order: ByteOrder,
}

impl Segment<'_> {
    /// The start of the segment's data.
    #[must_use]
    pub fn bytes(&self) -> Bytes<'_> {
        Bytes::new(&self.data, self.order)
    }
}

/// An open file: its header and contents, checked against its size.
#[derive(Clone, Debug)]
pub struct File<'a> {
    bytes: &'a [u8],
    /// The version.
    pub version: Version,
    /// The byte order of every value in it.
    pub order: ByteOrder,
    /// The scene graph segment the header names; `None` where the header says it names none.
    pub scene_graph: Option<Guid>,
    /// The segments, in the contents' order.
    pub contents: Vec<Entry>,
    /// What opening it noticed.
    pub findings: Vec<Finding>,
    /// Each segment's place in `contents`.
    index: HashMap<Guid, usize, FixedState>,
}

impl<'a> File<'a> {
    /// Read a file's header and contents.
    ///
    /// # Errors
    ///
    /// [`Unsupported::Version`] for a major version other than 10; [`Limit::Segments`] past the
    /// limit; a [`Refusal`] for a file that is no JT file, was changed by a transfer in text
    /// mode, is cut off, or whose contents or segments lie outside it.
    pub fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, JtError> {
        let text = bytes.get(..VERSION_TEXT).unwrap_or(bytes);
        let version = Version::read(text).ok_or(Refusal::NotJt)?;
        let mut findings = Vec::new();
        let Version { major, minor } = version;
        if major != 10 {
            return Err(Unsupported::Version { major, minor }.into());
        }
        if !matches!(minor, 5 | 6) {
            findings.push(Finding::OtherVersion { major, minor });
        }
        let mut order = Bytes::new(bytes, ByteOrder::Little);
        if !order.take(VERSION_TEXT)?.ends_with(VERSION_END) {
            return Err(Refusal::TextTransfer.into());
        }
        let order = match order.u8()? {
            0 => ByteOrder::Little,
            1 => ByteOrder::Big,
            other => return Err(Refusal::ByteOrder(other).into()),
        };
        let mut at = Bytes::new(bytes, order);
        at.take(VERSION_TEXT + 1)?;
        let names_scene_graph = at.i32()? == 0;
        let offset = at.u64()?;
        let id = at.guid()?;
        let scene_graph = names_scene_graph.then_some(id);

        let outside = Refusal::ContentsOutside {
            offset,
            size: bytes.len(),
        };
        let mut at = usize::try_from(offset)
            .ok()
            .and_then(|o| bytes.get(o..))
            .filter(|rest| rest.len() >= 4)
            .map(|rest| Bytes::new(rest, order))
            .ok_or_else(|| outside.clone())?;
        let count = at.count(ENTRY_SIZE).map_err(|_| outside)?;
        if count > limits.segments {
            return Err(Limit::Segments.into());
        }
        let mut index = HashMap::default();
        let contents = at.many(count, ENTRY_SIZE, |at| {
            let entry = Self::entry(bytes, at, &mut findings)?;
            let next = index.len();
            if index.insert(entry.id, next).is_some() {
                return Err(Refusal::SegmentTwice(entry.id).into());
            }
            Ok(entry)
        })?;
        Ok(Self {
            bytes,
            version,
            order,
            scene_graph,
            contents,
            findings,
            index,
        })
    }

    /// Read one line of the contents and check it against the file and the segment's header.
    fn entry(
        bytes: &[u8],
        at: &mut Bytes<'_>,
        findings: &mut Vec<Finding>,
    ) -> Result<Entry, JtError> {
        let id = at.guid()?;
        let offset = at.u64()?;
        let length = at.u32()?;
        let code = at.u32()? >> 24;
        let outside = || Refusal::SegmentOutside {
            id,
            offset,
            length,
            size: bytes.len(),
        };
        let start = usize::try_from(offset).map_err(|_| outside())?;
        let size = usize::try_from(length).map_err(|_| outside())?;
        let raw = start
            .checked_add(size)
            .and_then(|end| bytes.get(start..end))
            .filter(|raw| raw.len() >= SEGMENT_HEADER)
            .ok_or_else(outside)?;
        let mut header = Bytes::new(raw, at.order());
        let found = header.guid()?;
        if found != id {
            return Err(Refusal::SegmentHeader { listed: id, found }.into());
        }
        if header.u32()? != code || header.u32()? != length {
            findings.push(Finding::SegmentDiffers(id));
        }
        Ok(Entry {
            id,
            kind: SegmentKind::from_code(code),
            offset: start,
            length: size,
        })
    }

    /// The line of the contents for a segment.
    ///
    /// # Errors
    ///
    /// [`Refusal::NoSegment`] when the contents list no such segment.
    pub fn entry_of(&self, id: Guid) -> Result<&Entry, JtError> {
        self.index
            .get(&id)
            .and_then(|&i| self.contents.get(i))
            .ok_or_else(|| Refusal::NoSegment(id).into())
    }

    /// One segment's data, unpacked where it was packed.
    ///
    /// # Errors
    ///
    /// [`Refusal::NoSegment`] when the contents list no such segment;
    /// [`Refusal::Compression`] when its compression fields contradict each other or its length;
    /// what [`packed::unpack`] refuses.
    pub fn segment(&self, id: Guid, limits: &Limits) -> Result<Segment<'a>, JtError> {
        let Entry {
            kind,
            offset,
            length,
            ..
        } = *self.entry_of(id)?;
        // `open` checked the range; a miss here reads as an empty segment, which is cut off.
        let raw = self
            .bytes
            .get(offset..offset.saturating_add(length))
            .unwrap_or_default();
        let mut at = Bytes::new(raw, self.order);
        at.take(SEGMENT_HEADER)?;
        let data = if kind.can_be_packed() {
            let flag = at.u32()?;
            let size = at.i32()?;
            let algorithm = at.u8()?;
            let refused = Refusal::Compression { flag, algorithm };
            match (flag == PACKED, algorithm) {
                (_, 1) => Cow::Borrowed(at.take(at.left())?),
                (true, 3) => {
                    // The length counts the algorithm's byte.
                    let size = usize::try_from(size)
                        .ok()
                        .and_then(|s| s.checked_sub(1))
                        .filter(|&s| s <= at.left())
                        .ok_or(refused)?;
                    Cow::Owned(packed::unpack(at.take(size)?, limits.unpacked)?)
                }
                _ => return Err(refused.into()),
            }
        } else {
            Cow::Borrowed(at.take(at.left())?)
        };
        Ok(Segment {
            id,
            kind,
            data,
            order: self.order,
        })
    }

    /// The scene graph segment: the one the header names, or the first of type 1 where the
    /// header names none.
    ///
    /// # Errors
    ///
    /// [`Refusal::NoSceneGraph`] when there is none.
    pub fn scene_graph_entry(&self) -> Result<&Entry, JtError> {
        match self.scene_graph {
            Some(id) => self.index.get(&id).and_then(|&i| self.contents.get(i)),
            None => self
                .contents
                .iter()
                .find(|e| e.kind == SegmentKind::SceneGraph),
        }
        .filter(|e| e.kind == SegmentKind::SceneGraph)
        .ok_or_else(|| Refusal::NoSceneGraph.into())
    }
}

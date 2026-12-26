// Written for solidcorex (scx#561). Apache-2.0.
//! [`Nets`] as a text, for a caller to save with its design.
//!
//! [`Nets::to_text`] writes all that a [`Nets`] has, and [`Nets::from_text`] gives the same again:
//! the records, the anchors, the nets, what names a record from outside, the lists and the header
//! of the file. The anchors are entity ids of that file, so they say something only beside it, and
//! [`Nets::file`] says which it was.
//!
//! **The text is no STEP file.** A net ends at its anchors, and those are not in it. It begins with
//! a line of its own and not with `ISO-10303-21;`, so that no reader takes it for a model. What
//! follows is in the syntax of part 21, as [`scx_p21`] writes and reads it: the records in one
//! DATA section, the lists in a second, and in the HEADER one record for each other thing, before
//! those of the file's own header.
//!
//! | Record | What it says |
//! |---|---|
//! | `FILE(count, digest)` | [`FileId`] |
//! | `NET(root, groups, records, anchors, missing)` | a [`Net`], in the order of the roots |
//! | `ANCHOR(id, kind, ...)` | an [`Anchor`] with what it has |
//! | `NAMED(record, anchors)` | an entry of [`Nets::named`] |
//! | `LEFT_OUT(root, limit)` | a [`LeftOut`] |
//! | `INFINITE(section, id, place, sign)` | a real that is infinite, by the place among those of its record. Part 21 has no form for one, so the record has 0 there. |
//! | `SOURCE()` | what follows is the header of the file |
//!
//! [`Net::edition`] is not in the text: it is found again from the records.
//!
//! **Reading** checks that the text is whole, that each entry is one of these and that every record
//! and anchor a net has is there. What the records say is not looked at, as in [`super::read`].

use core::fmt;
use core::hash::Hasher;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_num::error::ErrorKind;
use scx_num::hash::FixedHasher;
use scx_p21::exchange::{Instance, Param, Record};
use scx_p21::protocol::Ap242Edition;
use scx_p21::{DataSection, Exchange, P21Error, Parsed, Warning};

use super::{Anchor, LeftOut, Limit, Net, Nets, PartRecord, PmiEntity, UseRecord, editions};
use crate::pmi::{self, FileItem};
use crate::unused::ap242;

/// How a text of saved nets begins, before its version.
const BEGINS: &str = "SCX-STEP-NETS ";

/// The version of the text that this one writes, and the newest it reads.
const VERSION: u32 = 1;

/// Which file entity ids are of ([`Nets::file`]).
///
/// Two files with the same records under the same ids and the same header are one here, whatever
/// their blanks and comments. It tells files apart and proves nothing: it is no check value and no
/// signature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileId {
    /// How many entities it has.
    pub entities: usize,
    /// A number made from its header and all its entities, the same on every machine.
    pub digest: u64,
}

impl FileId {
    /// That of the file `ex`.
    #[must_use]
    pub fn of(ex: &Exchange) -> Self {
        let mut to = FixedHasher::default();
        for r in &ex.header.records {
            digest_record(r, &mut to);
        }
        let mut entities = 0;
        for (id, e) in ex.instances() {
            entities += 1;
            to.write_u64(id);
            to.write_usize(e.records().len());
            for r in e.records() {
                digest_record(r, &mut to);
            }
        }
        Self {
            entities,
            digest: to.finish(),
        }
    }
}

fn digest_record(r: &Record, to: &mut FixedHasher) {
    to.write(r.name.as_bytes());
    to.write_usize(r.params.len());
    for p in &r.params {
        digest(p, to);
    }
}

/// Each value with a number for its kind before it, so that no two are the same words.
fn digest(p: &Param, to: &mut FixedHasher) {
    let mut text = |kind: u64, text: &str| {
        to.write_u64(kind);
        to.write(text.as_bytes());
    };
    match p {
        Param::Unset => to.write_u64(0),
        Param::Derived => to.write_u64(1),
        Param::Int(i) => {
            to.write_u64(2);
            to.write_u64(i.cast_unsigned());
        }
        Param::Real(x) => {
            to.write_u64(3);
            to.write_u64(x.to_bits());
        }
        Param::Str(s) => text(4, s),
        Param::Enum(s) => text(5, s),
        Param::Binary(s) => text(6, s),
        Param::Ref(id) => {
            to.write_u64(7);
            to.write_u64(*id);
        }
        Param::List(l) => {
            to.write_u64(8);
            to.write_usize(l.len());
            for p in l {
                digest(p, to);
            }
        }
        Param::Typed { name, value } => {
            text(9, name);
            digest(value, to);
        }
    }
}

/// Why a text gives no [`Nets`] ([`Nets::from_text`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum LoadError {
    /// It does not begin as one of [`Nets::to_text`] does.
    NotNets,
    /// A later version of this crate wrote it.
    Version {
        /// The version of the text.
        found: u32,
    },
    /// It is not in the syntax of part 21, or beyond a limit of its reader. Lines are counted from
    /// the one after the first.
    Text(P21Error),
    /// Its reader had to pass over a part of it.
    Damaged(Warning),
    /// An entry is not as [`Nets::to_text`] writes one, or comes twice or out of order. At the
    /// number of them, one is missing at the end.
    Entry {
        /// Which, counted from 0.
        at: usize,
    },
    /// Something names a record or an anchor that is not there.
    Missing {
        /// Its entity id.
        id: u64,
    },
    /// Something is a record of a net and an anchor.
    Both {
        /// Its entity id.
        id: u64,
    },
}

impl LoadError {
    /// The class of the error (01 §5).
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Version { .. } => ErrorKind::Unsupported,
            Self::Text(e) => e.kind(),
            Self::NotNets
            | Self::Damaged(_)
            | Self::Entry { .. }
            | Self::Missing { .. }
            | Self::Both { .. } => ErrorKind::Refused,
        }
    }

    /// The stable name of the cause.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NotNets => "saved_nets_not_nets",
            Self::Version { .. } => "saved_nets_version",
            Self::Text(_) => "saved_nets_text",
            Self::Damaged(_) => "saved_nets_damaged",
            Self::Entry { .. } => "saved_nets_entry",
            Self::Missing { .. } => "saved_nets_missing",
            Self::Both { .. } => "saved_nets_both",
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotNets => f.write_str("the text is not one of saved nets"),
            Self::Version { found } => write!(
                f,
                "the saved nets are of version {found}, and {VERSION} is the newest this one reads"
            ),
            Self::Text(_) => f.write_str("the text of the saved nets does not read"),
            Self::Damaged(_) => f.write_str("the text of the saved nets is damaged"),
            Self::Entry { at } => {
                write!(f, "entry {at} of the saved nets is not as it was written")
            }
            Self::Missing { id } => write!(f, "#{id} is missing in the saved nets"),
            Self::Both { id } => {
                write!(f, "#{id} is a record and an anchor in the saved nets")
            }
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Text(e) => Some(e),
            _ => None,
        }
    }
}

impl From<P21Error> for LoadError {
    fn from(e: P21Error) -> Self {
        Self::Text(e)
    }
}

impl Nets {
    /// These as a text, for [`Nets::from_text`] to read again.
    ///
    /// The records are written as they are, one with an infinite value too, which no STEP file can
    /// have.
    ///
    /// # Errors
    ///
    /// Where a record has something that part 21 has no form for, as a name with a blank. None that
    /// was read from a file does.
    pub fn to_text(&self) -> Result<String, P21Error> {
        let mut table = vec![Record::new(
            "FILE",
            vec![
                Param::Int(count(self.file.entities)),
                Param::Binary(format!("0{:016X}", self.file.digest)),
            ],
        )];
        table.extend(self.nets.iter().map(|net| {
            let what = net.what.iter().map(|w| Param::Str((**w).to_owned()));
            let params = vec![
                Param::Ref(net.root),
                Param::List(what.collect()),
                ids(&net.records),
                ids(&net.anchors),
                ids(&net.missing),
            ];
            Record::new("NET", params)
        }));
        table.extend(self.anchors.iter().map(|(id, anchor)| {
            let mut params = vec![Param::Ref(*id)];
            params.extend(anchor_params(anchor));
            Record::new("ANCHOR", params)
        }));
        table.extend(
            self.named
                .iter()
                .map(|(record, by)| Record::new("NAMED", vec![Param::Ref(*record), ids(by)])),
        );
        table.extend(self.left_out.iter().map(|out| {
            let over = LIMITS.iter().find(|l| l.0 == out.over).map_or("", |l| l.1);
            Record::new("LEFT_OUT", vec![Param::Ref(out.root), word(over)])
        }));

        let mut header = self.records.header.records.clone();
        finite(&mut header, Place::HEADER, &mut table);
        let mut section = |section: &DataSection, name: &'static str| {
            let mut all = section.instances().to_vec();
            for (id, e) in &mut all {
                finite(records_of(e), Place { name, id: *id }, &mut table);
            }
            let params = vec![Param::Str(name.to_owned()), Param::List(Vec::new())];
            DataSection::new(Some(params), all).0
        };
        let records = self.records.sections.iter();
        let mut sections: Vec<_> = records.map(|s| section(s, RECORDS)).collect();
        sections.push(section(&self.lists, LISTS));
        table.push(Record::new("SOURCE", Vec::new()));
        table.extend(header);

        let mut ex = Exchange::default();
        ex.header.records = table;
        ex.sections = sections.into();
        let mut out = format!("{BEGINS}{VERSION}\n");
        scx_p21::write_into(&ex, &mut out)?;
        Ok(out)
    }

    /// The nets that [`Nets::to_text`] wrote as `text`. The work grows with the text.
    ///
    /// # Errors
    ///
    /// [`LoadError`], where it is not such a text, or not a whole one.
    pub fn from_text(text: &str) -> Result<Self, LoadError> {
        let (first, text) = text.split_once('\n').ok_or(LoadError::NotNets)?;
        let version = first.trim_end().strip_prefix(BEGINS);
        let found: u32 = version
            .and_then(|v| v.parse().ok())
            .ok_or(LoadError::NotNets)?;
        if found != VERSION {
            return Err(LoadError::Version { found });
        }
        let Parsed {
            mut exchange,
            warnings,
        } = scx_p21::parse(text)?;
        let mut sections = exchange.sections.iter_mut().map(|s| {
            s.params = None;
            core::mem::take(s)
        });
        let (records, lists) = match (sections.next(), sections.next()) {
            (Some(records), Some(lists)) => (Some(records), lists),
            (lists, _) => (None, lists.unwrap_or_default()),
        };
        // The context of a list can be in a net too, and has its id in both.
        let mut twice = BTreeSet::new();
        for warning in warnings {
            let both = |id: &u64| {
                let records = records.as_ref();
                lists.get(*id).is_some() && records.is_some_and(|r| r.get(*id).is_some())
            };
            match warning {
                Warning::DuplicateId { id } if twice.insert(id) && both(&id) => {}
                warning => return Err(LoadError::Damaged(warning)),
            }
        }

        let mut header = core::mem::take(&mut exchange.header.records);
        let source = header.iter().position(|r| r.name == "SOURCE");
        let missing = LoadError::Entry { at: header.len() };
        let own = header.split_off(source.ok_or(missing)?);
        let mut own: Vec<Record> = own.into_iter().skip(1).collect();
        let mut out = Self::default();
        let mut words = BTreeMap::new();
        let mut infinite = BTreeMap::new();
        for (at, entry) in header.iter().enumerate() {
            let taken = out.take(entry, at, &mut words, &mut infinite);
            taken.ok_or(LoadError::Entry { at })?;
        }
        put_back(&mut own, Place::HEADER, &mut infinite);
        let mut section = |section: DataSection, name| {
            if infinite.is_empty() {
                return section;
            }
            let mut all = section.instances().to_vec();
            for (id, e) in &mut all {
                put_back(records_of(e), Place { name, id: *id }, &mut infinite);
            }
            DataSection::new(None, all).0
        };
        out.records.header.records = own;
        let records = records.map(|s| section(s, RECORDS));
        out.records.sections = records.into_iter().collect::<Vec<_>>().into();
        out.lists = section(lists, LISTS);
        if let Some((_, at)) = infinite.into_values().min_by_key(|v| v.1) {
            return Err(LoadError::Entry { at });
        }
        out.complete()?;
        Ok(out)
    }

    /// Takes one entry of the table; `None` where it is not one.
    fn take(
        &mut self,
        entry: &Record,
        at: usize,
        words: &mut BTreeMap<String, Arc<str>>,
        infinite: &mut Infinite,
    ) -> Option<()> {
        match (entry.name.as_str(), entry.params.as_slice()) {
            ("FILE", [Param::Int(entities), Param::Binary(digest)]) => {
                let digits = digest.strip_prefix('0').filter(|d| d.len() == 16)?;
                self.file = FileId {
                    entities: usize::try_from(*entities).ok()?,
                    digest: u64::from_str_radix(digits, 16).ok()?,
                };
            }
            (
                "NET",
                [
                    Param::Ref(root),
                    Param::List(what),
                    records,
                    anchors,
                    missing,
                ],
            ) => {
                if self.nets.last().is_some_and(|last| last.root >= *root) {
                    return None;
                }
                let what = what.iter().map(|w| {
                    let word = w.as_str()?;
                    let known = words.entry(word.to_owned());
                    Some(Arc::clone(known.or_insert_with(|| word.into())))
                });
                self.nets.push(Net {
                    root: *root,
                    what: what.collect::<Option<_>>()?,
                    records: ascending(records)?,
                    anchors: ascending(anchors)?,
                    missing: ascending(missing)?,
                    edition: None,
                });
            }
            ("ANCHOR", [Param::Ref(id), anchor @ ..]) => {
                let twice = self.anchors.insert(*id, anchor_of(anchor)?);
                return twice.is_none().then_some(());
            }
            ("NAMED", [Param::Ref(record), by]) => {
                let twice = self.named.insert(*record, ascending(by)?);
                return twice.is_none().then_some(());
            }
            ("LEFT_OUT", [Param::Ref(root), Param::Enum(over)]) => {
                let over = LIMITS.iter().find(|l| l.1 == over)?.0;
                self.left_out.push(LeftOut { root: *root, over });
            }
            (
                "INFINITE",
                [
                    Param::Enum(name),
                    Param::Ref(id),
                    Param::Int(k),
                    Param::Enum(sign),
                ],
            ) => {
                let name = [HEADER, RECORDS, LISTS].into_iter().find(|n| n == name)?;
                let value = match sign.as_str() {
                    "PLUS" => f64::INFINITY,
                    "MINUS" => f64::NEG_INFINITY,
                    _ => return None,
                };
                let place = (Place { name, id: *id }, usize::try_from(*k).ok()?);
                return infinite.insert(place, (value, at)).is_none().then_some(());
            }
            _ => return None,
        }
        Some(())
    }

    /// Whether everything a net names is there, and the edition of each.
    fn complete(&mut self) -> Result<(), LoadError> {
        let names = ap242();
        let records: Vec<_> = self
            .records
            .instances()
            .map(|(id, e)| (id, editions::all(e, |name| names.contains(name))))
            .collect();
        let find = |id: u64| {
            let at = records.binary_search_by_key(&id, |r| r.0);
            let found = at.ok().and_then(|at| records.get(at));
            found.ok_or(LoadError::Missing { id })
        };
        let anchors = &self.anchors;
        let known = |ids: &[u64]| match ids.iter().find(|id| !anchors.contains_key(id)) {
            Some(id) => Err(LoadError::Missing { id: *id }),
            None => Ok(()),
        };
        for net in &mut self.nets {
            let mut both = Some((Ap242Edition::First, Ap242Edition::Fourth));
            for id in &net.records {
                let of = both.zip(find(*id)?.1);
                both = of.map(|(a, b)| (a.0.max(b.0), a.1.min(b.1)));
            }
            if net.records.binary_search(&net.root).is_err() {
                return Err(LoadError::Missing { id: net.root });
            }
            known(&net.anchors)?;
            net.edition = both.and_then(|(first, last)| (first <= last).then_some(first));
        }
        for (record, by) in &self.named {
            find(*record)?;
            known(by)?;
        }
        if let Some(id) = anchors.keys().find(|id| find(**id).is_ok()) {
            return Err(LoadError::Both { id: *id });
        }
        Ok(())
    }
}

const HEADER: &str = "HEADER";
const RECORDS: &str = "RECORDS";
const LISTS: &str = "LISTS";

/// A record of the text: the section it is in and its entity id there.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    name: &'static str,
    id: u64,
}

impl Place {
    /// All records of the header are one place.
    const HEADER: Self = Self {
        name: HEADER,
        id: 0,
    };
}

/// The infinite reals by their record and their place among its reals, with the entry that says so.
type Infinite = BTreeMap<(Place, usize), (f64, usize)>;

fn records_of(e: &mut Instance) -> &mut [Record] {
    match e {
        Instance::Simple(r) => core::slice::from_mut(r),
        Instance::Complex(parts) => parts,
    }
}

/// Calls `each` with every real of `records`, in their order.
fn reals(records: &mut [Record], each: &mut dyn FnMut(&mut f64)) {
    fn within(p: &mut Param, each: &mut dyn FnMut(&mut f64)) {
        match p {
            Param::Real(x) => each(x),
            Param::List(l) => l.iter_mut().for_each(|p| within(p, each)),
            Param::Typed { value, .. } => within(value, each),
            _ => {}
        }
    }
    for p in records.iter_mut().flat_map(|r| &mut r.params) {
        within(p, each);
    }
}

/// Puts 0 for each infinite real of `records`, which are at `of`, and an entry into `table` that
/// says so.
fn finite(records: &mut [Record], of: Place, table: &mut Vec<Record>) {
    let mut k = 0;
    reals(records, &mut |x| {
        if x.is_infinite() {
            let sign = if *x > 0.0 { "PLUS" } else { "MINUS" };
            let place = vec![
                word(of.name),
                Param::Ref(of.id),
                Param::Int(count(k)),
                word(sign),
            ];
            table.push(Record::new("INFINITE", place));
            *x = 0.0;
        }
        k += 1;
    });
}

/// Undoes [`finite`], with the entries used taken out of `infinite`.
fn put_back(records: &mut [Record], of: Place, infinite: &mut Infinite) {
    if infinite.range((of, 0)..=(of, usize::MAX)).next().is_none() {
        return;
    }
    let mut k = 0;
    reals(records, &mut |x| {
        if x.to_bits() == 0
            && let Some((value, _)) = infinite.remove(&(of, k))
        {
            *x = value;
        }
        k += 1;
    });
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn word(name: &str) -> Param {
    Param::Enum(name.to_owned())
}

fn ids(ids: &[u64]) -> Param {
    Param::List(ids.iter().copied().map(Param::Ref).collect())
}

/// The entity ids of a list, if they are ascending and nothing else is in it.
fn ascending(list: &Param) -> Option<Vec<u64>> {
    let ids = list.as_list()?.iter().map(Param::as_ref_id);
    let ids: Vec<u64> = ids.collect::<Option<_>>()?;
    ids.is_sorted_by(|a, b| a < b).then_some(ids)
}

const LIMITS: [(Limit, &str); 3] = [
    (Limit::Nets, "NETS"),
    (Limit::Records, "RECORDS"),
    (Limit::Bytes, "BYTES"),
];

/// An anchor in a `ANCHOR`, after its id.
fn anchor_params(anchor: &Anchor) -> Vec<Param> {
    let one = |kind: &str, id: u64| vec![word(kind), Param::Ref(id)];
    match *anchor {
        Anchor::Part { definition, record } => {
            let record = match record {
                PartRecord::Product => "PRODUCT",
                PartRecord::Version => "VERSION",
                PartRecord::Definition => "DEFINITION",
                PartRecord::Shape => "SHAPE",
                PartRecord::Representation => "REPRESENTATION",
            };
            vec![word("PART"), Param::Ref(definition), word(record)]
        }
        Anchor::Occurrence { usage, record } => {
            let record = match record {
                UseRecord::Usage => "USAGE",
                UseRecord::Shape => "SHAPE",
                UseRecord::Placement => "PLACEMENT",
            };
            vec![word("OCCURRENCE"), Param::Ref(usage), word(record)]
        }
        Anchor::Body(id) => one("BODY", id),
        Anchor::Mesh(id) => one("MESH", id),
        Anchor::Item(item) => match item {
            FileItem::Face(id) => one("FACE", id),
            FileItem::Edge(id) => one("EDGE", id),
            FileItem::Vertex(id) => one("VERTEX", id),
            FileItem::Centre(id) => one("CENTRE", id),
            FileItem::Geometry(id) => one("GEOMETRY", id),
        },
        Anchor::Pmi {
            shape,
            record,
            entity,
        } => {
            let (kind, k) = match record {
                pmi::Record::Datum(k) => ("DATUM", k),
                pmi::Record::Dimension(k) => ("DIMENSION", k),
                pmi::Record::Tolerance(k) => ("TOLERANCE", k),
                pmi::Record::Target(k) => ("TARGET", k),
            };
            let entity = match entity {
                PmiEntity::Own => word("OWN"),
                PmiEntity::Datum => word("DATUM"),
                PmiEntity::Lower(k) => Param::Int(count(k)),
            };
            vec![
                word("PMI"),
                Param::Ref(shape),
                word(kind),
                Param::Int(count(k)),
                entity,
            ]
        }
        Anchor::File(id) => one("FILE", id),
        Anchor::List => vec![word("LIST")],
    }
}

/// The anchor that [`anchor_params`] wrote as `params`.
fn anchor_of(params: &[Param]) -> Option<Anchor> {
    let place = |k: &i64| usize::try_from(*k).ok();
    let (kind, rest) = params.split_first()?;
    Some(match (kind.as_enum()?, rest) {
        ("PART", [Param::Ref(definition), Param::Enum(record)]) => Anchor::Part {
            definition: *definition,
            record: match record.as_str() {
                "PRODUCT" => PartRecord::Product,
                "VERSION" => PartRecord::Version,
                "DEFINITION" => PartRecord::Definition,
                "SHAPE" => PartRecord::Shape,
                "REPRESENTATION" => PartRecord::Representation,
                _ => return None,
            },
        },
        ("OCCURRENCE", [Param::Ref(usage), Param::Enum(record)]) => Anchor::Occurrence {
            usage: *usage,
            record: match record.as_str() {
                "USAGE" => UseRecord::Usage,
                "SHAPE" => UseRecord::Shape,
                "PLACEMENT" => UseRecord::Placement,
                _ => return None,
            },
        },
        ("BODY", [Param::Ref(id)]) => Anchor::Body(*id),
        ("MESH", [Param::Ref(id)]) => Anchor::Mesh(*id),
        ("FACE", [Param::Ref(id)]) => Anchor::Item(FileItem::Face(*id)),
        ("EDGE", [Param::Ref(id)]) => Anchor::Item(FileItem::Edge(*id)),
        ("VERTEX", [Param::Ref(id)]) => Anchor::Item(FileItem::Vertex(*id)),
        ("CENTRE", [Param::Ref(id)]) => Anchor::Item(FileItem::Centre(*id)),
        ("GEOMETRY", [Param::Ref(id)]) => Anchor::Item(FileItem::Geometry(*id)),
        ("PMI", [Param::Ref(shape), Param::Enum(kind), Param::Int(k), entity]) => Anchor::Pmi {
            shape: *shape,
            record: match (kind.as_str(), place(k)?) {
                ("DATUM", k) => pmi::Record::Datum(k),
                ("DIMENSION", k) => pmi::Record::Dimension(k),
                ("TOLERANCE", k) => pmi::Record::Tolerance(k),
                ("TARGET", k) => pmi::Record::Target(k),
                _ => return None,
            },
            entity: match entity {
                Param::Enum(own) if own == "OWN" => PmiEntity::Own,
                Param::Enum(datum) if datum == "DATUM" => PmiEntity::Datum,
                Param::Int(k) => PmiEntity::Lower(place(k)?),
                _ => return None,
            },
        },
        ("FILE", [Param::Ref(id)]) => Anchor::File(*id),
        ("LIST", []) => Anchor::List,
        _ => return None,
    })
}

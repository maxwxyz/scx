// Written for solidcorex (scx#561). Apache-2.0.
//! The records of a file that an import does not use, for a caller to keep with the design and
//! write back: its requirements, documents, saved views or ply tables.
//!
//! [`read`] gives them as **nets**. A [`Net`] is one record, its root, with everything that record
//! needs to be read again. It ends at the **anchors**: the records the import did use, each given
//! as the item the caller knows it by ([`Anchor`]). A requirement on a face is the net of the
//! requirement, the shape aspect it is on and the usage that names the face, and its anchors are
//! the face and the records of the part that these name.
//!
//! The records are those of the file, unchanged and under their own entity ids
//! ([`Nets::records`]). **Nothing here interprets them or checks them**: a net says which groups of
//! the import report it is of ([`Net::what`]), not what it means or whether it still holds after
//! the part has changed.
//!
//! **What belongs to a net.** All that its root refers to, and what that refers to, down to the
//! anchors. A record that only says something about another belongs to that other's net, which does
//! not name it: the date and the person of an approval, a second name, the usage of a face, the
//! further end of a relationship. Where such a record is itself one the import reports, it goes
//! only with a record that is in a net without it: so two requirements on one shape aspect are two
//! nets.
//!
//! **What is a root.** Each unused record that no other holds in this sense, and what the import
//! passes over in silence but holds one: the assignment of a document to a part, the
//! representation that lists a free curve. Of records that hold one another in a ring there is
//! one, the first that the report counts or else the first. So every record the report counts is
//! in a net or in [`Nets::left_out`], and a net has no other within it. What several nets need, as
//! a person that two requirements name, is in each of them and only once in [`Nets::records`].
//!
//! **What a net does not say.** An anchor can name a record of a net that does not name it back:
//! the part's representation lists a free curve, a tolerance has the measure that a net qualifies,
//! and the styles, the layers and the hidden items are lists the import reads. [`Nets::named`] has
//! these, and [`Nets::lists`] what a list says beside what is in it. And a net can hold what a
//! reader of this crate gives as well, as an attribute with a value it reads and another it does
//! not.
//!
//! A caller saves them with its design as a text ([`Nets::to_text`]), which has the anchors and
//! which file it was ([`Nets::file`]) with the records, and hands them to the next write with what
//! each anchor is then ([`KeptNets`](crate::write::KeptNets)).
//!
//! [`read`] is a call of its own, which reads the file again; an import that does not ask for the
//! nets does nothing for them.
mod about;
mod anchors;
pub(crate) mod editions;
mod graph;
mod saved;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_p21::protocol::Ap242Edition;
use scx_p21::{DataSection, Exchange};

use crate::error::StepError;
use crate::pmi::{self, FileItem};
use crate::read::{ReadOptions, read_with};
use crate::unused::Kinds;
use graph::{Graph, Room};
pub use saved::{FileId, LoadError};

/// How much [`read`] gives. What is over it is in [`Nets::left_out`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most nets.
    pub nets: usize,
    /// The most records of all nets together, one that several share counted for each. Of what
    /// they share, sixteen times as many values are gone through again, for the nets that did not
    /// fit too.
    pub records: usize,
    /// The most bytes of the records given, each once: those of their names, texts and binaries,
    /// and eight for each other value and list. What is left of them is for [`Nets::lists`].
    pub bytes: usize,
}

impl Default for Limits {
    /// 100,000 nets, 1,000,000 records and 64 MiB.
    fn default() -> Self {
        Self {
            nets: 100_000,
            records: 1_000_000,
            bytes: 64 << 20,
        }
    }
}

/// The unused records of a file ([`read`]).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Nets {
    /// The file the entity ids are of: [`FileId::of`] gives the same for it again. That of no file
    /// where there are no nets.
    pub file: FileId,
    /// The records of all nets, each once, as the file has them: under its header, in one DATA
    /// section. They refer to the anchors, which are not among them, so this is no complete file.
    /// Empty where there are no nets.
    pub records: Exchange,
    /// The anchors by their entity id, those of all nets and those in [`Self::named`].
    pub anchors: BTreeMap<u64, Anchor>,
    /// The nets, in the order of their roots' ids.
    pub nets: Vec<Net>,
    /// By the entity id of a record of a net, the anchors that name it, ascending: the
    /// representation of a part for a free curve, the layers for a drawn annotation. The records
    /// do not say so themselves. Not told of a context, which every representation names, nor of
    /// what a body or a mesh is made of.
    pub named: BTreeMap<u64, Vec<u64>>,
    /// The lists among the anchors in [`Self::named`], as records under their ids: a
    /// representation of a part, the styled items, a layer, the hidden items. Each is as the file
    /// has it but for its list, which is empty here. With a representation goes its context, which
    /// says in which units its items are, and what that needs. One that is not here has more than
    /// one list, names something else that the import used, or is over [`Limits::bytes`].
    pub lists: DataSection,
    /// The nets that are not given, in the same order. With [`Self::nets`] these are all.
    pub left_out: Vec<LeftOut>,
}

impl core::fmt::Display for Nets {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{} net(s) of unused records, {} record(s), as the file has them: neither interpreted \
             nor checked; {} net(s) left out",
            self.nets.len(),
            self.records.len(),
            self.left_out.len()
        )
    }
}

/// An unused record with all it needs ([module documentation](self)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Net {
    /// The record that nothing else in the net has to be there for (entity id).
    pub root: u64,
    /// What it is, in the words of [`ImportWarning::Unused`](crate::ImportWarning::Unused): the
    /// root's group first, then those of the other records the report counts, in its order.
    pub what: Vec<Arc<str>>,
    /// Its records (entity ids, ascending), the root among them: each is in [`Nets::records`].
    pub records: Vec<u64>,
    /// Its anchors (entity ids, ascending): each is in [`Nets::anchors`]. Without one of them the
    /// net does not hold together.
    pub anchors: Vec<u64>,
    /// The records it names that the file does not have (entity ids, ascending). It was already
    /// incomplete in the file.
    pub missing: Vec<u64>,
    /// The lowest edition of AP242 that has the entity type of every one of its records; `None`
    /// where none has all: a type of another schema or of the sender's own, or one that was taken
    /// out before another came. Whether each attribute allows its value in that edition is not
    /// looked at.
    pub edition: Option<Ap242Edition>,
}

/// A net that is not given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LeftOut {
    /// Its root (entity id).
    pub root: u64,
    /// The limit it is over with the nets before it.
    pub over: Limit,
}

/// Which of the [`Limits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// [`Limits::nets`].
    Nets,
    /// [`Limits::records`].
    Records,
    /// [`Limits::bytes`].
    Bytes,
}

/// A record of the file that the import used, as the item the caller knows. A net refers to it and
/// does not hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Anchor {
    /// A record of a part. One that several parts have is given for the first.
    Part {
        /// The part, by [`Part::definition`](crate::Part::definition).
        definition: u64,
        /// Which of its records.
        record: PartRecord,
    },
    /// A record of an occurrence: the use of a part in an assembly, with its placement.
    Occurrence {
        /// The occurrence, by [`Use::entity`](crate::Use::entity).
        usage: u64,
        /// Which of its records.
        record: UseRecord,
    },
    /// A body, by [`ImportedBody::entity`](crate::ImportedBody::entity).
    Body(u64),
    /// A mesh, by [`ListedMesh::entity`](crate::ListedMesh::entity).
    Mesh(u64),
    /// A face, an edge or a vertex of a body.
    Item(FileItem),
    /// A dimension, a tolerance, a datum or a datum target.
    Pmi {
        /// Its part, by [`PartPmi::shape`](crate::pmi::PartPmi::shape).
        shape: u64,
        /// Its record in [`PartPmi::pmi`](crate::pmi::PartPmi::pmi).
        record: pmi::Record,
        /// Which of the entities it is.
        entity: PmiEntity,
    },
    /// The document of an external file, by
    /// [`ExternalFile::document`](crate::external::ExternalFile::document).
    File(u64),
    /// A list that the import reads itself: styled items with their colours, a layer, or what is
    /// hidden. The caller has it on the items.
    List,
}

/// A record of a part ([`Anchor::Part`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartRecord {
    /// The `PRODUCT`.
    Product,
    /// The `PRODUCT_DEFINITION_FORMATION`: its version.
    Version,
    /// The `PRODUCT_DEFINITION`.
    Definition,
    /// The `PRODUCT_DEFINITION_SHAPE`.
    Shape,
    /// A representation of its shape.
    Representation,
}

/// A record of an occurrence ([`Anchor::Occurrence`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseRecord {
    /// The `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, or another kind of usage.
    Usage,
    /// The `PRODUCT_DEFINITION_SHAPE` its placement is given on.
    Shape,
    /// The relationship of the two representations that places it.
    Placement,
}

/// An entity of a dimension, a tolerance, a datum or a datum target ([`Anchor::Pmi`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PmiEntity {
    /// Its own: of a datum its `DATUM_FEATURE`, of a composite tolerance its top frame.
    Own,
    /// The `DATUM` that a datum is, or that a size establishes.
    Datum,
    /// A frame below the top one of a composite tolerance, counted from 0: first those right
    /// below it, in their order, then in the same way those below the last of these, and so back.
    Lower(usize),
}

/// The records of `ex` that [`read`](crate::read()) with `opts` does not use, as nets.
///
/// The work grows with the file and with `limits`, whatever the records refer to.
pub fn read(ex: &Exchange, opts: &ReadOptions, limits: &Limits) -> Result<Nets, StepError> {
    let whole = read_with(ex, opts, None)?;
    let kinds = Kinds::new(ex, &whole.taken);
    let used = kinds.used();
    let unused = kinds.unused(&used);
    if unused.is_empty() {
        return Ok(Nets::default());
    }
    let anchors = anchors::of(ex, &whole);
    let graph = Graph::new(ex, &kinds, &whole, unused, &used, anchors);
    let mut room = Room::new(limits);
    let mut out = Nets {
        file: FileId::of(ex),
        ..Nets::default()
    };
    for root in graph.roots() {
        match graph.net(root, &mut room) {
            Ok(net) => out.nets.push(net),
            Err(over) => out.left_out.push(LeftOut {
                root: graph.id(root),
                over,
            }),
        }
    }
    out.named = graph.named(&room);
    (out.lists, _) = DataSection::new(None, graph.lists(&out.named, &mut room));
    let anchors = out.nets.iter().flat_map(|n| &n.anchors);
    let anchors = anchors.chain(out.named.values().flatten()).copied();
    let anchors: BTreeSet<u64> = anchors.collect();
    let anchors = anchors
        .into_iter()
        .filter_map(|id| Some((id, graph.anchor(id)?)));
    out.anchors = anchors.collect();
    out.records.header = ex.header.clone();
    let (records, _) = DataSection::new(None, graph.given(&room));
    out.records.sections = vec![records].into();
    Ok(out)
}

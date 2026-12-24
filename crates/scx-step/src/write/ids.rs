// Written for solidcorex. Apache-2.0.
//! The persistent identifiers a caller hands in ([`WriteOptions::ids`](super::WriteOptions::ids)),
//! written after everything else of the file as `V4_UUID_ATTRIBUTE`, `V5_UUID_ATTRIBUTE` and
//! `UUID_RELATIONSHIP` (AP242 edition 4; [`crate::ids`] reads them back and names the practice
//! they follow).
//!
//! The caller says which UUID stands on what; the kernel makes none and hashes nothing. What an
//! identifier stands on is said in the caller's terms ([`Target`]), and it goes where the
//! practice wants it: a product on its `PRODUCT_DEFINITION_SHAPE`, a version on its
//! `PRODUCT_DEFINITION` (§4.3.1), a face or an edge on its `ADVANCED_FACE` or `EDGE_CURVE`, a
//! datum on its `DATUM_FEATURE` and not its `DATUM` (§4.3.2). A vertex takes none (§4.3.3).
//!
//! All of them are written or the file is refused ([`WriteError::Id`]): an identifier dropped in
//! silence would read as one whose item was deleted.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::Writer;
use scx_p21::exchange::{Instance, Param};
use scx_p21::protocol::Ap242Edition;

use super::error::{IdCause, IdPlace};
use super::topology::Named;
use super::{WriteError, refs, s};
use crate::ids::{Relationship, Version, is_uuid, key};
use crate::pmi::{Item, On, Record};

/// The first edition with the entities written here.
const NEEDS: Ap242Edition = Ap242Edition::Fourth;

/// The line of `FILE_DESCRIPTION` that says which practice a file with identifiers follows
/// (§3: it shall be there).
pub const PRACTICE: &str = "CAx-IF Rec.Pracs.---Persistent IDs---1.8---2026-03-13";

/// The identifiers of a file and what it says of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ids {
    /// The identifiers, written in this order.
    pub identifiers: Vec<Identifier>,
    /// How UUIDs stand to one another, written in this order. Neither UUID of a relationship has
    /// to be among `identifiers`: what a face was split from is in an earlier file.
    pub relationships: Vec<Relationship>,
}

/// A UUID and what it stands on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identifier {
    /// The UUID's 36 characters, written as they are.
    pub uuid: String,
    /// Which entity holds it. A UUID another system made keeps the kind its file gave it, also
    /// where the version digit in the text says otherwise.
    pub version: Version,
    /// What it stands on: one item, or the several that are one thing to the designer (the two
    /// halves of a hole's cylinder). They have no order.
    pub on: Vec<Target>,
}

/// What an identifier is handed in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// The product a part is.
    Product {
        /// The index of the part in the list of parts.
        part: usize,
    },
    /// The version of the product that the file holds.
    Version {
        /// The index of the part.
        part: usize,
    },
    /// A face or an edge of a body of a part.
    Item {
        /// The index of the part.
        part: usize,
        /// The item, its body the index in the part's bodies.
        on: On,
    },
    /// A record of a part's PMI. A composite tolerance's identifier stands on its top frame.
    Record {
        /// The index of the part.
        part: usize,
        /// The record in the part's PMI.
        record: Record,
    },
}

impl Ids {
    /// Whether there is nothing to write.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.identifiers.is_empty() && self.relationships.is_empty()
    }

    /// Adds to `named` the edges of body `body` of part `part` that carry an identifier, so that
    /// each is given an entity (a whole sphere's seam has none otherwise).
    pub(super) fn name_edges(&self, part: usize, body: usize, named: &mut Named) {
        for t in self.identifiers.iter().flat_map(|i| &i.on) {
            if let Target::Item { part: p, on } = *t
                && (p, on.body) == (part, body)
                && let Item::Edge(e) = on.item
            {
                named.edges.insert(e);
            }
        }
    }

    /// Refuses what cannot be written whatever the bodies are: a file in an edition without
    /// these entities, text that is no UUID, a UUID used twice, a vertex, relationships that lead
    /// back to where they start.
    pub(super) fn check(&self, edition: Ap242Edition) -> Result<(), WriteError> {
        if self.is_empty() {
            return Ok(());
        }
        let no = |at, cause| Err(WriteError::Id { at, cause });
        if edition < NEEDS {
            let at = if self.identifiers.is_empty() {
                IdPlace::Relationship(0)
            } else {
                IdPlace::Identifier(0)
            };
            let cause = IdCause::Edition {
                asked: edition,
                needs: NEEDS,
            };
            return no(at, cause);
        }
        let own = |uuid: &str, seen: &mut BTreeSet<String>| {
            if !is_uuid(uuid) {
                Err(IdCause::NotAUuid {
                    text: uuid.to_owned(),
                })
            } else if seen.insert(key(uuid)) {
                Ok(())
            } else {
                Err(IdCause::Repeated {
                    uuid: uuid.to_owned(),
                })
            }
        };
        let mut seen = BTreeSet::new();
        for (k, id) in self.identifiers.iter().enumerate() {
            let at = IdPlace::Identifier(k);
            own(&id.uuid, &mut seen).or_else(|cause| no(at, cause))?;
            if id.on.is_empty() {
                return no(at, IdCause::NoItems);
            }
            for t in &id.on {
                if let Target::Item { part, on } = *t {
                    match on.item {
                        Item::Face(_) | Item::Edge(_) => {}
                        Item::Vertex(_) => return no(at, IdCause::Vertex { part, on }),
                        Item::Centre(_) => return no(at, IdCause::Centre { part, on }),
                    }
                }
            }
        }
        for (k, rel) in self.relationships.iter().enumerate() {
            let at = IdPlace::Relationship(k);
            own(&rel.uuid, &mut seen).or_else(|cause| no(at, cause))?;
            for uuid in [&rel.uuid_1, &rel.uuid_2] {
                if !is_uuid(uuid) {
                    return no(at, IdCause::NotAUuid { text: uuid.clone() });
                }
                // Its own UUID is of neither (`uuid_relationship` WR2, WR3).
                if key(uuid) == key(&rel.uuid) {
                    return no(at, IdCause::Repeated { uuid: uuid.clone() });
                }
            }
        }
        match circular(&self.relationships) {
            Some(k) => no(IdPlace::Relationship(k), IdCause::Circular),
            None => Ok(()),
        }
    }
}

/// A relationship that is part of, or leads to, a chain that comes back to where it starts
/// (`uuid_relationship` WR1 and WR4), if there is one.
fn circular(all: &[Relationship]) -> Option<usize> {
    // Take away again and again the relationships from a UUID nothing leads to; what stays has a
    // circle before it.
    let mut into: BTreeMap<String, usize> = BTreeMap::new();
    let mut from: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (k, r) in all.iter().enumerate() {
        *into.entry(key(&r.uuid_2)).or_default() += 1;
        from.entry(key(&r.uuid_1)).or_default().push(k);
    }
    let mut left = vec![true; all.len()];
    let mut free: Vec<String> = from
        .keys()
        .filter(|u| !into.contains_key(*u))
        .cloned()
        .collect();
    while let Some(u) = free.pop() {
        for k in from.remove(&u).into_iter().flatten() {
            if let Some(x) = left.get_mut(k) {
                *x = false;
            }
            let Some(to) = all.get(k).map(|r| key(&r.uuid_2)) else {
                continue;
            };
            if let Some(n) = into.get_mut(&to) {
                *n -= 1;
                if *n == 0 {
                    free.push(to);
                }
            }
        }
    }
    left.iter().position(|l| *l)
}

/// A record as a key: its list and its index in it.
type RecordKey = (u8, usize);

const fn record_key(record: Record) -> RecordKey {
    match record {
        Record::Datum(k) => (0, k),
        Record::Dimension(k) => (1, k),
        Record::Tolerance(k) => (2, k),
        Record::Target(k) => (3, k),
    }
}

/// The entities of the file an identifier can stand on.
#[derive(Default)]
pub(super) struct Entities {
    products: BTreeMap<usize, u64>,
    versions: BTreeMap<usize, u64>,
    /// By part, body and item: a face between two solids has one entity in each.
    items: BTreeMap<(usize, On), Vec<u64>>,
    records: BTreeMap<(usize, RecordKey), u64>,
}

impl Entities {
    pub(super) fn part(&mut self, part: usize, definition: u64, shape: u64) {
        self.versions.insert(part, definition);
        self.products.insert(part, shape);
    }

    pub(super) fn items(
        &mut self,
        part: usize,
        body: usize,
        of: impl Iterator<Item = (Item, u64)>,
    ) {
        for (item, id) in of {
            let v = self.items.entry((part, On { body, item })).or_default();
            if !v.contains(&id) {
                v.push(id);
            }
        }
    }

    pub(super) fn records(&mut self, part: usize, of: impl IntoIterator<Item = (Record, u64)>) {
        self.records
            .extend(of.into_iter().map(|(r, id)| ((part, record_key(r)), id)));
    }

    fn get(&self, t: Target) -> Vec<u64> {
        match t {
            Target::Product { part } => self.products.get(&part).copied().into_iter().collect(),
            Target::Version { part } => self.versions.get(&part).copied().into_iter().collect(),
            Target::Item { part, on } => self.items.get(&(part, on)).cloned().unwrap_or_default(),
            Target::Record { part, record } => self
                .records
                .get(&(part, record_key(record)))
                .copied()
                .into_iter()
                .collect(),
        }
    }
}

/// Writes `ids`, which [`Ids::check`] let through, on what the file has of `entities`.
pub(super) fn write(w: &mut Writer, ids: &Ids, entities: &Entities) -> Result<(), WriteError> {
    for (k, id) in ids.identifiers.iter().enumerate() {
        let mut on = Vec::with_capacity(id.on.len());
        let mut seen = BTreeSet::new();
        for t in &id.on {
            let found = entities.get(*t);
            if found.is_empty() {
                return Err(WriteError::Id {
                    at: IdPlace::Identifier(k),
                    cause: IdCause::NotWritten { target: *t },
                });
            }
            on.extend(found.into_iter().filter(|e| seen.insert(*e)));
        }
        w.add_distinct(Instance::simple(
            id.version.entity(),
            vec![s(&id.uuid), Param::typed("UUID_SET_ITEM", refs(&on))],
        ))?;
    }
    for rel in &ids.relationships {
        w.add_distinct(Instance::simple(
            "UUID_RELATIONSHIP",
            vec![
                s(&rel.uuid),
                s(&rel.uuid_1),
                s(&rel.uuid_2),
                Param::Enum(rel.role.word().to_owned()),
            ],
        ))?;
    }
    Ok(())
}

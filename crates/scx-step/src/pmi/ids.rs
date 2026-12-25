// Written for solidcorex. Apache-2.0.
//! Which entities of the file each record was read from, so that what refers to an entity (a
//! callout's link, [`crate::callouts::Link::definition`]) finds the record.

use std::collections::{BTreeMap, BTreeSet};

use super::{Read, Reader, Record, Skipped};

/// The records by their entities, as they are read.
#[derive(Default)]
pub(super) struct Ids {
    /// By part.
    of: BTreeMap<u64, Vec<(u64, Record)>>,
}

impl Ids {
    /// The record `record` of the part `shape` is read from `entity`.
    pub(super) fn add(&mut self, shape: u64, entity: u64, record: Record) {
        self.of.entry(shape).or_default().push((entity, record));
    }

    /// Those of the part `shape` in the order of the entities' ids, with the entities that are
    /// one with them: of a datum feature its `DATUM`, of a composite tolerance the frames below.
    pub(super) fn take(
        &mut self,
        shape: u64,
        r: &Reader<'_>,
        lower: &BTreeMap<u64, Vec<u64>>,
    ) -> Vec<(u64, Record)> {
        let mut out = self.of.remove(&shape).unwrap_or_default();
        let mut more = Vec::new();
        for &(id, record) in &out {
            match record {
                Record::Datum(_) => {
                    let related = r.related.get(&id).into_iter().flatten().copied();
                    let datum = |d: &u64| r.ex.get(*d).is_some_and(|e| e.has("DATUM"));
                    more.extend(related.filter(datum).map(|d| (d, record)));
                }
                Record::Tolerance(_) => {
                    let mut seen = BTreeSet::from([id]);
                    let mut todo = vec![id];
                    while let Some(f) = todo.pop() {
                        for &f in lower.get(&f).into_iter().flatten() {
                            if seen.insert(f) {
                                more.push((f, record));
                                todo.push(f);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        out.extend(more);
        out.sort_by_key(|(id, _)| *id);
        out.dedup();
        out
    }
}

/// The frames that were read below each frame: the composites but those `skipped` names.
pub(super) fn lower(r: &Reader<'_>, skipped: &[Skipped]) -> BTreeMap<u64, Vec<u64>> {
    let out_of: BTreeSet<u64> = skipped.iter().map(|s| s.entity).collect();
    let mut out: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (rel, upper, lower) in &r.composites {
        if !out_of.contains(rel) && !out_of.contains(lower) {
            out.entry(*upper).or_default().push(*lower);
        }
    }
    out
}

impl Read {
    /// The records read from the file's entity `entity`: each with the place of its part in
    /// [`Read::parts`]. One in all but a `DATUM` that several datum features establish; none
    /// where the entity is no record, or one that was not read.
    pub fn records_of(&self, entity: u64) -> impl Iterator<Item = (usize, Record)> + '_ {
        self.parts.iter().enumerate().flat_map(move |(part, p)| {
            let from = p.entities.partition_point(|(id, _)| *id < entity);
            let all = p.entities.iter().skip(from);
            all.take_while(move |(id, _)| *id == entity)
                .map(move |(_, record)| (part, *record))
        })
    }
}

/// Where `record` of a [`Pmi`](super::Pmi) is after those `left` out are gone, as
/// [`on_bodies`](super::on_bodies) gives them; `None` where it is one of them.
pub fn place_after<X>(record: Record, left: &[(Record, X)]) -> Option<Record> {
    let (mut before, mut gone) = (0, false);
    let kind = core::mem::discriminant(&record);
    let place = |r: Record| match r {
        Record::Datum(k) | Record::Dimension(k) | Record::Target(k) | Record::Tolerance(k) => k,
    };
    let at = place(record);
    for (r, _) in left {
        if core::mem::discriminant(r) == kind {
            gone |= place(*r) == at;
            before += usize::from(place(*r) < at);
        }
    }
    let k = at.checked_sub(before).filter(|_| !gone)?;
    Some(match record {
        Record::Datum(_) => Record::Datum(k),
        Record::Dimension(_) => Record::Dimension(k),
        Record::Target(_) => Record::Target(k),
        Record::Tolerance(_) => Record::Tolerance(k),
    })
}

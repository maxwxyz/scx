// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The text notes of a file (CAx-IF recommended practice 4.1 §7.4.2, Figure 77): each
//! `PROPERTY_DEFINITION` named `semantic text`, its lines the `DESCRIPTIVE_REPRESENTATION_ITEM`s
//! of its representations.
//!
//! What a note is on decides its [`NoteOn`]: the part's shape (or the part itself, as a user
//! attribute may be) is the part; a datum feature, dimension, tolerance or datum target that is
//! read is that record; any other shape aspect is its items. An aspect the file gives no items
//! is a note of the whole part: that is how several systems write their general notes.
//!
//! [`crate::pmi::read`] lists a note it cannot read as skipped. The lines and characters it reads
//! are at most a few times what the file holds, however many notes share them.

use std::collections::BTreeMap;

use scx_p21::exchange::{Exchange, Param};
use scx_p21::product::representation_params;

use super::{
    FileItem, Line, MAX_COMPOSITE_DEPTH, Note, NoteOn, Pmi, Reader, Record, Skip, Skipped, Why,
};

/// The name of the property a note is.
pub(crate) const PROPERTY: &str = "semantic text";

/// The entities a part is.
const PARTS: [&str; 2] = [
    "PRODUCT_DEFINITION",
    "PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS",
];

/// How often, on average, each line, item and character of a file may be read for its notes, and
/// how many lines and items or characters may be in any case.
const SHARED: usize = 4;
const ALWAYS: usize = 1 << 16;

/// The records read and their parts' shapes, by the entity each was read from.
#[derive(Default)]
pub(super) struct Records(BTreeMap<u64, (u64, Record)>);

impl Records {
    pub(super) fn put(&mut self, entity: u64, shape: u64, record: Record) {
        self.0.insert(entity, (shape, record));
    }
}

/// What may still be read for the notes of a file.
pub(super) struct Budget {
    /// Lines and items.
    entries: usize,
    /// Bytes of text.
    bytes: usize,
}

impl Budget {
    fn new(ex: &Exchange) -> Self {
        let texts = ex.instances().filter_map(|(_, e)| {
            let p = e.record("DESCRIPTIVE_REPRESENTATION_ITEM")?;
            Some(p.iter().filter_map(Param::as_str).map(str::len).sum())
        });
        Self {
            entries: ex.len().saturating_mul(SHARED).max(ALWAYS),
            bytes: texts
                .fold(0, usize::saturating_add)
                .saturating_mul(SHARED)
                .max(ALWAYS),
        }
    }

    pub(super) fn take(&mut self, entries: usize, bytes: usize) -> Why<()> {
        let left = |have: usize, n: usize| have.checked_sub(n).ok_or(Skip::TooManyNotes);
        self.entries = left(self.entries, entries)?;
        self.bytes = left(self.bytes, bytes)?;
        Ok(())
    }
}

/// What a file relates to its notes, gathered once.
pub(super) struct Notes<'a> {
    /// Each property's representations, in file order.
    pub(super) representations: BTreeMap<u64, Vec<u64>>,
    /// Each part's (`PRODUCT_DEFINITION`) shape.
    pub(super) shapes: BTreeMap<u64, u64>,
    /// Each frame below another to the one above it.
    uppers: BTreeMap<u64, u64>,
    /// The items of each aspect a note was on.
    items: BTreeMap<u64, Why<Vec<FileItem>>>,
    on: &'a Records,
    pub(super) budget: Budget,
}

impl Reader<'_> {
    /// Reads the file's notes onto `parts`, each on its own, once the other records are read
    /// (`on`).
    pub(super) fn notes(
        &self,
        on: &Records,
        parts: &mut BTreeMap<u64, Pmi<FileItem>>,
        skipped: &mut Vec<Skipped>,
    ) {
        let found = self.note_properties();
        if found.is_empty() {
            return;
        }
        let mut notes = self.gather_notes(on);
        for (id, definition) in found {
            match self.note(id, definition, &mut notes) {
                Ok((shape, note)) => parts.entry(shape).or_default().notes.push(note),
                Err(why) => skipped.push(Skipped { entity: id, why }),
            }
        }
    }

    /// What the file relates to its notes, the records `on` being read.
    pub(super) fn gather_notes<'a>(&self, on: &'a Records) -> Notes<'a> {
        let mut notes = Notes {
            representations: BTreeMap::new(),
            shapes: BTreeMap::new(),
            uppers: self.composites.iter().map(|c| (c.2, c.1)).collect(),
            items: BTreeMap::new(),
            on,
            budget: Budget::new(self.ex),
        };
        for (id, e) in self.ex.instances() {
            let at = |p: &[Param], k: usize| p.get(k).and_then(Param::as_ref_id);
            if let Some(p) = e.record("PROPERTY_DEFINITION_REPRESENTATION") {
                if let (Some(property), Some(rep)) = (at(p, 0), at(p, 1)) {
                    notes.representations.entry(property).or_default().push(rep);
                }
            } else if e.name() == "PRODUCT_DEFINITION_SHAPE"
                && let Some(part) = at(e.params(), 2)
            {
                notes.shapes.entry(part).or_insert(id);
            }
        }
        notes
    }

    /// Each note's property and what it is of, in file order.
    pub(super) fn note_properties(&self) -> Vec<(u64, Option<u64>)> {
        self.ex
            .instances()
            .filter_map(|(id, e)| {
                let p = e.record("PROPERTY_DEFINITION")?;
                let name = p.first().and_then(Param::as_str)?;
                name.trim()
                    .eq_ignore_ascii_case(PROPERTY)
                    .then(|| (id, p.get(2).and_then(Param::as_ref_id)))
            })
            .collect()
    }

    /// The note that property `id` of `definition` is, and its part's shape.
    fn note(
        &self,
        id: u64,
        definition: Option<u64>,
        notes: &mut Notes<'_>,
    ) -> Why<(u64, Note<FileItem>)> {
        let definition = definition.ok_or(Skip::Broken)?;
        let (shape, on) = self.note_on(definition, notes)?;
        let lines = self.lines(id, notes)?;
        Ok((shape, Note { lines, on }))
    }

    /// The lines of note `id`: the texts of its representations, in their order.
    fn lines(&self, id: u64, notes: &mut Notes<'_>) -> Why<Vec<Line>> {
        let mut lines = Vec::new();
        for rep in notes.representations.get(&id).into_iter().flatten() {
            let items = representation_params(self.get(*rep)?)
                .and_then(|p| p.get(1))
                .and_then(Param::as_list)
                .ok_or(Skip::Broken)?;
            notes.budget.take(items.len(), 0)?;
            for item in items {
                let item = item.as_ref_id().ok_or(Skip::Broken)?;
                let e = self.get(item)?;
                let Some(p) = e.record("DESCRIPTIVE_REPRESENTATION_ITEM") else {
                    continue;
                };
                // A complex instance has its name in its `REPRESENTATION_ITEM` record.
                let (name, text) = if e.is_complex() {
                    let named = e.record("REPRESENTATION_ITEM").and_then(|p| p.first());
                    (named, p.first())
                } else {
                    (p.first(), p.get(1))
                };
                let text_of =
                    |p: Option<&Param>| p.and_then(Param::as_str).unwrap_or("").to_owned();
                let bytes = |p: Option<&Param>| p.and_then(Param::as_str).map_or(0, str::len);
                notes
                    .budget
                    .take(0, bytes(name).saturating_add(bytes(text)))?;
                // Some systems keep a whole note in one item, with line breaks. Each is at least
                // a byte of its text, so the lines are within the budget; their name is not.
                for text in text_of(text).split('\n') {
                    notes.budget.take(0, bytes(name))?;
                    lines.push(Line {
                        name: text_of(name),
                        text: text.strip_suffix('\r').unwrap_or(text).to_owned(),
                    });
                }
            }
        }
        if lines.iter().all(|l| l.text.is_empty()) {
            return Err(Skip::NoText);
        }
        Ok(lines)
    }

    /// The part's shape and what of the part the entity `definition` is.
    pub(super) fn note_on(
        &self,
        definition: u64,
        notes: &mut Notes<'_>,
    ) -> Why<(u64, NoteOn<FileItem>)> {
        let e = self.get(definition)?;
        let other = || Skip::NotePlace { entity: definition };
        if e.name() == "PRODUCT_DEFINITION_SHAPE" {
            // A shape of an occurrence of a part is none of a part.
            let of = e.params().get(2).and_then(Param::as_ref_id);
            let part = of
                .and_then(|p| self.ex.get(p))
                .is_some_and(|p| PARTS.contains(&p.name()));
            return part.then_some((definition, NoteOn::Part)).ok_or_else(other);
        }
        if let Some(&shape) = notes.shapes.get(&definition)
            && PARTS.contains(&e.name())
        {
            return Ok((shape, NoteOn::Part));
        }
        // A frame below another is read with it: the record is the uppermost's.
        let mut frame = Some(definition);
        for _ in 0..=MAX_COMPOSITE_DEPTH {
            let Some(at) = frame else { break };
            if let Some(&(shape, record)) = notes.on.0.get(&at) {
                return Ok((shape, NoteOn::Record(record)));
            }
            frame = notes.uppers.get(&at).copied();
        }
        // Only a shape aspect has a part's shape in this place.
        let shape = self
            .shape(definition)
            .filter(|&s| {
                self.ex
                    .get(s)
                    .is_some_and(|s| s.has("PRODUCT_DEFINITION_SHAPE"))
            })
            .ok_or_else(other)?;
        let items = notes
            .items
            .entry(definition)
            .or_insert_with(|| self.items(definition));
        match items {
            Ok(items) => {
                notes.budget.take(items.len(), 0)?;
                Ok((shape, NoteOn::Items(items.clone())))
            }
            Err(Skip::NoItems) => Ok((shape, NoteOn::Part)),
            Err(why) => Err(why.clone()),
        }
    }
}

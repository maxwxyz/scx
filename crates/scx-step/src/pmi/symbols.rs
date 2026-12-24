// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The surface texture and weld symbols a file only draws. A drawn annotation may state its
//! text in its validation property, the `equivalent unicode string` (CAx-IF recommended
//! practice 4.1 §10.2.3.3.1); one of a symbol starts with `SRF` or `WLD`.
//!
//! [`drawn`] gives each as the [`Note`] it would be, on the features the annotation is linked to,
//! apart from the notes of [`read`](super::read): it is no `semantic text` of the file, so the
//! counts of notes do not have it. A symbol that is one too is not given twice.

use std::collections::BTreeMap;

use scx_p21::Exchange;
use scx_p21::exchange::Param;
use scx_p21::product::representation_params;

use super::notes::{Notes, Records};
use super::{FileItem, Line, NOTE_PROPERTY, Note, NoteOn, Reader, Symbol, push_new};

/// The name of the figure a drawn annotation states its text in.
const TEXT: &str = "equivalent unicode string";

/// A symbol a file only draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Its validation property (entity id).
    pub entity: u64,
    /// The part, by its `PRODUCT_DEFINITION_SHAPE`; `None` where the drawing is linked to
    /// nothing that says so.
    pub shape: Option<u64>,
    /// Its text and what it is on: every item the drawing is linked to, or the part.
    /// [`Note::symbol`] reads the text.
    pub note: Note<FileItem>,
}

/// The surface texture and weld symbols the drawn annotations of `ex` state as text, in the
/// order of their properties. One whose text or features pass what is read of a file (as for
/// notes) is not given.
#[must_use]
pub fn drawn(ex: &Exchange) -> Vec<Drawn> {
    let is_symbol = |name: Option<&Param>, text: Option<&Param>| {
        name.and_then(Param::as_str)
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(TEXT))
            && text.and_then(Param::as_str).is_some_and(Symbol::is_one)
    };
    // Few files have one, so nothing else is gathered before one is found.
    let any = ex.instances().any(|(_, e)| {
        e.record("DESCRIPTIVE_REPRESENTATION_ITEM")
            .is_some_and(|p| is_symbol(p.first(), p.get(1)))
    });
    if !any {
        return Vec::new();
    }
    // Each drawn element to what it is linked to.
    let mut links: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (_, e) in ex.instances() {
        if e.name().starts_with("DRAUGHTING_MODEL_ITEM_ASSOCIATION")
            && let (Some(to), Some(element)) = (reference(e.params(), 2), reference(e.params(), 4))
        {
            links.entry(element).or_default().push(to);
        }
    }
    let reader = Reader::new(ex);
    let none = Records::default();
    let mut notes = reader.gather_notes(&none);
    let mut out = Vec::new();
    for (id, e) in ex.instances() {
        let Some(on) = e
            .record("PROPERTY_DEFINITION")
            .and_then(|p| reference(p, 2))
        else {
            continue;
        };
        let texts: Vec<&str> = notes
            .representations
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|&rep| representation_params(ex.get(rep)?)?.get(1)?.as_list())
            .flatten()
            .filter_map(|item| {
                let p = ex
                    .get(item.as_ref_id()?)?
                    .record("DESCRIPTIVE_REPRESENTATION_ITEM")?;
                is_symbol(p.first(), p.get(1))
                    .then(|| p.get(1).and_then(Param::as_str))
                    .flatten()
            })
            .collect();
        for text in texts {
            if notes.budget.take(1, text.len()).is_err() {
                return out;
            }
            let Some((shape, on)) = reader.features(on, &links, &mut notes) else {
                continue;
            };
            out.push(Drawn {
                entity: id,
                shape,
                note: Note {
                    lines: vec![Line {
                        name: String::new(),
                        text: text.to_owned(),
                    }],
                    on,
                },
            });
        }
    }
    out
}

fn reference(p: &[Param], at: usize) -> Option<u64> {
    p.get(at).and_then(Param::as_ref_id)
}

impl Reader<'_> {
    /// The part's shape and the features the drawn element that `on` names is linked to; `None`
    /// where it draws a note of the file.
    fn features(
        &self,
        on: u64,
        links: &BTreeMap<u64, Vec<u64>>,
        notes: &mut Notes<'_>,
    ) -> Option<(Option<u64>, NoteOn<FileItem>)> {
        // The property is on the element, or on the element as the drawing has it.
        let element = self
            .ex
            .get(on)
            .and_then(|e| e.record("CHARACTERIZED_ITEM_WITHIN_REPRESENTATION"))
            .and_then(|p| p.iter().find_map(Param::as_ref_id))
            .unwrap_or(on);
        let (mut shape, mut items) = (None, Vec::new());
        for &to in links.get(&element).into_iter().flatten() {
            let note = self
                .ex
                .get(to)
                .and_then(|e| e.record("PROPERTY_DEFINITION"))
                .and_then(|p| p.first())
                .and_then(Param::as_str)
                .is_some_and(|n| n.trim().eq_ignore_ascii_case(NOTE_PROPERTY));
            if note {
                return None;
            }
            // Another link, such as to a dimension beside it, says nothing of the symbol's.
            if let Ok((of, on)) = self.note_on(to, notes) {
                shape = shape.or(Some(of));
                if let NoteOn::Items(more) = on {
                    for item in more {
                        push_new(&mut items, item);
                    }
                }
            }
        }
        let on = if items.is_empty() {
            NoteOn::Part
        } else {
            NoteOn::Items(items)
        };
        Some((shape, on))
    }
}

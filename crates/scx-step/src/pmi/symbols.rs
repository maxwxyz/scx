// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The surface texture and weld symbols a file only draws. A drawn annotation may state its
//! text in its validation property, the `equivalent unicode string` (CAx-IF recommended
//! practice 4.1 §10.2.3.3.1). It is a symbol's where the annotation's geometry is named one of
//! Table 18's [`Kind`]s, or where the text starts with `SRF` or `WLD`.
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

/// What a drawn annotation shows, of the names of RP 4.1 Table 18 (§8.4) that no other record is
/// for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// `surface roughness`.
    SurfaceRoughness,
    /// `weld symbol`.
    WeldSymbol,
    /// `general tolerance`.
    GeneralTolerance,
}

impl Kind {
    const ALL: [Self; 3] = [
        Self::SurfaceRoughness,
        Self::WeldSymbol,
        Self::GeneralTolerance,
    ];

    /// Its name in Table 18.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SurfaceRoughness => "surface roughness",
            Self::WeldSymbol => "weld symbol",
            Self::GeneralTolerance => "general tolerance",
        }
    }

    /// The kind of a name.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|k| k.name().eq_ignore_ascii_case(name))
    }

    /// The kind of a text, by its keyword.
    fn of_text(text: &str) -> Option<Self> {
        Symbol::is_one(text).then(|| {
            if text.trim_start().starts_with("SRF") {
                Self::SurfaceRoughness
            } else {
                Self::WeldSymbol
            }
        })
    }
}

/// A symbol a file only draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Its validation property (entity id).
    pub entity: u64,
    /// What it is: by its geometry's name, or else by its text.
    pub kind: Kind,
    /// The part, by its `PRODUCT_DEFINITION_SHAPE`; `None` where the drawing is linked to
    /// nothing that says so.
    pub shape: Option<u64>,
    /// Its text and what it is on: every item the drawing is linked to, or the part.
    /// [`Note::symbol`] reads the text.
    pub note: Note<FileItem>,
}

/// The surface texture, weld and general tolerance symbols the drawn annotations of `ex` state as text, in the
/// order of their properties. One whose text or features pass what is read of a file (as for
/// notes) is not given.
#[must_use]
pub fn drawn(ex: &Exchange) -> Vec<Drawn> {
    let stated = |p: &'_ [Param]| {
        p.first()
            .and_then(Param::as_str)
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(TEXT))
    };
    // Most files state none, so nothing else is gathered before one is found.
    let any = ex.instances().any(|(_, e)| {
        e.record("DESCRIPTIVE_REPRESENTATION_ITEM")
            .is_some_and(stated)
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
                if stated(p) { p.get(1)?.as_str() } else { None }
            })
            .collect();
        if texts.is_empty() {
            continue;
        }
        let element = element_of(ex, on);
        let drawn_as = drawn_kind(ex, element);
        for text in texts {
            let Some(kind) = drawn_as.or_else(|| Kind::of_text(text)) else {
                continue;
            };
            if notes.budget.take(1, text.len()).is_err() {
                return out;
            }
            let Some((shape, on)) = reader.features(element, &links, &mut notes) else {
                continue;
            };
            out.push(Drawn {
                entity: id,
                kind,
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

/// The drawn element a property of `on` is on: that, or what it is in a drawing.
fn element_of(ex: &Exchange, on: u64) -> u64 {
    ex.get(on)
        .and_then(|e| e.record("CHARACTERIZED_ITEM_WITHIN_REPRESENTATION"))
        .and_then(|p| p.iter().find_map(Param::as_ref_id))
        .unwrap_or(on)
}

/// The most annotations of a callout that are looked at for its kind; the first is to be its
/// main one (RP 4.1 §8.3.1).
const LOOKS: usize = 16;

/// The kind the geometry of the drawn `element`, a callout or an annotation, is named.
fn drawn_kind(ex: &Exchange, element: u64) -> Option<Kind> {
    let e = ex.get(element)?;
    let in_callout = |p: &[Param]| -> Vec<u64> {
        let list = p.iter().find_map(Param::as_list).unwrap_or(&[]);
        list.iter()
            .take(LOOKS)
            .filter_map(Param::as_ref_id)
            .collect()
    };
    let annotations = e
        .records()
        .iter()
        .find(|r| r.name.ends_with("DRAUGHTING_CALLOUT") && !r.params.is_empty())
        .map_or_else(|| vec![element], |r| in_callout(&r.params));
    annotations.into_iter().find_map(|a| {
        let a = ex.get(a)?;
        // A simple annotation's third is its geometry; a complex one's is its styled item's
        // second.
        let geometry = match a.record("STYLED_ITEM") {
            Some(p) if a.is_complex() => p.get(1),
            _ => a.params().get(2),
        };
        let geometry = ex.get(geometry?.as_ref_id()?)?;
        let name = geometry
            .record("REPRESENTATION_ITEM")
            .and_then(|p| p.first())
            .or_else(|| geometry.params().first());
        Kind::of(name?.as_str()?)
    })
}

impl Reader<'_> {
    /// The part's shape and the features the drawn `element` is linked to; `None`
    /// where it draws a note of the file.
    fn features(
        &self,
        element: u64,
        links: &BTreeMap<u64, Vec<u64>>,
        notes: &mut Notes<'_>,
    ) -> Option<(Option<u64>, NoteOn<FileItem>)> {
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

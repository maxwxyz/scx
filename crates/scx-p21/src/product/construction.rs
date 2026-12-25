// Written for solidcorex. Apache-2.0.
//! Which representations of a product structure hold construction geometry and not the shape
//! of a product (CAx-IF recommended practice "Supplemental Geometry" 1.3, section 5.1): a
//! `CONSTRUCTIVE_GEOMETRY_REPRESENTATION`, tied to the shape of a part by a
//! `CONSTRUCTIVE_GEOMETRY_REPRESENTATION_RELATIONSHIP`, or the tessellated kind of either.

use super::{ItemKind, ProductStructure};
use crate::exchange::Instance;

/// The representations of construction geometry.
const REPRESENTATIONS: [&str; 2] = [
    "CONSTRUCTIVE_GEOMETRY_REPRESENTATION",
    "TESSELLATED_CONSTRUCTIVE_GEOMETRY_REPRESENTATION",
];

/// The relationships that tie one to the shape it belongs to.
const RELATIONSHIPS: [&str; 2] = [
    "CONSTRUCTIVE_GEOMETRY_REPRESENTATION_RELATIONSHIP",
    "TESSELLATED_CONSTRUCTIVE_GEOMETRY_REPRESENTATION_RELATIONSHIP",
];

/// Whether `e` is a representation of construction geometry, simple or complex.
#[must_use]
pub fn is_construction(e: &Instance) -> bool {
    REPRESENTATIONS.iter().any(|n| e.has(n))
}

/// Whether `e` ties construction geometry to a shape, simple or complex.
pub(super) fn ties(e: &Instance) -> bool {
    RELATIONSHIPS.iter().any(|n| e.has(n))
}

/// The representations of `s` that hold construction geometry, ascending; `kind` says of each
/// whether [`is_construction`] holds of it.
///
/// They are those of that kind and those a relationship of construction geometry names second,
/// and what their mapped items place. A representation of a product's own shape is none: what
/// a `SHAPE_DEFINITION_REPRESENTATION` names, whatever its kind, what a relationship without a
/// transformation says is the same shape, and what the mapped items of these place.
pub(super) fn representations(s: &ProductStructure, kind: &[bool]) -> Vec<usize> {
    let is = |r: usize| kind.get(r).copied().unwrap_or(false);
    let mut same: Vec<Vec<usize>> = vec![Vec::new(); s.representations.len()];
    for (i, l) in s.links.iter().enumerate() {
        let apart = l.construction || l.transformation.is_some() || is(l.rep_1) || is(l.rep_2);
        if apart || s.placing.binary_search(&i).is_ok() {
            continue;
        }
        for (from, to) in [(l.rep_1, l.rep_2), (l.rep_2, l.rep_1)] {
            if let Some(same) = same.get_mut(from) {
                same.push(to);
            }
        }
    }
    let shapes = s.definitions.iter().flat_map(|d| d.shapes.iter().copied());
    let own = reached(s, shapes.collect(), &same, &[]);
    // A relationship written the other way round names its shape second.
    let tied = s.links.iter().filter(|l| l.construction && !is(l.rep_1));
    let tied = tied.map(|l| l.rep_2);
    let starts = (0..s.representations.len()).filter(|r| is(*r)).chain(tied);
    let construction = reached(s, starts.collect(), &[], &own);
    let marked = construction.iter().enumerate().filter(|(_, c)| **c);
    marked.map(|(r, _)| r).collect()
}

/// The representations reached from those `open`, through `same` and through mapped items, but
/// for those `but` marks.
fn reached(
    s: &ProductStructure,
    mut open: Vec<usize>,
    same: &[Vec<usize>],
    but: &[bool],
) -> Vec<bool> {
    let mut seen = vec![false; s.representations.len()];
    while let Some(r) = open.pop() {
        let (Some(seen), Some(rep)) = (seen.get_mut(r), s.representations.get(r)) else {
            continue;
        };
        if but.get(r) == Some(&true) || core::mem::replace(seen, true) {
            continue;
        }
        open.extend(same.get(r).into_iter().flatten());
        open.extend(rep.items.iter().filter_map(|i| match i.kind {
            ItemKind::Mapped { map, .. } => s.maps.get(map).map(|m| m.representation),
            _ => None,
        }));
    }
    seen
}

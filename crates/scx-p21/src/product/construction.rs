// Written for solidcorex. Apache-2.0.
//! Which representations of a product structure hold construction geometry and not the shape
//! of a product (CAx-IF recommended practice "Supplemental Geometry" 1.3, section 5.1): a
//! `CONSTRUCTIVE_GEOMETRY_REPRESENTATION`, tied to the shape of a part by a
//! `CONSTRUCTIVE_GEOMETRY_REPRESENTATION_RELATIONSHIP`, or the tessellated kind of either.

use super::ProductStructure;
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

/// What the records say of the representations of a structure (indices into them), whether or
/// not the placements they give can be read: a mapped item or a relationship left out for its
/// placement still says what its geometry is.
pub(super) struct Said {
    /// Whether [`is_construction`] holds of each.
    pub kind: Vec<bool>,
    /// The representations the mapped items of each place.
    pub maps: Vec<Vec<usize>>,
    /// Those a relationship of construction geometry names second.
    pub tied: Vec<usize>,
}

/// The representations of `s` that hold construction geometry, ascending.
///
/// They are those of that kind and those a relationship of construction geometry names second,
/// what their mapped items place, and what a relationship without a transformation says is the
/// same as one of these. A representation of a product's own shape is none: what
/// a `SHAPE_DEFINITION_REPRESENTATION` names, whatever its kind, what a relationship without a
/// transformation says is the same shape, and what the mapped items of these place.
pub(super) fn representations(s: &ProductStructure, said: &Said) -> Vec<usize> {
    let is = |r: usize| said.kind.get(r).copied().unwrap_or(false);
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
    let own = reached(&said.maps, shapes.collect(), &same, &[]);
    // One written the other way round names a product's own shape second, which `own` keeps out.
    let starts = (0..s.representations.len()).filter(|r| is(*r));
    let starts = starts.chain(said.tied.iter().copied()).collect();
    let construction = reached(&said.maps, starts, &same, &own);
    let marked = construction.iter().enumerate().filter(|(_, c)| **c);
    marked.map(|(r, _)| r).collect()
}

/// The representations reached from those `open`, through `same` and through `maps`, but
/// for those `but` marks.
fn reached(
    maps: &[Vec<usize>],
    mut open: Vec<usize>,
    same: &[Vec<usize>],
    but: &[bool],
) -> Vec<bool> {
    let mut seen = vec![false; maps.len()];
    while let Some(r) = open.pop() {
        let Some(seen) = seen.get_mut(r) else {
            continue;
        };
        if but.get(r) == Some(&true) || core::mem::replace(seen, true) {
            continue;
        }
        open.extend(same.get(r).into_iter().flatten());
        open.extend(maps.get(r).into_iter().flatten());
    }
    seen
}

// Written for solidcorex. Apache-2.0.
//! The representations a file gives one part's shape in, and which of them are alternatives.
//!
//! A part's shape is the representation its `SHAPE_DEFINITION_REPRESENTATION` names, with
//! those a relationship without a transformation says are the same shape (an exact body and its
//! tessellation often stand so side by side). A part can also be given in further shapes, one
//! `SHAPE_DEFINITION_REPRESENTATION` each, marked by a `NAME_ATTRIBUTE` of the value
//! `alternative shape representation` (CAx-IF Recommended Practices for Alternative Shapes 1.0,
//! section 5): the same part once more, coarser or simplified, under its representation's name.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_p21::product::ProductStructure;
use scx_p21::{Exchange, Param};

/// What the `NAME_ATTRIBUTE` of an alternative says.
const ALTERNATIVE: &str = "alternative shape representation";

/// One representation of a part's shape that places a body or a mesh
/// ([`ProductTree::shapes`](crate::ProductTree::shapes)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PartShape {
    /// The part (index into [`ProductTree::parts`](crate::ProductTree::parts)).
    pub part: usize,
    /// The representation (entity id).
    pub representation: u64,
    /// Its name, or that of the representation it is related to as the same shape where it
    /// has none: what a system calls the shape, such as `LOD_1`.
    pub name: Arc<str>,
    /// Whether the file marks it an alternative to the part's main shape. A part is its main
    /// shape or one of its alternatives, never both at once.
    pub alternative: bool,
}

/// The shapes marked alternatives: the `PRODUCT_DEFINITION` and the representation of each.
pub(crate) type Alternatives = BTreeSet<(u64, u64)>;

/// The alternatives of `ex`.
pub(crate) fn alternatives(ex: &Exchange, ps: &ProductStructure) -> Alternatives {
    // Only a part of two shapes or more has one beside its main shape.
    if ps.definitions.iter().all(|d| d.shapes.len() < 2) {
        return Alternatives::new();
    }
    let marked = |p: &[Param]| {
        let value = p.first()?.as_str()?.trim();
        if !value.eq_ignore_ascii_case(ALTERNATIVE) {
            return None;
        }
        let p = ex.get(p.get(1)?.as_ref_id()?)?;
        let p = p.record("SHAPE_DEFINITION_REPRESENTATION")?;
        let shape = ex.get(p.first()?.as_ref_id()?)?;
        let definition = shape.record("PRODUCT_DEFINITION_SHAPE")?.get(2)?;
        Some((definition.as_ref_id()?, p.get(1)?.as_ref_id()?))
    };
    ex.instances()
        .filter_map(|(_, e)| marked(e.record("NAME_ATTRIBUTE")?))
        .collect()
}

/// A representation of a part's shape (indices into
/// [`ProductStructure::representations`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Given {
    pub(crate) rep: usize,
    /// The one its `SHAPE_DEFINITION_REPRESENTATION` names that it is related to, or is.
    pub(crate) of: usize,
    pub(crate) alternative: bool,
}

/// The representations of definition `d`'s shapes in order: the main ones by id, then each
/// alternative with those related to it and to no shape before it. `plain` has the
/// representations each is related to as the same shape.
pub(crate) fn given(
    ps: &ProductStructure,
    d: &scx_p21::product::Definition,
    plain: &[Vec<usize>],
    alternatives: &Alternatives,
) -> Vec<Given> {
    let is_alternative = |rep: usize| {
        ps.representations
            .get(rep)
            .is_some_and(|r| alternatives.contains(&(d.entity, r.entity)))
    };
    let (others, main): (Vec<_>, Vec<_>) = d.shapes.iter().partition(|&&s| is_alternative(s));
    let mut of: BTreeMap<usize, usize> = d.shapes.iter().map(|&s| (s, s)).collect();
    let mut all = Vec::new();
    for (roots, alternative) in [(main, false), (others, true)] {
        for &root in roots {
            let from = all.len();
            let mut todo = vec![root];
            while let Some(rep) = todo.pop() {
                all.push(Given {
                    rep,
                    of: root,
                    alternative,
                });
                for &next in plain.get(rep).map_or(&[][..], Vec::as_slice) {
                    of.entry(next).or_insert_with(|| {
                        todo.push(next);
                        root
                    });
                }
            }
            if let (true, Some(own)) = (alternative, all.get_mut(from..)) {
                own.sort_unstable_by_key(|g| g.rep);
            }
        }
        if !alternative {
            all.sort_unstable_by_key(|g| g.rep);
            all.dedup_by_key(|g| g.rep);
        }
    }
    all
}

/// The shapes that place something, each once, as they are met.
#[derive(Default)]
pub(crate) struct Shapes {
    pub(crate) met: Vec<PartShape>,
    /// The place in `met` of a part's representation.
    at: BTreeMap<(usize, usize, usize), usize>,
    /// The names, by representation, so that a name many parts share is kept once.
    names: BTreeMap<usize, Arc<str>>,
}

impl Shapes {
    /// The place of `given`, a shape of part `part`.
    pub(crate) fn place(&mut self, ps: &ProductStructure, part: usize, given: Given) -> usize {
        let key = (part, given.of, given.rep);
        if let Some(&at) = self.at.get(&key) {
            return at;
        }
        let name = |rep: usize| ps.representations.get(rep).map_or("", |r| r.name.as_str());
        let named = if name(given.rep).trim().is_empty() {
            given.of
        } else {
            given.rep
        };
        let name = self
            .names
            .entry(named)
            .or_insert_with(|| name(named).into())
            .clone();
        let representation = ps.representations.get(given.rep).map_or(0, |r| r.entity);
        self.met.push(PartShape {
            part,
            representation,
            name,
            alternative: given.alternative,
        });
        let at = self.met.len() - 1;
        self.at.insert(key, at);
        at
    }
}

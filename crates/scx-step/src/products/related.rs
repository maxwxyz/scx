// Written for solidcorex. Apache-2.0.
//! Which representations a file says are one shape, found once for a file.
//!
//! A relationship without a transformation says that its two representations are the same shape,
//! and such relationships join on: in chains, in rings, and in stars. The walk of the product tree
//! asks for all of a shape at every use of a part and at every mapped item, and a file needs a few
//! bytes for a representation and few for a use. So the groups they form are found in one pass
//! over the relationships, and each question about one is answered from them.
//!
//! The order the representations of a mapped shape are walked in is that of a search from the one
//! mapped ([`Searches`]): it is made once for each representation it starts at.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};

use scx_p21::product::ProductStructure;

/// The groups of a file's representations that are one shape each, and the shapes of its
/// definitions. Representations and definitions are indices into those of the
/// [`ProductStructure`] it was made from.
pub(crate) struct Related {
    /// The representations a relationship relates each to, each once, in the order of the
    /// relationships.
    links: Vec<Vec<usize>>,
    /// The group of each representation: the least one in it.
    group: Vec<usize>,
    /// The groups of each definition's shapes, ascending.
    parts: Vec<Vec<usize>>,
    /// How many representations were looked at to answer, which the tests bound.
    #[cfg(test)]
    looked_at: AtomicUsize,
}

impl Related {
    pub(crate) fn new(ps: &ProductStructure) -> Self {
        let links = plain_links(ps);
        let mut group: Vec<Option<usize>> = vec![None; links.len()];
        let mut todo = Vec::new();
        for least in 0..links.len() {
            todo.push(least);
            while let Some(r) = todo.pop() {
                let Some(free) = group.get_mut(r).filter(|g| g.is_none()) else {
                    continue;
                };
                *free = Some(least);
                todo.extend(links.get(r).into_iter().flatten());
            }
        }
        let mut out = Self {
            links,
            group: group.into_iter().flatten().collect(),
            parts: Vec::new(),
            #[cfg(test)]
            looked_at: AtomicUsize::new(0),
        };
        let groups = |shapes: &[usize]| {
            let mut groups: Vec<usize> = shapes.iter().map(|&s| out.group(s)).collect();
            groups.sort_unstable();
            groups.dedup();
            groups
        };
        out.parts = ps.definitions.iter().map(|d| groups(&d.shapes)).collect();
        out
    }

    /// The group of `rep`: the least representation that is one shape with it.
    pub(crate) fn group(&self, rep: usize) -> usize {
        self.group.get(rep).copied().unwrap_or(rep)
    }

    /// The representations a relationship relates to `rep`.
    pub(crate) fn links(&self, rep: usize) -> &[usize] {
        self.links.get(rep).map_or(&[][..], Vec::as_slice)
    }

    /// Whether `rep` is one of the representations of the shapes of `definition`.
    pub(super) fn is_of_part(&self, rep: usize, definition: usize) -> bool {
        self.parts
            .get(definition)
            .is_some_and(|groups| groups.binary_search(&self.group(rep)).is_ok())
    }

    #[cfg(test)]
    pub(crate) fn looked_at(&self, more: usize) {
        self.looked_at.fetch_add(more, Ordering::Relaxed);
    }

    #[cfg(not(test))]
    #[allow(clippy::unused_self)]
    pub(crate) const fn looked_at(&self, _: usize) {}
}

/// The shapes a mapped item can copy: a group of [`Related`] each, or the part of one that is kept
/// apart from the rest of it, as an alternative of a part is from its main shape.
pub(super) struct Copies {
    /// The shape of each representation.
    of: Vec<usize>,
    /// The representations of each shape, ascending.
    members: Vec<Vec<usize>>,
    /// The representations of its own shape each is related to, in the order of the relationships.
    own: Vec<Vec<usize>>,
    /// Whether a search of each shape need look at its own representations only: they are joined
    /// among themselves, and no way out of the shape leads back to another of them. What a search
    /// passes outside then finds none of them, and leaves their order as it is.
    closed: Vec<bool>,
}

impl Copies {
    /// Those of `related`, two of one group kept apart where `apart` has another number for each.
    pub(super) fn new(related: &Related, apart: &[usize]) -> Self {
        let mut numbers = BTreeMap::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        let mut of = Vec::with_capacity(related.links.len());
        for rep in 0..related.links.len() {
            let new = members.len();
            let key = (related.group(rep), apart.get(rep));
            let shape = *numbers.entry(key).or_insert(new);
            if shape == new {
                members.push(Vec::new());
            }
            if let Some(all) = members.get_mut(shape) {
                all.push(rep);
            }
            of.push(shape);
        }
        let inside = |rep: usize| {
            let next = related.links(rep).iter().copied();
            next.filter(|&next| of.get(next) == of.get(rep)).collect()
        };
        let own: Vec<Vec<usize>> = (0..of.len()).map(inside).collect();
        let closed = closed(related, &of, &members, &own);
        Self {
            of,
            members,
            own,
            closed,
        }
    }

    /// The shape of `rep`.
    pub(super) fn shape(&self, rep: usize) -> usize {
        self.of.get(rep).copied().unwrap_or(usize::MAX)
    }

    /// What a mapped item of `rep` copies: it and those of its shape, ascending.
    pub(super) fn copied(&self, rep: usize) -> &[usize] {
        let members = self.members.get(self.shape(rep));
        members.map_or(&[][..], Vec::as_slice)
    }

    /// The representations of the shape of `start`, in the order a search from it finds them:
    /// those related to it, then those related to the first of these, and so on. Where the way
    /// can lead through other shapes, each relationship looked at is taken from `left`; `None`
    /// where that does not suffice.
    fn search(&self, related: &Related, start: usize, left: &mut usize) -> Option<Vec<usize>> {
        let shape = self.shape(start);
        let closed = self.closed.get(shape) == Some(&true);
        let same = self.copied(start).len();
        let mut met = vec![start];
        let mut seen = BTreeSet::from([start]);
        let mut found = vec![start];
        let mut at = 0;
        while let Some(&r) = met.get(at).filter(|_| found.len() < same) {
            at += 1;
            let next = if closed {
                self.own.get(r).map_or(&[][..], Vec::as_slice)
            } else {
                let next = related.links(r);
                *left = left.checked_sub(next.len())?;
                next
            };
            related.looked_at(next.len());
            for &next in next {
                if seen.insert(next) {
                    met.push(next);
                    if self.shape(next) == shape {
                        found.push(next);
                    }
                }
            }
        }
        Some(found)
    }
}

/// [`Copies::closed`], in one pass. Pieces of shapes that are joined inside are nodes, and the
/// relationships between them edges. A piece with one edge at most is taken away with its edge,
/// and so on. All edges of a piece that goes so are the only way between their two sides; it is
/// closed if it is all of its shape. One that stays may have a loop through it.
fn closed(
    related: &Related,
    of: &[usize],
    members: &[Vec<usize>],
    own: &[Vec<usize>],
) -> Vec<bool> {
    let mut piece: Vec<Option<usize>> = vec![None; own.len()];
    let mut pieces: Vec<Vec<usize>> = Vec::new();
    for start in 0..own.len() {
        let mut all = Vec::new();
        let mut todo = vec![start];
        while let Some(r) = todo.pop() {
            let Some(free) = piece.get_mut(r).filter(|p| p.is_none()) else {
                continue;
            };
            *free = Some(pieces.len());
            all.push(r);
            todo.extend(own.get(r).into_iter().flatten());
        }
        if !all.is_empty() {
            pieces.push(all);
        }
    }
    let outside = |piece: &[usize]| -> Vec<usize> {
        let next = piece.iter().flat_map(|&r| {
            let next = related.links(r).iter().copied();
            next.filter(move |&next| of.get(next) != of.get(r))
        });
        next.collect()
    };
    let mut edges: Vec<usize> = pieces.iter().map(|p| outside(p).len()).collect();
    let mut gone = vec![false; pieces.len()];
    let mut closed = vec![false; members.len()];
    let mut todo: Vec<usize> = (0..pieces.len()).collect();
    while let Some(p) = todo.pop() {
        let (Some(all), Some(gone)) = (pieces.get(p), gone.get_mut(p)) else {
            continue;
        };
        if *gone || edges.get(p).is_none_or(|&n| n > 1) {
            continue;
        }
        *gone = true;
        let shape = all.first().and_then(|&r| of.get(r)).copied();
        if let Some(shape) = shape
            && let Some(closed) = closed.get_mut(shape)
        {
            *closed = members.get(shape).map(Vec::len) == Some(all.len());
        }
        for next in outside(all) {
            if let Some(p) = piece.get(next).copied().flatten()
                && let Some(n) = edges.get_mut(p)
            {
                *n = n.saturating_sub(1);
                todo.push(p);
            }
        }
    }
    closed
}

/// The searches a walk has made, by the representation each starts at.
///
/// The walk bounds what they hold. It visits all that a search found before it asks for the next
/// beside it, and the visits have a limit; so what is held is at most that many representations,
/// and one search more for each level of mapped items it is in.
pub(super) struct Searches {
    made: BTreeMap<usize, Rc<[usize]>>,
    /// The relationships that searches whose way can lead through other shapes may look at yet.
    left: usize,
}

impl Searches {
    pub(super) const fn new(left: usize) -> Self {
        Self {
            made: BTreeMap::new(),
            left,
        }
    }

    /// What a mapped item of `rep` copies, in the order of a search from it. Where the work for
    /// that does not suffice, in the order of the file: all of them are there either way.
    pub(super) fn from(&mut self, related: &Related, copies: &Copies, rep: usize) -> Rc<[usize]> {
        if let Some(found) = self.made.get(&rep) {
            return Rc::clone(found);
        }
        let found = copies.search(related, rep, &mut self.left);
        if found.is_none() {
            self.left = 0;
        }
        let found: Rc<[usize]> = found.map_or_else(|| copies.copied(rep).into(), Into::into);
        self.made.insert(rep, Rc::clone(&found));
        found
    }
}

/// The representations related to each by a relationship without a transformation, each once, in
/// the order of the relationships.
fn plain_links(ps: &ProductStructure) -> Vec<Vec<usize>> {
    let mut plain: Vec<Vec<usize>> = vec![Vec::new(); ps.representations.len()];
    let mut joined: BTreeSet<(usize, usize)> = BTreeSet::new();
    // A relationship a CONTEXT_DEPENDENT_SHAPE_REPRESENTATION gives an occurrence places a
    // component; it does not say two representations are one shape, even without a
    // transformation, or where the occurrence itself was left out.
    for (i, link) in ps.links.iter().enumerate() {
        if link.transformation.is_some() || ps.placing.binary_search(&i).is_ok() {
            continue;
        }
        let (a, b) = (link.rep_1, link.rep_2);
        if a == b || a.max(b) >= plain.len() || !joined.insert((a.min(b), a.max(b))) {
            continue;
        }
        for (one, other) in [(a, b), (b, a)] {
            if let Some(l) = plain.get_mut(one) {
                l.push(other);
            }
        }
    }
    plain
}

#[cfg(test)]
mod tests;

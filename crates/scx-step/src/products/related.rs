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

    /// The `same` representations of the group of `start` that `is` has, `start` among them, in
    /// the order a search from it finds them: those related to it, then those related to the
    /// first of these, and so on. With it, how many others the search passed.
    fn search(&self, start: usize, same: usize, is: impl Fn(usize) -> bool) -> (Vec<usize>, usize) {
        let mut met = vec![start];
        let mut seen = BTreeSet::from([start]);
        let mut found = vec![start];
        let mut at = 0;
        while let Some(&r) = met.get(at).filter(|_| found.len() < same) {
            at += 1;
            let next = self.links(r);
            self.looked_at(next.len());
            for &next in next {
                if seen.insert(next) {
                    met.push(next);
                    if is(next) {
                        found.push(next);
                    }
                }
            }
        }
        let passed = met.len() - found.len();
        (found, passed)
    }

    #[cfg(test)]
    pub(crate) fn looked_at(&self, more: usize) {
        self.looked_at.fetch_add(more, Ordering::Relaxed);
    }

    #[cfg(not(test))]
    #[allow(clippy::unused_self)]
    pub(crate) const fn looked_at(&self, _: usize) {}
}

/// The searches a walk has made, by the representation each starts at.
///
/// The walk bounds what they hold. It visits all that a search found before it asks for the next
/// beside it, and the visits have a limit; so what is held is at most that many representations,
/// and one search more for each level of mapped items it is in.
#[derive(Default)]
pub(super) struct Searches(BTreeMap<usize, Rc<[usize]>>);

impl Searches {
    /// [`Related::search`] from `rep`, and how many others it passed if it was made now.
    pub(super) fn from(
        &mut self,
        related: &Related,
        rep: usize,
        (same, is): (usize, impl Fn(usize) -> bool),
    ) -> (Rc<[usize]>, usize) {
        if let Some(found) = self.0.get(&rep) {
            return (Rc::clone(found), 0);
        }
        let (found, passed) = related.search(rep, same, is);
        let found: Rc<[usize]> = found.into();
        self.0.insert(rep, Rc::clone(&found));
        (found, passed)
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

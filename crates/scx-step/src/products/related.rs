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
    /// those related to it, then those related to the first of these, and so on; and whether what
    /// is placed is as that order has it. Where the way can lead through other shapes, each
    /// relationship looked at is taken from `left`. Where that does not suffice for all, the search
    /// goes on until it has the first listing of each of `duplicates`; the rest follow in the order
    /// of the file, which then changes no placement.
    fn search(
        &self,
        related: &Related,
        start: usize,
        left: &mut Left,
        duplicates: impl FnOnce() -> Rc<Duplicates>,
    ) -> (Vec<usize>, bool) {
        let shape = self.shape(start);
        let closed = self.closed.get(shape) == Some(&true);
        let all = self.copied(start);
        let mut met = vec![start];
        let mut seen = BTreeSet::from([start]);
        let mut found = vec![start];
        let mut duplicates = Some(duplicates);
        // Once the work for all does not suffice: the duplicates, and those with no listing yet.
        let mut open: Option<(Rc<Duplicates>, BTreeSet<usize>)> = None;
        let mut certain = true;
        let mut at = 0;
        while let Some(&r) = met.get(at).filter(|_| found.len() < all.len()) {
            at += 1;
            let next = if closed {
                self.own.get(r).map_or(&[][..], Vec::as_slice)
            } else {
                let next = related.links(r);
                if let Some(more) = left.all.checked_sub(next.len()) {
                    left.all = more;
                } else {
                    left.all = 0;
                    if let Some(duplicates) = duplicates.take() {
                        let of = duplicates();
                        let mut without: BTreeSet<usize> = (0..of.count).collect();
                        for d in found.iter().flat_map(|&r| of.listed_by(r)) {
                            without.remove(d);
                        }
                        open = Some((of, without));
                    }
                    if open.as_ref().is_none_or(|(_, without)| without.is_empty()) {
                        break;
                    }
                    let Some(more) = left.duplicates.checked_sub(next.len()) else {
                        left.duplicates = 0;
                        certain = false;
                        break;
                    };
                    left.duplicates = more;
                }
                next
            };
            related.looked_at(next.len());
            for &next in next {
                if seen.insert(next) {
                    met.push(next);
                    if self.shape(next) == shape {
                        found.push(next);
                        if let Some((of, without)) = &mut open {
                            for d in of.listed_by(next) {
                                without.remove(d);
                            }
                        }
                    }
                }
            }
        }
        if found.len() < all.len() {
            found.extend(all.iter().filter(|r| !seen.contains(r)));
        }
        (found, certain)
    }
}

/// The bodies and mapped items that several representations of one shape list and do not all place
/// alike, as their length units differ: the first of the listings is the one that counts.
#[derive(Default)]
pub(super) struct Duplicates {
    count: usize,
    /// Those each representation lists, by number.
    listed: BTreeMap<usize, Vec<usize>>,
}

impl Duplicates {
    /// Those of `listings`: what is listed (entity id), by which representation, and how that
    /// places it.
    pub(super) fn new<P: PartialEq>(listings: impl Iterator<Item = (u64, usize, P)>) -> Self {
        let mut by_item: BTreeMap<u64, (Vec<usize>, P, bool)> = BTreeMap::new();
        for (item, rep, place) in listings {
            match by_item.get_mut(&item) {
                Some((reps, first, differ)) => {
                    reps.push(rep);
                    *differ |= *first != place;
                }
                None => {
                    by_item.insert(item, (vec![rep], place, false));
                }
            }
        }
        let mut out = Self::default();
        for (reps, ..) in by_item.into_values().filter(|(_, _, differ)| *differ) {
            for rep in reps {
                out.listed.entry(rep).or_default().push(out.count);
            }
            out.count += 1;
        }
        out
    }

    fn listed_by(&self, rep: usize) -> &[usize] {
        self.listed.get(&rep).map_or(&[][..], Vec::as_slice)
    }
}

/// The relationships that searches whose way can lead through other shapes may look at yet.
struct Left {
    /// For the order of all representations of a shape.
    all: usize,
    /// After that, for the first listing of each of its [`Duplicates`].
    duplicates: usize,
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
    left: Left,
    /// The duplicates of each shape they were asked of.
    duplicates: BTreeMap<usize, Rc<Duplicates>>,
}

impl Searches {
    /// None yet, with `limit` relationships to look at for all of each shape and as many for its
    /// duplicates.
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            made: BTreeMap::new(),
            left: Left {
                all: limit,
                duplicates: limit,
            },
            duplicates: BTreeMap::new(),
        }
    }

    /// What a mapped item of `rep` copies, in the order of a search from it as far as the limits
    /// let it be made ([`Copies::search`]): all of them are there either way. `false` where a
    /// duplicate can be placed as another listing than the first has it; said when the search is
    /// made. `duplicates` has those of the representations given.
    pub(super) fn from(
        &mut self,
        related: &Related,
        copies: &Copies,
        rep: usize,
        duplicates: impl FnOnce(&[usize]) -> Duplicates,
    ) -> (Rc<[usize]>, bool) {
        if let Some(found) = self.made.get(&rep) {
            return (Rc::clone(found), true);
        }
        let known = self.duplicates.entry(copies.shape(rep));
        let of = || Rc::clone(known.or_insert_with(|| Rc::new(duplicates(copies.copied(rep)))));
        let (found, certain) = copies.search(related, rep, &mut self.left, of);
        let found: Rc<[usize]> = found.into();
        self.made.insert(rep, Rc::clone(&found));
        (found, certain)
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

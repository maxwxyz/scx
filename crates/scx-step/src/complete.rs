// Written for solidcorex. Apache-2.0.
//! What the product tree does not have of a file's parts, where that may be a body: the uses of
//! parts it leaves out ([`uses`]), and which of what a shape lists brings a body ([`Bringing`]).
//! A total of bodies is one only where nothing with a body is missing.
//!
//! Solids and surface models are told apart ([`Kinds`]), as totals are of either alone.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::Exchange;
use scx_p21::exchange::Param;
use scx_p21::product::{
    BodyKind, Definition, Item, ItemKind, MAX_ASSEMBLY_DEPTH, Node, Occurrence, ProductStructure,
    representation_params,
};

use crate::products::{LackingUses, LeftOutUse, UseFault};
use crate::shapes::{Alternatives, given};
use crate::validation::is_occurrence;

/// Something of the solids, and of the surface models.
pub(crate) type Kinds<T> = [T; 2];

/// Which of the two a body of `kind` is.
pub(crate) const fn is(kind: BodyKind) -> Kinds<bool> {
    let sheet = matches!(kind, BodyKind::ShellBasedSurfaceModel);
    [!sheet, sheet]
}

/// Which representations of a file bring a body: they list one, or a mapped item that copies one
/// of a shape that does. What is not known to bring none is said to bring both kinds.
pub(crate) struct Bringing {
    /// The least of the representations each is related to as the same shape, or itself.
    related: Vec<usize>,
    /// The shape a mapped item of each representation copies, as a number.
    shape: Vec<usize>,
    /// Whether each such shape has a body.
    shapes: Vec<Kinds<bool>>,
    /// Whether each representation has.
    representations: Vec<Kinds<bool>>,
    /// The representation that a mapped item copies which did not read, where the file says.
    copies: BTreeMap<u64, usize>,
    /// The first item of a representation that is not in the file.
    absent: BTreeMap<usize, u64>,
}

impl Bringing {
    /// `plain` has the representations each is related to as the same shape, and `apart` tells
    /// the alternatives among them ([`crate::shapes::apart`]).
    pub(crate) fn new(
        ex: &Exchange,
        ps: &ProductStructure,
        plain: &[Vec<usize>],
        apart: &[usize],
    ) -> Self {
        let mut numbers: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut shape = Vec::with_capacity(plain.len());
        let related = related(plain);
        for (&related, &apart) in related.iter().zip(apart) {
            let next = numbers.len();
            shape.push(*numbers.entry((related, apart)).or_insert(next));
        }
        let mut out = Self {
            related,
            shape,
            shapes: vec![[false; 2]; numbers.len()],
            representations: vec![[false; 2]; plain.len()],
            copies: BTreeMap::new(),
            absent: BTreeMap::new(),
        };
        // The representations that list a mapped item of each shape.
        let mut listing: Vec<Vec<usize>> = vec![Vec::new(); out.shapes.len()];
        let mut bringing: Vec<(usize, Kinds<bool>)> = Vec::new();
        // An item that is not in the file is among what the structure left out.
        let whole = ps.left_out.is_empty();
        for (at, r) in ps.representations.iter().enumerate() {
            if let Some(item) = (!whole).then(|| absent(ex, r.entity)).flatten() {
                out.absent.insert(at, item);
                bringing.push((at, [true; 2]));
            }
            for item in &r.items {
                if matches!(item.kind, ItemKind::Unread(_))
                    && let Some(copied) = copied(ex, ps, item.entity)
                {
                    out.copies.insert(item.entity, copied);
                }
                match out.has(ps, item) {
                    Has::Body(kinds) => bringing.push((at, kinds)),
                    Has::Shape(shape) => {
                        if let Some(listing) = listing.get_mut(shape) {
                            listing.push(at);
                        }
                    }
                }
            }
        }
        while let Some((at, kinds)) = bringing.pop() {
            let new = newly(&mut out.representations, at, kinds);
            let Some(&shape) = out.shape.get(at) else {
                continue;
            };
            let new = newly(&mut out.shapes, shape, new);
            if new != [false; 2] {
                let listing = listing.get(shape).into_iter().flatten();
                bringing.extend(listing.map(|&at| (at, new)));
            }
        }
        out
    }

    /// Whether representation `rep` brings a body.
    pub(crate) fn representation(&self, rep: usize) -> Kinds<bool> {
        self.representations.get(rep).copied().unwrap_or_default()
    }

    /// Whether `item` of a representation does.
    pub(crate) fn item(&self, ps: &ProductStructure, item: &Item) -> Kinds<bool> {
        match self.has(ps, item) {
            Has::Body(kinds) => kinds,
            Has::Shape(shape) => self.shapes.get(shape).copied().unwrap_or_default(),
        }
    }

    /// The first item that representation `rep` lists and that is not in the file.
    pub(crate) fn absent(&self, rep: usize) -> Option<u64> {
        self.absent.get(&rep).copied()
    }

    fn has(&self, ps: &ProductStructure, item: &Item) -> Has {
        let copied = match item.kind {
            ItemKind::Body(kind) => return Has::Body(is(kind)),
            ItemKind::Mapped { map, .. } => ps.maps.get(map).map(|m| m.representation),
            ItemKind::Unread(_) => self.copies.get(&item.entity).copied(),
            _ => return Has::Body([false; 2]),
        };
        let shape = copied.and_then(|rep| self.shape.get(rep));
        shape.map_or(Has::Body([true; 2]), |&shape| Has::Shape(shape))
    }

    /// Whether each definition brings a body, in its main shape or by what it places: what only
    /// an alternative of it has is in no total. `plain` is as in [`Self::new`].
    fn definitions(
        &self,
        ps: &ProductStructure,
        plain: &[Vec<usize>],
        alternatives: &Alternatives,
    ) -> Vec<Kinds<bool>> {
        // By the least of those related.
        let mut shapes = vec![[false; 2]; self.related.len()];
        for (&least, &kinds) in self.related.iter().zip(&self.representations) {
            newly(&mut shapes, least, kinds);
        }
        let mut parents: Vec<Vec<usize>> = vec![Vec::new(); ps.definitions.len()];
        for o in &ps.occurrences {
            if let Some(parents) = parents.get_mut(o.child) {
                parents.push(o.parent);
            }
        }
        let marked: BTreeSet<u64> = alternatives.iter().map(|&(d, _)| d).collect();
        let main = |d: &Definition| {
            let mut own = [[false; 2]];
            if marked.contains(&d.entity) {
                // Its alternatives may be among those related to its main shape.
                let all = given(ps, d, plain, alternatives).into_iter();
                for g in all.filter(|g| !g.alternative) {
                    newly(&mut own, 0, self.representation(g.rep));
                }
            } else {
                for least in d.shapes.iter().filter_map(|&s| self.related.get(s)) {
                    newly(&mut own, 0, shapes.get(*least).copied().unwrap_or_default());
                }
            }
            let [own] = own;
            own
        };
        let own = ps.definitions.iter().map(main).enumerate();
        let mut todo: Vec<(usize, Kinds<bool>)> = own.collect();
        let mut brings = vec![[false; 2]; ps.definitions.len()];
        while let Some((d, kinds)) = todo.pop() {
            let new = newly(&mut brings, d, kinds);
            if new != [false; 2] {
                let parents = parents.get(d).into_iter().flatten();
                todo.extend(parents.map(|&parent| (parent, new)));
            }
        }
        brings
    }
}

/// Sets `kinds` in `known` at `at`; those of them that were not.
fn newly(known: &mut [Kinds<bool>], at: usize, kinds: Kinds<bool>) -> Kinds<bool> {
    let Some([solids, sheets]) = known.get_mut(at) else {
        return [false; 2];
    };
    let new = |known: &mut bool, is: bool| is && !core::mem::replace(known, true);
    let [solid, sheet] = kinds;
    [new(solids, solid), new(sheets, sheet)]
}

/// What an item of a representation has of bodies.
enum Has {
    /// These, or they may be.
    Body(Kinds<bool>),
    /// Those of the shape of this number.
    Shape(usize),
}

/// The least of the representations each is related to, directly or by others, as the same shape.
fn related(plain: &[Vec<usize>]) -> Vec<usize> {
    let mut least: Vec<Option<usize>> = vec![None; plain.len()];
    for start in 0..plain.len() {
        let mut todo = vec![start];
        while let Some(rep) = todo.pop() {
            if let Some(free) = least.get_mut(rep).filter(|l| l.is_none()) {
                *free = Some(start);
                todo.extend(plain.get(rep).into_iter().flatten());
            }
        }
    }
    let least = least.into_iter().enumerate();
    least.map(|(at, l)| l.unwrap_or(at)).collect()
}

/// The first item that representation `#rep` lists and that is not in the file.
fn absent(ex: &Exchange, rep: u64) -> Option<u64> {
    let items = representation_params(ex.get(rep)?)?.get(1)?.as_list()?;
    let mut items = items.iter().filter_map(Param::as_ref_id);
    items.find(|&item| ex.get(item).is_none())
}

/// The representation that mapped item `#item`, which did not read, copies.
fn copied(ex: &Exchange, ps: &ProductStructure, item: u64) -> Option<usize> {
    let map = ex.get(item)?.params().get(1)?.as_ref_id()?;
    let map = ex.get(map).filter(|m| m.name() == "REPRESENTATION_MAP")?;
    let rep = map.params().get(1)?.as_ref_id()?;
    let at = ps.representations.binary_search_by_key(&rep, |r| r.entity);
    at.ok()
}

/// The uses that are not among `nodes`, what `ps` expands to, by the node of the definition they
/// are in. `plain` and `alternatives` tell the parts' main shapes ([`given`]).
pub(crate) fn uses(
    ex: &Exchange,
    ps: &ProductStructure,
    nodes: &[Node],
    bringing: &Bringing,
    plain: &[Vec<usize>],
    alternatives: &Alternatives,
) -> Vec<LackingUses> {
    let mut placed: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for n in nodes {
        if let Some((parent, o)) = n.parent.zip(n.occurrence)
            && let Some(placed) = placed.get_mut(parent)
        {
            placed.push(o);
        }
    }
    let all = within(ps, |_| true);
    let short = |(instance, node): (usize, &Node)| {
        let all = all.get(node.definition).map_or(0, Vec::len);
        let placed = placed.get(instance).map_or(0, Vec::len);
        (placed < all).then_some(instance)
    };
    let short: Vec<usize> = nodes.iter().enumerate().filter_map(short).collect();
    if short.is_empty() {
        return Vec::new();
    }
    // Those counted, and those that bring a body of a kind, apart: the first of each that is
    // missing is then found among as many as are not, and one more.
    let brings = bringing.definitions(ps, plain, alternatives);
    let brings = |o: &Occurrence| brings.get(o.child).copied().unwrap_or_default();
    let counted = within(ps, |o| is_occurrence(ex, o.entity));
    let mut counts = vec![false; ps.occurrences.len()];
    for &o in counted.iter().flatten() {
        if let Some(counts) = counts.get_mut(o) {
            *counts = true;
        }
    }
    let solids = within(ps, |o| brings(o)[0]);
    let sheets = within(ps, |o| brings(o)[1]);
    let lacking = |instance: usize| {
        let node = nodes.get(instance)?;
        let placed = placed.get(instance)?;
        let first = |of: &[Vec<usize>]| {
            let mut uses = of.get(node.definition)?.iter();
            let &o = uses.find(|o| placed.binary_search(o).is_err())?;
            let o = ps.occurrences.get(o)?;
            Some(LeftOutUse {
                occurrence: o.entity,
                why: fault(nodes, instance, o.child),
            })
        };
        let there = placed.iter().filter(|&&o| counts.get(o) == Some(&true));
        let all = counted.get(node.definition).map_or(0, Vec::len);
        Some(LackingUses {
            instance,
            counted: first(&counted),
            number: all.saturating_sub(there.count()),
            solids: first(&solids),
            sheets: first(&sheets),
        })
    };
    let some = |l: &LackingUses| [l.counted, l.solids, l.sheets] != [None; 3];
    short.into_iter().filter_map(lacking).filter(some).collect()
}

/// The uses in each definition that `keep` is true of, in order.
fn within(ps: &ProductStructure, keep: impl Fn(&Occurrence) -> bool) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); ps.definitions.len()];
    for (at, o) in ps.occurrences.iter().enumerate() {
        if let Some(uses) = out.get_mut(o.parent).filter(|_| keep(o)) {
            uses.push(at);
        }
    }
    out
}

/// Why `child` is not below node `at` ([`ProductStructure::instances`]).
fn fault(nodes: &[Node], at: usize, child: usize) -> UseFault {
    let up = |n: &&Node| n.parent.and_then(|p| nodes.get(p));
    let mut above = 0;
    for node in std::iter::successors(nodes.get(at), up) {
        if node.definition == child {
            return UseFault::Cyclic;
        }
        above += 1;
    }
    if above > MAX_ASSEMBLY_DEPTH {
        UseFault::TooDeep
    } else {
        UseFault::TooMany
    }
}

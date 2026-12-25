// Written for solidcorex. Apache-2.0.
//! Which products of a file are layers, and the product structure without them. A layer hangs on
//! its table by the records an assembly is built of, so the assembly's walk would take it for a
//! part.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::Exchange;
use scx_p21::product::{self, ItemKind, ProductStructure};
use scx_p21::units::Units;

use super::graph::{Graph, Role, any_table, role};
use super::read::part_of;
use crate::report::ImportWarning;

/// `ps` without the plies, cores, laminates and stock materials of the file's laminate tables,
/// their occurrences and the faults of those. A product stays that is also a component of a part
/// or, where laminates are made of one another in a loop, that nothing outside the loop uses.
///
/// The representations of layers alone keep their place and list nothing: the bodies in them are
/// no part's, and a body a part lists too is read in the part's own representation.
///
/// A file with no table keeps `ps` as it is. The warning says what is left out.
pub(crate) fn without_layers(
    ex: &Exchange,
    ps: ProductStructure,
) -> (ProductStructure, Option<ImportWarning>) {
    if !any_table(ex) {
        return (ps, None);
    }
    let graph = Graph::new(ex);
    if graph.tables.is_empty() {
        // The table is in a section whose id an earlier one takes.
        return (ps, None);
    }
    let w = Walk { ex, graph: &graph };
    let (mut layers, loose) = w.layers(&ps);
    w.add_materials(&mut layers, &ps);
    let (_, representations) = w.representations(&ps, &layers);
    let warning = ImportWarning::PliesNotParts {
        tables: graph.tables.iter().map(|t| t.0).collect(),
        definitions: ps
            .definitions
            .iter()
            .map(|d| d.entity)
            .filter(|d| layers.contains(d))
            .collect(),
    };
    let ps = w.filtered(ps, &layers, &loose, &representations);
    (ps, Some(warning))
}

/// Where the parts' shapes end and the layers' begin, as the import has it: what is read as a
/// layer's is what the import leaves out, no more and no less.
#[derive(Default)]
pub(super) struct Border {
    /// The representations of parts.
    pub parts: BTreeSet<u64>,
    /// The representations of layers that list bodies.
    pub bodies: BTreeSet<u64>,
}

pub(super) fn border(ex: &Exchange, graph: &Graph<'_>, assume: Option<Units>) -> Border {
    let Ok(ps) = product::read_assuming(ex, assume) else {
        return Border::default();
    };
    let w = Walk { ex, graph };
    let (layers, _) = w.layers(&ps);
    let (parts, mut bodies) = w.representations(&ps, &layers);
    bodies.retain(|id| {
        let at = ps.representations.binary_search_by_key(id, |r| r.entity);
        let rep = at.ok().and_then(|r| ps.representations.get(r));
        rep.is_some_and(|r| r.items.iter().any(|i| matches!(i.kind, ItemKind::Body(_))))
    });
    Border { parts, bodies }
}

struct Walk<'a> {
    ex: &'a Exchange,
    graph: &'a Graph<'a>,
}

impl Walk<'_> {
    fn role(&self, id: u64) -> Option<Role> {
        self.ex.get(id).and_then(role)
    }

    /// Adds to `reached` every definition below `from`: what each uses, and the layers of a
    /// laminate among them. `from` itself is added only where the walk leads back to it.
    fn below(&self, from: u64, reached: &mut BTreeSet<u64>) {
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            let tables = self.graph.made_from.get(&at).into_iter().flatten();
            let tables = tables
                .map(|&(_, t)| t)
                .filter(|&t| !matches!(self.role(t), Some(Role::Plain) | None));
            let used = self.graph.used_by(at).iter().map(|u| u.child);
            for d in tables.chain(used) {
                if reached.insert(d) {
                    next.push(d);
                }
            }
        }
    }

    /// The definitions that are layers and no parts, and those of a loop that stay parts.
    fn layers(&self, ps: &ProductStructure) -> (BTreeSet<u64>, BTreeSet<u64>) {
        let tables = || self.graph.tables.iter().map(|t| t.0);
        // Everything a table uses, at any depth: the parts laminates are made for among it.
        let mut all = BTreeSet::new();
        let mut next: Vec<u64> = tables().collect();
        while let Some(at) = next.pop() {
            for u in self.graph.used_by(at) {
                if all.insert(u.child) {
                    next.push(u.child);
                }
            }
        }
        // From the parts no table uses, down.
        let (mut reached, mut loose) = (BTreeSet::new(), BTreeSet::new());
        let owners: Vec<(u64, Option<u64>)> = tables()
            .map(|t| (t, part_of(self.ex, self.graph, t)))
            .collect();
        for &(t, owner) in &owners {
            if owner.is_none_or(|o| !all.contains(&o)) && reached.insert(t) {
                self.below(t, &mut reached);
            }
        }
        // What is left is in a loop, or below one: its first part stays.
        for &(t, owner) in &owners {
            if let Some(o) = owner
                && !reached.contains(&t)
                && !reached.contains(&o)
            {
                loose.insert(o);
                reached.insert(t);
                self.below(t, &mut reached);
            }
        }
        let mut layers = all;
        layers.retain(|d| self.role(*d) == Some(Role::Plain) && !loose.contains(d));
        // A layer that is also a component of a part is one, and so is what it is built of.
        let entity = |i: usize| ps.definitions.get(i).map(|d| d.entity);
        let ends = |o: &product::Occurrence| Some((entity(o.parent)?, entity(o.child)?));
        let mut components: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        let mut next = Vec::new();
        for (parent, child) in ps.occurrences.iter().filter_map(ends) {
            components.entry(parent).or_default().push(child);
            if !layers.contains(&parent) {
                next.push(child);
            }
        }
        while let Some(d) = next.pop() {
            if layers.remove(&d) {
                next.extend(components.get(&d).into_iter().flatten());
            }
        }
        (layers, loose)
    }

    /// Adds the stock materials: products made into layers, or of a stock material's category,
    /// that are made into nothing else, have no shape and are in no assembly.
    fn add_materials(&self, layers: &mut BTreeSet<u64>, ps: &ProductStructure) {
        let mut assembled = BTreeSet::new();
        for o in &ps.occurrences {
            for d in [o.parent, o.child] {
                assembled.extend(ps.definitions.get(d).map(|d| d.entity));
            }
        }
        let made_into = |m: u64| self.graph.made_into.get(&m).map_or(&[][..], Vec::as_slice);
        let materials: Vec<u64> = ps
            .definitions
            .iter()
            .filter(|d| {
                let of = d.product.and_then(|p| ps.products.get(p));
                let categories = of.and_then(|p| self.graph.categories.get(&p.entity));
                let stock = categories.is_some_and(|c| c.stock);
                let made = made_into(d.entity);
                (stock || !made.is_empty())
                    && !assembled.contains(&d.entity)
                    && !self.graph.made_from.contains_key(&d.entity)
                    && self.graph.shapes_of(d.entity).next().is_none()
                    && made
                        .iter()
                        .all(|d| layers.contains(d) || self.role(*d) == Some(Role::PercentagePly))
            })
            .map(|d| d.entity)
            .collect();
        layers.extend(materials);
    }

    /// The representations (entity ids) of the parts, and those that show `layers`, tables or
    /// sequences and no part.
    fn representations(
        &self,
        ps: &ProductStructure,
        layers: &BTreeSet<u64>,
    ) -> (BTreeSet<u64>, BTreeSet<u64>) {
        // Each representation's plain relations and the representations it maps.
        let n = ps.representations.len();
        let mut related: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, l) in ps.links.iter().enumerate() {
            if l.transformation.is_none() && ps.placing.binary_search(&i).is_err() {
                for (a, b) in [(l.rep_1, l.rep_2), (l.rep_2, l.rep_1)] {
                    if let Some(r) = related.get_mut(a) {
                        r.push(b);
                    }
                }
            }
        }
        let index = |id: u64| {
            ps.representations
                .binary_search_by_key(&id, |r| r.entity)
                .ok()
        };
        let mapped = |at: usize| {
            let items = ps
                .representations
                .get(at)
                .into_iter()
                .flat_map(|r| &r.items);
            items.filter_map(|i| match i.kind {
                ItemKind::Mapped { map, .. } => ps.maps.get(map).map(|m| m.representation),
                _ => None,
            })
        };
        let mut parts: BTreeSet<usize> = BTreeSet::new();
        for d in &ps.definitions {
            if !layers.contains(&d.entity) {
                parts.extend(&d.shapes);
            }
        }
        let structural =
            self.graph.shapes.keys().filter(|d| {
                layers.contains(d) || !matches!(self.role(**d), Some(Role::Plain) | None)
            });
        let mut hidden: BTreeSet<usize> = structural
            .flat_map(|&d| self.graph.shapes_of(d))
            .filter_map(|(_, rep)| index(rep))
            .filter(|r| !parts.contains(r))
            .collect();
        // A part's shape goes on through its relations up to a layer's own representation, and
        // through every mapped item; a layer's goes on the same way up to a part's.
        let mut next: Vec<usize> = parts.iter().copied().collect();
        while let Some(at) = next.pop() {
            for &r in related.get(at).into_iter().flatten() {
                if !hidden.contains(&r) && parts.insert(r) {
                    next.push(r);
                }
            }
            for r in mapped(at) {
                if parts.insert(r) {
                    hidden.remove(&r);
                    next.push(r);
                }
            }
        }
        let mut next: Vec<usize> = hidden.iter().copied().collect();
        while let Some(at) = next.pop() {
            for r in related
                .get(at)
                .into_iter()
                .flatten()
                .copied()
                .chain(mapped(at))
            {
                if !parts.contains(&r) && hidden.insert(r) {
                    next.push(r);
                }
            }
        }
        let entities = |of: BTreeSet<usize>| {
            let of = of.into_iter().filter_map(|r| ps.representations.get(r));
            of.map(|r| r.entity).collect()
        };
        (entities(parts), entities(hidden))
    }

    /// `ps` without `layers`; those of `loose` become roots.
    fn filtered(
        &self,
        ps: ProductStructure,
        layers: &BTreeSet<u64>,
        loose: &BTreeSet<u64>,
        representations: &BTreeSet<u64>,
    ) -> ProductStructure {
        let mut out = ps;
        // Links between a part's shape and a layer's say where the layer lies, not that the two
        // are one shape.
        let hidden = |r: usize| {
            out.representations
                .get(r)
                .is_some_and(|r| representations.contains(&r.entity))
        };
        let keep: Vec<bool> = out
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| {
                l.transformation.is_some()
                    || out.placing.binary_search(&i).is_ok()
                    || hidden(l.rep_1) == hidden(l.rep_2)
            })
            .collect();
        let links = renumbered(&keep);
        let link = |l: &usize| links.get(*l).copied().flatten();
        retain(&mut out.links, &keep);
        out.placing = out.placing.iter().filter_map(link).collect();
        for r in &mut out.representations {
            if representations.contains(&r.entity) {
                r.items.clear();
            }
        }
        for o in &mut out.occurrences {
            o.placements = o.placements.iter().filter_map(link).collect();
        }
        let keep: Vec<bool> = out
            .definitions
            .iter()
            .map(|d| !layers.contains(&d.entity))
            .collect();
        let definitions = renumbered(&keep);
        let definition = |d: usize| definitions.get(d).copied().flatten();
        let mut roots: BTreeSet<usize> = out.roots.iter().filter_map(|&d| definition(d)).collect();
        for (i, d) in out.definitions.iter().enumerate() {
            if loose.contains(&d.entity) {
                roots.extend(definition(i));
            }
        }
        out.roots = roots.into_iter().collect();
        retain(&mut out.definitions, &keep);
        out.occurrences = out
            .occurrences
            .into_iter()
            .filter_map(|mut o| {
                o.parent = definition(o.parent)?;
                o.child = definition(o.child)?;
                Some(o)
            })
            .collect();
        // What a table, a sequence or a layer uses is no occurrence the assembly lacks; what a
        // part uses is, whatever it names.
        let of_layers: BTreeSet<u64> = self
            .graph
            .below
            .iter()
            .flat_map(|(parent, used)| used.iter().map(move |u| (*parent, u)))
            .filter(|(parent, _)| {
                layers.contains(parent) || !matches!(self.role(*parent), Some(Role::Plain) | None)
            })
            .map(|(_, u)| u.entity)
            .collect();
        out.left_out
            .retain(|e| e.id().is_none_or(|id| !of_layers.contains(&id)));
        out
    }
}

/// The new index of each entry kept.
fn renumbered(keep: &[bool]) -> Vec<Option<usize>> {
    let mut n = 0;
    keep.iter()
        .map(|&k| {
            let at = k.then_some(n);
            n += usize::from(k);
            at
        })
        .collect()
}

fn retain<T>(all: &mut Vec<T>, keep: &[bool]) {
    let mut keep = keep.iter();
    all.retain(|_| keep.next().copied().unwrap_or(true));
}

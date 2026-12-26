// Written for solidcorex. Apache-2.0.
//! Placement looks (ISO 10303-46). The path names relationships, the product tree names
//! usages. A relationship may be used twice, and an inner usage can have many parents.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::product::{self, ItemKind, ProductStructure, representation_params};
use scx_p21::{Exchange, Instance, Param};

use super::{Long, Presentation, Style, surface};
use crate::callouts::{definition_of, refs};
use crate::products::Related;

pub(super) const OVERRIDE: &str = "CONTEXT_DEPENDENT_OVER_RIDING_STYLED_ITEM";

/// What one placement changes about one shared item.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct OccurrenceStyle {
    /// Its own surface look. A visibility assignment alone keeps the definition's colour.
    pub style: Option<Style>,
    /// An invisibility of the placement. Fully transparent is still distinct from hidden.
    pub hidden: bool,
}

pub(super) fn by_context<'a>(
    ex: &'a Exchange,
    list: Option<&'a Param>,
) -> impl Iterator<Item = u64> + 'a {
    refs(list).filter(move |&id| {
        ex.get(id)
            .is_some_and(|e| e.has("PRESENTATION_STYLE_BY_CONTEXT"))
    })
}

struct Context {
    path: Vec<u64>,
    assignments: Vec<u64>,
    complete: bool,
}

#[derive(Default)]
pub(super) struct Pending {
    styles: BTreeMap<u64, Context>,
    pub(super) visibility: Vec<u64>,
}

impl Pending {
    /// Keep a scoped style out of the definition map, even if its path later proves unusable.
    pub(super) fn collect(&mut self, ex: &Exchange, id: u64, e: &Instance) -> bool {
        let p = e.params();
        let assignments: Vec<_> = by_context(ex, p.get(1)).collect();
        let (path, complete) = if e.name() == OVERRIDE {
            let path: Vec<_> = refs(p.get(4)).collect();
            let complete = p
                .get(4)
                .and_then(Param::as_list)
                .is_some_and(|v| v.len() == path.len());
            (path, complete)
        } else if let Some(&first) = assignments.first() {
            let context = |a| ex.get(a)?.params().get(1)?.as_ref_id();
            let one = context(first);
            (
                one.into_iter().collect(),
                assignments.iter().all(|&a| context(a) == one),
            )
        } else {
            return false;
        };
        self.styles.insert(
            id,
            Context {
                path,
                assignments,
                complete,
            },
        );
        true
    }

    pub(super) fn apply(
        self,
        ex: &Exchange,
        long: &mut Long,
        out: &mut Presentation,
    ) -> BTreeSet<u64> {
        let mut used = BTreeSet::new();
        if self.styles.is_empty() && self.visibility.is_empty() {
            return used;
        }
        // View-local overrides belong to the saved view, including its invisibility.
        let mut in_view = BTreeSet::new();
        for (_, e) in ex.instances().filter(|(_, e)| e.has("DRAUGHTING_MODEL")) {
            in_view.extend(refs(representation_params(e).and_then(|p| p.get(1))));
        }
        let target = |id| {
            let e = ex.get(id).filter(|e| e.name().ends_with("STYLED_ITEM"))?;
            e.params().get(2)?.as_ref_id()
        };
        let hidden = self
            .visibility
            .iter()
            .filter_map(|&id| ex.get(id))
            .flat_map(|e| refs(e.params().first()));
        let wanted = self
            .styles
            .keys()
            .copied()
            .chain(hidden)
            .filter(|id| !in_view.contains(id))
            .filter_map(target)
            .collect();
        let paths = Paths::new(ex, &wanted);
        let mut groups = BTreeMap::<(Vec<u64>, u64), Vec<u64>>::new();
        for (&id, context) in &self.styles {
            if in_view.contains(&id) {
                continue;
            }
            if context.complete
                && let Some(item) = target(id)
                && let Some(path) = paths.resolve(&context.path, item)
            {
                groups.entry((path, item)).or_default().push(id);
            } else {
                out.unresolved.insert(id, context.path.clone());
            }
        }
        for ((path, item), ids) in groups {
            // A chain of overrides is ordered by its references. Two independent ends
            // are ambiguous: neither may win on the strength of its record number.
            if let Some(id) = last(ex, &ids, item)
                && let Some(e) = ex.get(id)
            {
                let style = surface(ex, long, e.params().get(1));
                let hidden = out.invisible.contains(&id);
                if style.is_some() || hidden {
                    let look = OccurrenceStyle { style, hidden };
                    out.occurrences.entry(path).or_default().insert(item, look);
                    for i in ids {
                        used.insert(i);
                        if let Some(c) = self.styles.get(&i) {
                            used.extend(&c.assignments);
                        }
                    }
                    continue;
                }
            }
            for i in ids {
                if let Some(c) = self.styles.get(&i) {
                    out.unresolved.insert(i, c.path.clone());
                }
            }
        }
        for id in self.styles.keys().filter(|id| !in_view.contains(*id)) {
            out.invisible.remove(id);
        }
        for id in self.visibility {
            let Some(e) = ex.get(id) else { continue };
            let p = e.params();
            let path: Vec<_> = p.get(1).and_then(Param::as_ref_id).into_iter().collect();
            // Validate the entire list before hiding anything. A scoped target must
            // be on this path as well, never on a sibling's path or in a saved view.
            let resolve = |param: &Param| {
                let named = param.as_ref_id()?;
                let item = target(named)?;
                let at = paths.resolve(&path, item)?;
                if let Some(c) = self.styles.get(&named)
                    && (!used.contains(&named) || paths.resolve(&c.path, item)? != at)
                {
                    return None;
                }
                Some((at, item))
            };
            let list = p.first().and_then(Param::as_list).unwrap_or_default();
            if !list.is_empty()
                && let Some(all) = list.iter().map(resolve).collect::<Option<Vec<_>>>()
            {
                for (at, item) in all {
                    let items = out.occurrences.entry(at).or_default();
                    items
                        .entry(item)
                        .or_insert(OccurrenceStyle {
                            style: None,
                            hidden: true,
                        })
                        .hidden = true;
                }
                used.insert(id);
            } else {
                out.unresolved.insert(id, path);
            }
        }
        used
    }
}

/// A single connected chain ending at an item's base, or at an unspecified base.
fn last(ex: &Exchange, ids: &[u64], item: u64) -> Option<u64> {
    let previous = |i| ex.get(i)?.params().get(3)?.as_ref_id();
    let replaced: BTreeSet<_> = ids.iter().copied().filter_map(previous).collect();
    let &end = ids.iter().find(|i| !replaced.contains(*i))?;
    let mut at = end;
    let mut count = 1;
    while let Some(parent) = previous(at) {
        if ids.binary_search(&parent).is_err() {
            let base = ex.get(parent)?;
            if !matches!(base.name(), "STYLED_ITEM" | "OVER_RIDING_STYLED_ITEM")
                || base.params().get(2)?.as_ref_id()? != item
            {
                return None;
            }
            break;
        }
        count += 1;
        if count > ids.len() {
            return None;
        }
        at = parent;
    }
    (count == ids.len()).then_some(end)
}

/// Each relationship names at most one usage. Keep the error where two claim it.
/// Groups are representations joined without a placement, as in the assembly reader.
#[derive(Default)]
struct Paths {
    steps: BTreeMap<u64, Option<usize>>,
    products: ProductStructure,
    shapes: BTreeMap<usize, BTreeSet<usize>>,
    items: BTreeMap<u64, BTreeSet<usize>>,
}

impl Paths {
    fn bind(&mut self, id: u64, usage: usize) {
        let step = self.steps.entry(id).or_insert(Some(usage));
        if *step != Some(usage) {
            *step = None;
        }
    }

    // perf: only for files with scoped styles. Index the usages and shape groups once.
    // Neither repeated subassemblies nor their Cartesian product are expanded.
    fn new(ex: &Exchange, wanted: &BTreeSet<u64>) -> Self {
        let mut paths = Self::default();
        if wanted.is_empty() {
            return paths;
        }
        let Ok(ps) = product::read(ex) else {
            return paths;
        };
        for (i, o) in ps
            .occurrences
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_placement())
        {
            paths.bind(o.entity, i);
            for link in o.placements.iter().filter_map(|&k| ps.links.get(k)) {
                paths.bind(link.entity, i);
            }
        }
        if paths.steps.is_empty() {
            return paths;
        }
        for (id, e) in ex.instances() {
            let p = e.params();
            let at = |k: usize| p.get(k)?.as_ref_id();
            if e.name() == "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION"
                && let Some(i) = at(0).and_then(|r| paths.steps.get(&r).copied().flatten())
                && at(1).and_then(|s| definition_of(ex, s))
                    == ps.occurrences.get(i).map(|o| o.entity)
            {
                paths.bind(id, i);
            }
            // Older presentations identify a usage by a representation of its shape.
            if e.name() == "SHAPE_DEFINITION_REPRESENTATION"
                && let Some(usage) = at(0).and_then(|s| definition_of(ex, s))
                && let Some(&Some(i)) = paths.steps.get(&usage)
                && let Some(rep) = at(1)
            {
                paths.bind(rep, i);
            }
        }
        let related = Related::new(|id| ex.get(id), &ps);
        for (k, d) in ps.definitions.iter().enumerate() {
            paths
                .shapes
                .insert(k, d.shapes.iter().map(|&r| related.own_group(r)).collect());
        }
        // Styling a body needs no inspection of its shells. For a face, find the
        // shapes that carry it without retaining an index of all the other faces.
        let faces = wanted
            .iter()
            .filter_map(|&id| ex.get(id))
            .any(|e| e.has("ADVANCED_FACE") || e.has("FACE_SURFACE"));
        let mut checked = BTreeSet::new();
        for (k, rep) in ps.representations.iter().enumerate() {
            let group = related.own_group(k);
            if wanted.contains(&rep.entity) {
                paths.items.entry(rep.entity).or_default().insert(group);
            }
            for item in &rep.items {
                if wanted.contains(&item.entity) {
                    paths.items.entry(item.entity).or_default().insert(group);
                }
                if faces
                    && let ItemKind::Body(kind) = &item.kind
                    && checked.insert((group, item.entity))
                    && let Ok((_, shells)) =
                        crate::skeleton::body(ex, item.entity, *kind, crate::ClosedModels::Surfaces)
                {
                    for face in shells.into_iter().flat_map(|s| s.faces) {
                        if wanted.contains(&face.entity) {
                            paths.items.entry(face.entity).or_default().insert(group);
                        }
                    }
                }
            }
        }
        paths.products = ps;
        paths
    }

    fn resolve(&self, context: &[u64], item: u64) -> Option<Vec<u64>> {
        let mut path = Vec::new();
        let mut part = None;
        let mut seen = BTreeSet::new();
        for id in context {
            let o = self.products.occurrences.get((*self.steps.get(id)?)?)?;
            let follows = match part {
                None => self.products.roots.binary_search(&o.parent).is_ok(),
                Some(parent) => o.parent == parent,
            };
            if !follows || !seen.insert(o.parent) {
                return None;
            }
            path.push(o.entity);
            part = Some(o.child);
        }
        let part = part?;
        let shapes = self.shapes.get(&part)?;
        let items = self.items.get(&item)?;
        (!seen.contains(&part) && !shapes.is_disjoint(items)).then_some(path)
    }
}

// Written for solidcorex. Apache-2.0.
//! The read of the tables: first every table's chain, then what its entries are.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::exchange::Exchange;

use super::graph::{Graph, Role, any_table, definition, items, plain, representation, role, text};
use super::orientation::{self, Orientation, item_name, one_of};
use super::shape::{Geometry, Links, Unsaid, angle, length, measure};
use super::{
    BaseSurface, Composites, Fault, LaminateTable, MAX_LINKS, Material, Ply, PlyKind, Sequence,
    Shape, ShapeKind, TableFault, TableKind, UnreadKind,
};
use crate::ReadOptions;
use crate::material::{self, Target};

/// How deep a laminate's thickness is followed through the laminates in it: as deep as an
/// assembly.
const MAX_NESTED: usize = scx_p21::product::MAX_ASSEMBLY_DEPTH;

/// The composite data `ex` has: every table that can be followed with its plies, what cannot
/// be followed, and what is not read ([`Composites`]). `opts` gives the units of a context that
/// names none, as for [`read`](crate::read); without them the geometry in such a context is
/// [`Composites::unread`].
///
/// Nothing here fails, and a file with no table costs one walk of its instances.
#[must_use]
pub fn read(ex: &Exchange, opts: &ReadOptions) -> Composites {
    if !any_table(ex) {
        return Composites::default();
    }
    let graph = Graph::new(ex);
    let mut r = Reading {
        ex,
        graph: &graph,
        geometry: Geometry::new(ex, opts),
        links: Links(MAX_LINKS),
        out: Composites::default(),
        unread: Unsaid::default(),
        plies: BTreeMap::new(),
        rosettes: BTreeMap::new(),
        materials: BTreeMap::new(),
        stated: stated_materials(ex),
        attached: graph
            .properties
            .values()
            .flatten()
            .map(|p| p.representation)
            .collect(),
    };
    // Every zone's chain first: its occurrences join plies, which would otherwise look like the
    // pieces of one another.
    let mut chained = BTreeSet::new();
    let mut chains = Vec::new();
    for &(id, role) in &graph.tables {
        match role {
            Role::Table(kind) => match r.chain(id, kind, &mut chained) {
                Ok(chain) => chains.push((id, kind, chain)),
                Err(why) => r.out.faults.push(TableFault { table: id, why }),
            },
            Role::OldTable(name) => r.unread.say(id, UnreadKind::OldTable(name)),
            _ => r.unread.say(id, UnreadKind::Smeared),
        }
    }
    for (id, kind, chain) in chains {
        r.table(id, kind, chain);
    }
    r.pieces(&chained);
    r.finish()
}

/// The part table `#id` describes: the definition made from it, else the only other plain one
/// of its formation.
pub(super) fn part_of(ex: &Exchange, graph: &Graph<'_>, id: u64) -> Option<u64> {
    let plain = |d: &u64| ex.get(*d).and_then(role) == Some(Role::Plain);
    let made = graph.made_into.get(&id).map_or(&[][..], Vec::as_slice);
    made.iter().copied().find(plain).or_else(|| {
        let formation = definition(ex.get(id)?).get(2)?.as_ref_id()?;
        let mut of = graph.of_formation.get(&formation)?.iter().copied();
        let only = of.find(plain)?;
        of.find(plain).is_none().then_some(only)
    })
}

/// The material each definition states as a property of its own: its name and density.
fn stated_materials(ex: &Exchange) -> BTreeMap<u64, (Option<String>, Option<f64>)> {
    material::read(ex)
        .into_iter()
        .filter_map(|s| match s.target {
            Target::Definition(d) => Some((d, (s.name, s.density))),
            Target::Items { .. } => None,
        })
        .collect()
}

/// One layer as the chain gives it: its sequence, and the definitions in it.
struct Layer {
    sequence: Option<u64>,
    entries: Vec<u64>,
}

struct Reading<'a> {
    ex: &'a Exchange,
    graph: &'a Graph<'a>,
    geometry: Geometry<'a>,
    links: Links,
    out: Composites,
    unread: Unsaid,
    /// The index of each definition, basis and material read.
    plies: BTreeMap<u64, usize>,
    rosettes: BTreeMap<u64, Option<usize>>,
    materials: BTreeMap<u64, usize>,
    stated: BTreeMap<u64, (Option<String>, Option<f64>)>,
    /// The representations a property gives.
    attached: BTreeSet<u64>,
}

impl Reading<'_> {
    fn role(&self, id: u64) -> Option<Role> {
        self.ex.get(id).and_then(role)
    }

    /// The layers of table `#id`, and into `chained` the occurrences that join a zone's plies.
    fn chain(
        &mut self,
        id: u64,
        kind: TableKind,
        chained: &mut BTreeSet<u64>,
    ) -> Result<Vec<Layer>, Fault> {
        match kind {
            TableKind::Ply | TableKind::CompositeAssembly => self.sequences(id),
            TableKind::Thickness => self.zone(id, chained),
            TableKind::Percentage => {
                let mut entries = Vec::new();
                for u in self.graph.used_by(id) {
                    if !self.links.one() {
                        return Err(Fault::TooMany);
                    }
                    self.role(u.child).ok_or(Fault::Missing {
                        occurrence: u.entity,
                    })?;
                    entries.push(u.child);
                }
                Ok(if entries.is_empty() {
                    Vec::new()
                } else {
                    vec![Layer {
                        sequence: None,
                        entries,
                    }]
                })
            }
        }
    }

    /// The chain of sequences below table `#id`.
    fn sequences(&mut self, id: u64) -> Result<Vec<Layer>, Fault> {
        let mut layers: Vec<Layer> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut at = id;
        loop {
            let mut next: Option<(u64, u64)> = None;
            let mut entries = Vec::new();
            for u in self.graph.used_by(at) {
                if !self.links.one() {
                    return Err(Fault::TooMany);
                }
                match self.role(u.child) {
                    None => {
                        return Err(Fault::Missing {
                            occurrence: u.entity,
                        });
                    }
                    Some(Role::Sequence) if next.is_none_or(|(_, n)| n == u.child) => {
                        next = Some((u.entity, u.child));
                    }
                    Some(Role::Sequence) => return Err(Fault::Branches { at }),
                    Some(_) if at == id => {
                        return Err(Fault::NoSequence {
                            occurrence: u.entity,
                        });
                    }
                    Some(_) => entries.push(u.child),
                }
            }
            if at != id {
                layers.push(Layer {
                    sequence: Some(at),
                    entries,
                });
            }
            let Some((occurrence, sequence)) = next else {
                return Ok(layers);
            };
            if !seen.insert(sequence) {
                return Err(Fault::Loops { occurrence });
            }
            at = sequence;
        }
    }

    /// The chain of plies below zone `#id`. Where an occurrence from the table carries the
    /// table's own description, so does every one of its chain (the practice's figure 9).
    fn zone(&mut self, id: u64, chained: &mut BTreeSet<u64>) -> Result<Vec<Layer>, Fault> {
        let zone = self.ex.get(id).map_or("", |e| text(definition(e), 1));
        let graph = self.graph;
        let marked = !zone.is_empty() && graph.used_by(id).iter().any(|u| u.description == zone);
        let mut layers = Vec::new();
        let mut seen = BTreeSet::new();
        let mut at = id;
        loop {
            let mut next = None;
            for u in graph.used_by(at) {
                if !self.links.one() {
                    return Err(Fault::TooMany);
                }
                if marked && u.description != zone {
                    continue;
                }
                if next.is_some_and(|(_, n)| n != u.child) {
                    return Err(Fault::Branches { at });
                }
                chained.insert(u.entity);
                next = Some((u.entity, u.child));
            }
            let Some((occurrence, ply)) = next else {
                return Ok(layers);
            };
            if self.role(ply).is_none() {
                return Err(Fault::Missing { occurrence });
            }
            if !seen.insert(ply) {
                return Err(Fault::Loops { occurrence });
            }
            layers.push(Layer {
                sequence: None,
                entries: vec![ply],
            });
            at = ply;
        }
    }

    fn table(&mut self, id: u64, kind: TableKind, chain: Vec<Layer>) {
        let sequences = chain
            .into_iter()
            .map(|l| Sequence {
                entity: l.sequence,
                name: l
                    .sequence
                    .and_then(|s| self.ex.get(s))
                    .map_or("", |e| text(definition(e), 0))
                    .to_owned(),
                entries: l
                    .entries
                    .into_iter()
                    .map(|d| self.ply(d, kind == TableKind::Percentage))
                    .collect(),
            })
            .collect();
        let graph = self.graph;
        let mut rosettes: Vec<usize> = graph
            .properties_of(id)
            .iter()
            .filter_map(|p| self.rosette(p.representation))
            .collect();
        rosettes.sort_unstable();
        rosettes.dedup();
        let thickness = self.thickness(id).filter(|_| kind == TableKind::Percentage);
        let mut shapes = self.shapes(id);
        let base_surface = self.base_surface(&mut shapes);
        let own = self.ex.get(id).map_or_default(definition);
        self.out.tables.push(LaminateTable {
            entity: id,
            part: part_of(self.ex, self.graph, id),
            kind,
            name: text(own, 0).to_owned(),
            description: text(own, 1).to_owned(),
            sequences,
            thickness,
            base_surface,
            shapes,
            rosettes,
        });
    }

    /// Takes the base surface out of a table's shapes: the one whose aspect is named so, else
    /// the one whose surface is.
    fn base_surface(&self, shapes: &mut Vec<Shape>) -> Option<BaseSurface> {
        let named = |s: &Shape| {
            s.surfaces.iter().any(|(id, _)| {
                self.ex
                    .get(*id)
                    .is_some_and(|e| plain(item_name(e)) == "base surface")
            })
        };
        let at = shapes
            .iter()
            .position(|s| s.kind == ShapeKind::BaseSurface && !s.surfaces.is_empty())
            .or_else(|| shapes.iter().position(named))?;
        let s = shapes.remove(at);
        let (entity, surface) = s.surfaces.into_iter().next()?;
        Some(BaseSurface {
            entity,
            surface,
            side: s.directions.first().copied(),
        })
    }

    /// The shapes of definition `#d`.
    fn shapes(&mut self, d: u64) -> Vec<Shape> {
        let graph = self.graph;
        let mut out = Vec::new();
        for (aspect, rep) in graph.shapes_of(d) {
            // A whole shape is often a frame, its bodies in a representation related to it.
            let more: Vec<u64> = if aspect.is_none() {
                graph
                    .related
                    .get(&rep)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|r| !self.attached.contains(r) && self.links.one())
                    .collect()
            } else {
                Vec::new()
            };
            out.extend(
                self.geometry
                    .shape(aspect, rep, &more, &mut self.links, &mut self.unread),
            );
        }
        out
    }

    /// The index of basis `#id`, read once; `None` for a representation that is none.
    fn rosette(&mut self, id: u64) -> Option<usize> {
        if let Some(&r) = self.rosettes.get(&id) {
            return r;
        }
        let mut unread = Vec::new();
        let read = orientation::rosette(self.ex, self.graph, &mut self.geometry, id, &mut unread);
        for u in unread {
            self.unread.say(u.entity, u.what);
        }
        let at = read.map(|r| {
            self.out.rosettes.push(r);
            self.out.rosettes.len() - 1
        });
        self.rosettes.insert(id, at);
        at
    }

    /// The measure items of the plain representations of `#d` that `value` reads, each with the
    /// names it goes by. A shape's or an angle's are not among them.
    fn measures(
        &self,
        d: u64,
        value: impl Fn(&Exchange, &scx_p21::Instance) -> Option<f64>,
    ) -> Vec<(String, f64)> {
        let mut found = Vec::new();
        for p in self.graph.properties_of(d) {
            let Some(rep) = self.ex.get(p.representation) else {
                continue;
            };
            let named = representation(rep).map_or("", |r| text(r, 0));
            for item in items(rep).filter_map(|i| self.ex.get(i)) {
                if let Some(v) = value(self.ex, item) {
                    let names = format!("{} {named} {}", item_name(item), p.name);
                    found.push((names.to_ascii_lowercase(), v));
                }
            }
        }
        found
    }

    /// The thickness definition `#d` states (mm).
    fn thickness(&mut self, d: u64) -> Option<f64> {
        let mut found = self.measures(d, length);
        found.retain(|(_, v)| *v >= 0.0);
        let thickness = one_of(&found, "thickness");
        if thickness.is_none() && !found.is_empty() {
            self.unread.say(d, UnreadKind::Thickness);
        }
        thickness
    }

    /// The index of the ply, core or laminate `#d`, read once.
    fn ply(&mut self, d: u64, percentage: bool) -> usize {
        if let Some(&p) = self.plies.get(&d) {
            return p;
        }
        let graph = self.graph;
        let (product, name) = self.product(d);
        let categories = self.categories(product);
        let role = self.role(d);
        let is = |n: &str| categories.iter().any(|c| c == n);
        let mut table = matches!(role, Some(Role::Table(_))).then_some(d);
        let mut material = None;
        for source in graph.sources(d) {
            match self.role(source) {
                Some(Role::Table(_)) => table = table.or(Some(source)),
                Some(Role::Plain) if material.is_none() => {
                    material = Some(self.material(source));
                }
                Some(Role::Plain) => self.unread.say(source, UnreadKind::OtherMaterial),
                _ => {}
            }
        }
        if material.is_none() && self.stated.contains_key(&d) {
            material = Some(self.material(d));
        }
        // A percentage ply is a definition of the part's own product: its name is its own.
        let own = self.ex.get(d).map_or("", |e| text(definition(e), 0));
        let name = if percentage && !own.is_empty() {
            own.to_owned()
        } else {
            name
        };
        let kind = if percentage || role == Some(Role::PercentagePly) {
            PlyKind::Percentage
        } else if is("processed core") {
            PlyKind::Core
        } else if is("filament laminate") {
            PlyKind::FilamentLaminate
        } else if table.is_some() || is("ply laminate") || is("composite assembly") {
            PlyKind::Laminate
        } else {
            PlyKind::Ply
        };
        let shapes = self.shapes(d);
        let bevelled = || {
            shapes
                .iter()
                .find(|s| {
                    self.ex
                        .get(s.representation)
                        .is_some_and(|e| e.has("BEVELED_SHEET_REPRESENTATION"))
                })
                .and_then(|s| s.length)
        };
        let height = bevelled().filter(|_| kind == PlyKind::Core);
        let thickness = self.thickness(d).or(height);
        let percentage =
            one_of(&self.measures(d, ratio), "percentage").filter(|_| kind == PlyKind::Percentage);
        let orientations = self.orientations(d);
        self.out.plies.push(Ply {
            definition: d,
            kind,
            name,
            material,
            thickness,
            percentage,
            orientations,
            shapes,
            table,
            pieces: Vec::new(),
        });
        let at = self.out.plies.len() - 1;
        self.plies.insert(d, at);
        at
    }

    /// The angles of definition `#d`, one for each basis its angle representations are related
    /// to.
    fn orientations(&mut self, d: u64) -> Vec<Orientation> {
        let graph = self.graph;
        let mut out = Vec::new();
        let mut said = BTreeSet::new();
        for p in graph.properties_of(d) {
            let id = p.representation;
            let Some(rep) = self
                .ex
                .get(id)
                .filter(|e| e.has("PLY_ANGLE_REPRESENTATION"))
            else {
                continue;
            };
            let Some((name, angle)) = items(rep)
                .filter_map(|i| self.ex.get(i))
                .find_map(|e| Some((item_name(e), angle(self.ex, e)?)))
            else {
                continue;
            };
            let name = if name.is_empty() {
                representation(rep).map_or("", |r| text(r, 0))
            } else {
                name
            };
            let mut say = |rosette| {
                if said.insert((id, rosette)) {
                    out.push(Orientation {
                        entity: id,
                        name: name.to_owned(),
                        angle,
                        rosette,
                    });
                }
            };
            let bases = graph.bases.get(&id).map_or(&[][..], Vec::as_slice);
            let mut any = false;
            for &basis in bases {
                if !self.links.one() {
                    break;
                }
                if let Some(r) = self.rosette(basis) {
                    say(Some(r));
                    any = true;
                }
            }
            if !any {
                say(None);
            }
        }
        out
    }

    /// The product of definition `#d` and the name it goes by.
    fn product(&self, d: u64) -> (Option<u64>, String) {
        let product = || {
            let formation = definition(self.ex.get(d)?).get(2)?.as_ref_id()?;
            self.ex.get(formation)?.params().get(2)?.as_ref_id()
        };
        let product = product();
        let p = product
            .and_then(|p| self.ex.get(p)?.record("PRODUCT"))
            .unwrap_or_default();
        let name = if text(p, 1).is_empty() {
            text(p, 0)
        } else {
            text(p, 1)
        };
        (product, name.to_owned())
    }

    fn categories(&self, product: Option<u64>) -> Vec<String> {
        product
            .and_then(|p| self.graph.categories.get(&p))
            .into_iter()
            .flatten()
            .map(|c| plain(c))
            .collect()
    }

    /// The index of the material `#d`, read once.
    fn material(&mut self, d: u64) -> usize {
        if let Some(&m) = self.materials.get(&d) {
            return m;
        }
        let (product, name) = self.product(d);
        let (stated, density) = self.stated.get(&d).cloned().unwrap_or_default();
        let id = product
            .and_then(|p| self.ex.get(p)?.record("PRODUCT"))
            .map_or("", |p| text(p, 0));
        // The category that says which stock material it is, not that it is a part.
        let category = product
            .and_then(|p| self.graph.categories.get(&p))
            .into_iter()
            .flatten()
            .find(|c| !matches!(plain(c).as_str(), "part" | "ply" | ""));
        // A ply that states its material as a property is not itself the material.
        let own = self.graph.sources(d).is_empty() && !self.graph.made_into.contains_key(&d);
        self.out.materials.push(Material {
            definition: d,
            id: id.to_owned(),
            name: match stated {
                Some(s) if own || name.is_empty() => s,
                _ => name,
            },
            category: category.copied().unwrap_or("").to_owned(),
            density,
        });
        let at = self.out.materials.len() - 1;
        self.materials.insert(d, at);
        at
    }

    /// Fills in the pieces of every ply and core read so far, by the occurrences below it that
    /// are not in `chained`.
    fn pieces(&mut self, chained: &BTreeSet<u64>) {
        let graph = self.graph;
        for at in 0..self.out.plies.len() {
            let Some(p) = self.out.plies.get(at) else {
                continue;
            };
            if p.kind == PlyKind::Laminate {
                continue;
            }
            let whole = p.definition;
            let mut seen = BTreeSet::from([whole]);
            let mut found = Vec::new();
            let mut next = vec![graph.used_by(whole).iter()];
            while let Some(level) = next.last_mut() {
                let Some(u) = level.next() else {
                    next.pop();
                    continue;
                };
                if !self.links.one() {
                    break;
                }
                if chained.contains(&u.entity) || !matches!(self.role(u.child), Some(Role::Plain)) {
                    continue;
                }
                if !seen.insert(u.child) {
                    self.unread.say(u.entity, UnreadKind::PiecesLoop);
                    continue;
                }
                found.push(self.ply(u.child, false));
                next.push(graph.used_by(u.child).iter());
            }
            if let Some(p) = self.out.plies.get_mut(at) {
                p.pieces = found;
            }
        }
    }

    /// The thickness of each table from those of its entries, and the result.
    fn finish(mut self) -> Composites {
        let mut known = vec![Known::No; self.out.tables.len()];
        for t in 0..self.out.tables.len() {
            thickness(&self.out, t, 0, &mut known);
        }
        for (t, k) in self.out.tables.iter_mut().zip(known) {
            t.thickness = match k {
                Known::As(thickness) => thickness,
                Known::No => None,
            };
        }
        self.out.unread = self.unread.unread;
        self.out.unread.sort_by_key(|u| u.entity);
        self.out
    }
}

/// The number a ratio measure states.
fn ratio(_: &Exchange, e: &scx_p21::Instance) -> Option<f64> {
    let (_, kind, value, _) = measure(e)?;
    kind.ends_with("RATIO_MEASURE").then_some(value)
}

/// Whether a table's thickness is worked out, and to what.
#[derive(Clone, Copy)]
enum Known {
    No,
    As(Option<f64>),
}

/// The thickness of table `t` of `c`, kept in `known` once worked out. A table met again on its
/// own way down has none.
fn thickness(c: &Composites, t: usize, depth: usize, known: &mut [Known]) -> Option<f64> {
    if let Some(Known::As(k)) = known.get(t) {
        return *k;
    }
    let table = c.tables.get(t)?;
    if let Some(k) = known.get_mut(t) {
        *k = Known::As(None);
    }
    let layer = |s: &Sequence, known: &mut [Known]| {
        let mut thickest = None;
        for &p in &s.entries {
            let p = c.plies.get(p)?;
            let own = if let Some(of) = p.table.filter(|_| p.thickness.is_none()) {
                let of = c.tables.binary_search_by_key(&of, |t| t.entity).ok()?;
                if depth >= MAX_NESTED {
                    return None;
                }
                thickness(c, of, depth + 1, known)?
            } else {
                p.thickness?
            };
            thickest = Some(thickest.map_or(own, |t: f64| t.max(own)));
        }
        thickest
    };
    let sum = if table.kind == TableKind::Percentage {
        table.thickness
    } else if table.sequences.is_empty() {
        None
    } else {
        table
            .sequences
            .iter()
            .try_fold(0.0, |sum, s| Some(sum + layer(s, known)?))
    };
    if let Some(k) = known.get_mut(t) {
        *k = Known::As(sum);
    }
    sum
}

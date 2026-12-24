// Written for solidcorex. Apache-2.0.
//! What an attribute is on (the recommended practice's section 6): the definition of its
//! property, followed to a part, an occurrence, the items of a shape aspect or a PMI record.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_p21::exchange::{Exchange, Instance, ORIENTED_FACE_DEPTH, Param};
use scx_p21::product::{body_kind, representation_params};

use super::{Reason, property, reference, text};

/// The most entities followed from a PMI record to its part: a tolerance on a dimension of an
/// aspect of a part's shape needs five.
const MAX_STEPS: usize = 8;

/// The items an aspect may list in all, for each entity of the file. An aspect lists an item once,
/// and an attribute needs five entities of its own, so only a file of attributes that each repeat
/// a long list passes it.
const ITEMS_PER_ENTITY: usize = 4;

/// What an attribute is on. Every entity id is the file's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum On {
    /// A part: its `PRODUCT_DEFINITION`, as [`Part::definition`](crate::Part::definition).
    Part(u64),
    /// One occurrence of a part: its `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, as
    /// [`Use::entity`](crate::Use::entity), or the entity that names one further down
    /// (`SPECIFIED_HIGHER_USAGE_OCCURRENCE`, `MULTI_LEVEL_REFERENCE_DESIGNATOR`).
    Occurrence(u64),
    /// Some of a part's geometry.
    Shape {
        /// The part (its `PRODUCT_DEFINITION`), where the file says it.
        definition: Option<u64>,
        /// The `SHAPE_ASPECT`.
        aspect: u64,
        /// The items the aspect names, each once, in the file's order; empty where it names
        /// none.
        items: Arc<[Item]>,
    },
    /// A record of a part's PMI: a dimension, a tolerance, a datum, its feature or its target.
    Pmi {
        /// The part (its `PRODUCT_DEFINITION`), where the file says it.
        definition: Option<u64>,
        /// The record.
        entity: u64,
    },
}

impl On {
    /// The part or the occurrence that holds the attribute, where the file says it.
    pub(super) const fn holder(&self) -> Option<u64> {
        match self {
            Self::Part(id) | Self::Occurrence(id) => Some(*id),
            Self::Shape { definition, .. } | Self::Pmi { definition, .. } => *definition,
        }
    }
}

/// An item of a part's geometry that an attribute is on (entity id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A face: the `ADVANCED_FACE` or `FACE_SURFACE`.
    Face(u64),
    /// An edge: the `EDGE_CURVE`.
    Edge(u64),
    /// A vertex: the `VERTEX_POINT`.
    Vertex(u64),
    /// A body: a solid, a surface model, or a shell of one.
    Body(u64),
    /// Anything else, such as a set of curves or a point.
    Other(u64),
}

impl Item {
    /// Its entity.
    const fn id(self) -> u64 {
        let (Self::Face(id) | Self::Edge(id) | Self::Vertex(id) | Self::Body(id) | Self::Other(id)) =
            self;
        id
    }
}

/// How the file's shape aspects name their items.
#[derive(Default)]
struct Aspects {
    /// Aspect to the items its usages name, in id order.
    usages: BTreeMap<u64, Vec<u64>>,
    /// Aspect to the representations of its shape, in id order.
    shapes: BTreeMap<u64, Vec<u64>>,
    /// Aspect to the aspects it relates to.
    related: BTreeMap<u64, Vec<u64>>,
    /// The aspects whose items [`crate::material::read`] finds: a representation of a property of
    /// the aspect lists them.
    represented: BTreeSet<u64>,
}

/// What the description of a shape aspect says it is, besides a place on the part.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Described {
    /// A geometric set that only the writing program reads.
    GeometricSet,
    /// The place of a note.
    Note,
    /// Nothing of these.
    Other,
}

/// Follows a property's definition to what the attribute is on.
pub(super) struct Targets<'a> {
    ex: &'a Exchange,
    /// Gathered at the first aspect asked for.
    aspects: Option<Aspects>,
    /// The items of each aspect asked for.
    items: BTreeMap<u64, Arc<[Item]>>,
    /// What each aspect asked for is by its description, looked through once: many attributes may
    /// share it.
    described: BTreeMap<u64, Described>,
    /// The items and aspects that may still be looked at.
    looks: usize,
}

impl<'a> Targets<'a> {
    pub(super) fn new(ex: &'a Exchange) -> Self {
        Self {
            ex,
            aspects: None,
            items: BTreeMap::new(),
            described: BTreeMap::new(),
            looks: ex.len().saturating_mul(ITEMS_PER_ENTITY),
        }
    }

    /// What a property of `#id` is on.
    pub(super) fn on(&mut self, id: u64) -> Result<On, Reason> {
        let mut at = id;
        // Itself, or the entity whose shape it is.
        for _ in 0..2 {
            let e = self.ex.get(at).ok_or(Reason::Dangling { entity: at })?;
            if is_definition(e) {
                return Ok(On::Part(at));
            }
            if is_occurrence(e) {
                return Ok(On::Occurrence(at));
            }
            if let Some(p) = e.record("PRODUCT_DEFINITION_SHAPE") {
                at = reference(p, 2).ok_or(Reason::NotOnAPart { entity: at })?;
                continue;
            }
            if is_pmi(e) {
                return Ok(On::Pmi {
                    definition: self.definition(at),
                    entity: at,
                });
            }
            let Some(described) = self.described(at) else {
                break;
            };
            if described == Described::GeometricSet {
                return Err(Reason::GeometricSet);
            }
            return Ok(On::Shape {
                definition: self.definition(at),
                aspect: at,
                items: self.items(at)?,
            });
        }
        Err(Reason::NotOnAPart { entity: at })
    }

    /// Whether [`crate::material::read`] reads a material of shape aspect `#id`.
    pub(super) fn is_represented(&mut self, id: u64) -> bool {
        let ex = self.ex;
        self.aspects
            .get_or_insert_with(|| Aspects::new(ex))
            .represented
            .contains(&id)
    }

    /// Whether `#id` is the shape aspect of a note.
    pub(super) fn is_note(&mut self, id: u64) -> bool {
        self.described(id) == Some(Described::Note)
    }

    /// What shape aspect `#id` is by its description; `None` where it is no aspect.
    fn described(&mut self, id: u64) -> Option<Described> {
        let p = self.ex.get(id).and_then(aspect)?;
        Some(*self.described.entry(id).or_insert_with(|| {
            let says = text(p, 1).trim();
            if says.eq_ignore_ascii_case("catia geometric set") {
                Described::GeometricSet
            } else if says.eq_ignore_ascii_case("note") {
                Described::Note
            } else {
                Described::Other
            }
        }))
    }

    /// The part number of part `#definition`: its `PRODUCT`'s id.
    pub(super) fn part_number(&self, definition: u64) -> Option<&'a str> {
        let formation = reference(self.ex.get(definition)?.params(), 2)?;
        let product = reference(self.ex.get(formation)?.params(), 2)?;
        self.ex.get(product)?.record("PRODUCT")?.first()?.as_str()
    }

    /// The part whose shape aspect or PMI record `#id` is.
    fn definition(&self, id: u64) -> Option<u64> {
        let mut at = id;
        for _ in 0..MAX_STEPS {
            let e = self.ex.get(at)?;
            if is_definition(e) {
                return Some(at);
            }
            // The entity it is of: a tolerance's toleranced aspect, an aspect's shape, a
            // relationship's first aspect, a size's, a shape's definition. A size that is an aspect
            // too, a datum feature, applies to itself.
            at = if let Some(p) = e.record("GEOMETRIC_TOLERANCE") {
                reference(p, 3)
            } else if let Some(p) = e
                .record("SHAPE_ASPECT")
                .or_else(|| e.record("SHAPE_ASPECT_RELATIONSHIP"))
            {
                reference(p, 2)
            } else if let Some(p) = e.record("DIMENSIONAL_SIZE") {
                reference(p, 0)
            } else if e.name().ends_with("_TOLERANCE") {
                reference(e.params(), 3)
            } else if matches!(e.name(), "ANGULAR_SIZE" | "DIMENSIONAL_SIZE_WITH_PATH") {
                reference(e.params(), 0)
            } else {
                reference(e.params(), 2)
            }?;
        }
        None
    }

    /// The items of shape aspect `#id`: those its usages and its shape's representations name,
    /// or, for one with none that is made of others, theirs.
    fn items(&mut self, id: u64) -> Result<Arc<[Item]>, Reason> {
        if let Some(items) = self.items.get(&id) {
            return Ok(Arc::clone(items));
        }
        let ex = self.ex;
        let aspects = self.aspects.get_or_insert_with(|| Aspects::new(ex));
        let looks = &mut self.looks;
        let mut look = || match looks.checked_sub(1) {
            Some(left) => {
                *looks = left;
                Ok(())
            }
            None => Err(Reason::Shared),
        };
        let mut items = Vec::new();
        // Each item with the oriented uses it was named through.
        let mut listed = BTreeSet::new();
        let mut list = |items: &mut Vec<Item>, id| {
            if listed.insert(id) {
                let item = kind(ex, id);
                if item.id() == id || listed.insert(item.id()) {
                    items.push(item);
                }
            }
        };
        let mut seen = BTreeSet::from([id]);
        let mut left = vec![id];
        while let Some(at) = left.pop() {
            look()?;
            // Whether it names items, those listed before among them.
            let mut own = false;
            for &item in aspects.usages.get(&at).into_iter().flatten() {
                look()?;
                own = true;
                list(&mut items, item);
            }
            for rep in aspects.shapes.get(&at).into_iter().flatten() {
                look()?;
                let named = ex
                    .get(*rep)
                    .and_then(representation_params)
                    .and_then(|p| p.get(1))
                    .and_then(Param::as_list);
                for item in named.unwrap_or(&[]).iter().filter_map(Param::as_ref_id) {
                    look()?;
                    own = true;
                    list(&mut items, item);
                }
            }
            if !own && ex.get(at).is_some_and(is_composite) {
                // Last in, first out: pushed in reverse, they are read in the file's order.
                for &part in aspects.related.get(&at).into_iter().flatten().rev() {
                    look()?;
                    if seen.insert(part) {
                        left.push(part);
                    }
                }
            }
        }
        let items: Arc<[Item]> = items.into();
        self.items.insert(id, Arc::clone(&items));
        Ok(items)
    }
}

impl Aspects {
    fn new(ex: &Exchange) -> Self {
        let mut out = Self::default();
        for (_, e) in ex.in_id_order().iter() {
            let p = e.params();
            match e.name() {
                "GEOMETRIC_ITEM_SPECIFIC_USAGE" | "ITEM_IDENTIFIED_REPRESENTATION_USAGE" => {
                    let Some(aspect) = reference(p, 2) else {
                        continue;
                    };
                    let named = out.usages.entry(aspect).or_default();
                    // One item, or a set of them (typed: ISO 10303-21 §12.1.8, or bare).
                    let item = match p.get(4) {
                        Some(Param::Typed { value, .. }) => Some(&**value),
                        item => item,
                    };
                    match item {
                        Some(Param::List(items)) => {
                            named.extend(items.iter().filter_map(Param::as_ref_id));
                        }
                        Some(item) => named.extend(item.as_ref_id()),
                        None => {}
                    }
                }
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    // Of a property of the aspect or, in older files, of the aspect itself.
                    let (Some(of), Some(rep)) = (reference(p, 0), reference(p, 1)) else {
                        continue;
                    };
                    let aspect = ex
                        .get(of)
                        .and_then(property)
                        .map_or(Some(of), |p| reference(p, 2));
                    let Some(aspect) = aspect else { continue };
                    out.shapes.entry(aspect).or_default().push(rep);
                    let of_property = ex.get(of).is_some_and(|e| e.has("PROPERTY_DEFINITION"));
                    let first = ex
                        .get(rep)
                        .and_then(representation_params)
                        .and_then(|p| p.get(1)?.as_list()?.first()?.as_ref_id());
                    if of_property
                        && first.is_some()
                        && ex.get(aspect).is_some_and(|e| e.has("SHAPE_ASPECT"))
                    {
                        out.represented.insert(aspect);
                    }
                }
                "SHAPE_ASPECT_RELATIONSHIP" => {
                    if let (Some(whole), Some(part)) = (reference(p, 2), reference(p, 3))
                        && !ex.get(part).is_some_and(|e| e.has("DATUM"))
                    {
                        out.related.entry(whole).or_default().push(part);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// Whether `e` is a part: a product's definition.
fn is_definition(e: &Instance) -> bool {
    e.has("PRODUCT_DEFINITION") || e.has("PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS")
}

/// Whether `e` is an occurrence: an `assembly_component_usage` (ISO 10303-44).
fn is_occurrence(e: &Instance) -> bool {
    [
        "NEXT_ASSEMBLY_USAGE_OCCURRENCE",
        "ASSEMBLY_COMPONENT_USAGE",
        "QUANTIFIED_ASSEMBLY_COMPONENT_USAGE",
        "SPECIFIED_HIGHER_USAGE_OCCURRENCE",
        "MULTI_LEVEL_REFERENCE_DESIGNATOR",
        "PROMISSORY_USAGE_OCCURRENCE",
    ]
    .into_iter()
    .any(|n| e.has(n))
}

/// Whether `e` is a PMI record: a dimension, a tolerance, a datum, its feature or its target.
fn is_pmi(e: &Instance) -> bool {
    e.records().iter().any(|r| {
        r.name.ends_with("_TOLERANCE")
            || matches!(
                r.name.as_str(),
                "DIMENSIONAL_SIZE"
                    | "DIMENSIONAL_SIZE_WITH_DATUM_FEATURE"
                    | "DIMENSIONAL_SIZE_WITH_PATH"
                    | "ANGULAR_SIZE"
                    | "DIMENSIONAL_LOCATION"
                    | "DIMENSIONAL_LOCATION_WITH_PATH"
                    | "DIRECTED_DIMENSIONAL_LOCATION"
                    | "ANGULAR_LOCATION"
                    | "DATUM"
                    | "DATUM_FEATURE"
                    | "DATUM_TARGET"
                    | "DATUM_SYSTEM"
                    | "PLACED_DATUM_TARGET_FEATURE"
            )
    })
}

/// The attributes of shape aspect `e` (its name, its description, the shape it is of, and one
/// more): a simple instance's own, whichever subtype it is, a complex one's `SHAPE_ASPECT`
/// record.
fn aspect(e: &Instance) -> Option<&[Param]> {
    e.record("SHAPE_ASPECT").or_else(|| {
        (!e.is_complex()
            && (e.name().ends_with("SHAPE_ASPECT") || e.name() == "CENTRE_OF_SYMMETRY"))
            .then(|| e.params())
    })
}

/// Whether shape aspect `e` is made of those it relates to (AP242 `composite_shape_aspect` and
/// its subtypes).
fn is_composite(e: &Instance) -> bool {
    [
        "COMPOSITE_SHAPE_ASPECT",
        "COMPOSITE_GROUP_SHAPE_ASPECT",
        "COMPOSITE_UNIT_SHAPE_ASPECT",
        "CONTINUOUS_SHAPE_ASPECT",
        "ALL_AROUND_SHAPE_ASPECT",
        "BETWEEN_SHAPE_ASPECT",
    ]
    .into_iter()
    .any(|n| e.has(n))
}

/// What item `#id` is. A face or an edge named through its oriented use is the one used.
fn kind(ex: &Exchange, id: u64) -> Item {
    let mut at = id;
    for _ in 0..=ORIENTED_FACE_DEPTH {
        let Some(e) = ex.get(at) else { break };
        let used = match e.name() {
            "ADVANCED_FACE" | "FACE_SURFACE" => return Item::Face(at),
            "EDGE_CURVE" => return Item::Edge(at),
            "VERTEX_POINT" => return Item::Vertex(at),
            "CLOSED_SHELL" | "OPEN_SHELL" => return Item::Body(at),
            n if body_kind(n).is_some() => return Item::Body(at),
            "ORIENTED_FACE" => reference(e.params(), 2),
            "ORIENTED_EDGE" => reference(e.params(), 3),
            _ => None,
        };
        match used {
            Some(used) => at = used,
            None => break,
        }
    }
    Item::Other(id)
}

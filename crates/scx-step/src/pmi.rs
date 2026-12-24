// Written for solidcorex (docs/research/100-step-pmi.md). Ported from SolidCraft's STEP PMI
// adapter (`kernel-solidcore` `step_out/pmi.rs` and `step_in/pmi.rs`). Apache-2.0.
//! AP242 semantic PMI: datum features and datums, geometric tolerances with their datum
//! systems, and dimensions (sizes, distances, angles, a size of a pattern of like features),
//! each on the faces, edges and vertices it names.
//!
//! [`Pmi`] is the value both ways. The writer takes `Pmi<On>` per part
//! ([`Part::pmi`](crate::write::Part::pmi)) and writes every record
//! or refuses the whole file ([`WriteError::Pmi`](crate::write::WriteError::Pmi)): a file never
//! carries half an annotation. [`read`] gives each part's `Pmi<FileItem>` on the file's own
//! `ADVANCED_FACE`, `EDGE_CURVE` and `VERTEX_POINT` ids, lists what it did not read with why
//! ([`Read::skipped`]), and names what a record it did read does not hold of the file
//! ([`Read::partial`]); [`on_bodies`] carries it onto the imported bodies, both lists with it.
//!
//! The entities follow the CAx-IF recommended practice for semantic PMI (RP 4.1) and the
//! AP242 ed4 long form's rules:
//! - a feature's items are one `GEOMETRIC_ITEM_SPECIFIC_USAGE` per representation, or an
//!   `ITEM_IDENTIFIED_REPRESENTATION_USAGE` with the set where it has several there (UR2: one
//!   usage per representation and aspect), the set a typed `SET_REPRESENTATION_ITEM`; the
//!   reader takes several usages too, and the items of a composite aspect's components
//!   (RP 4.1 §6.4, §6.5.1-2);
//! - a datum feature is a `DATUM_FEATURE` related to its `DATUM` (name `''`, WR4; the letters
//!   are its identification) by a `SHAPE_ASPECT_RELATIONSHIP`;
//! - a datum system is a `DATUM_SYSTEM` of `DATUM_REFERENCE_COMPARTMENT`s, primary first,
//!   named by its references (UR1 is name and shape); equal systems are one; a common datum
//!   (`A-B`) is a compartment whose base is a `COMMON_DATUM_LIST` of datum reference elements
//!   (RP 4.1 §6.9.8);
//! - a zone that is no plain width is a `TOLERANCE_ZONE` with its `TOLERANCE_ZONE_FORM`; its
//!   projections and that it is not uniform are zone definitions, the planes it lies by shape
//!   aspects related to it (RP 4.1 §6.9.2);
//! - Ⓜ, Ⓛ and the other modifiers are `GEOMETRIC_TOLERANCE_WITH_MODIFIERS` and simple datum
//!   reference modifiers (§6.9.3, §6.9.7), a value per unit, an unequal disposition and an upper
//!   limit records of the tolerance beside them (§6.9.4-6);
//! - a tolerance all over is on the `PRODUCT_DEFINITION_SHAPE` itself (§6.3);
//! - a size is a `DIMENSIONAL_SIZE`, a distance a `DIMENSIONAL_LOCATION`, an angle an
//!   `ANGULAR_LOCATION`; the nominal value is a `SHAPE_DIMENSION_REPRESENTATION`, deviations a
//!   `PLUS_MINUS_TOLERANCE` of a `TOLERANCE_VALUE` and an ISO 286 class one of a
//!   `LIMITS_AND_FITS`; a basic or reference dimension has a `dimensional note`;
//! - a size of like features (`4X Ø6`) is on a `COMPOSITE_GROUP_SHAPE_ASPECT` described as
//!   `pattern of features`, related to one shape aspect per feature (RP 4.1 §6.4.1);
//! - a distance from a hole's centre ends on a `CENTRE_OF_SYMMETRY` derived from its cylinder
//!   face, not product definitional, and identified with the cylinder's axis, an
//!   `AXIS1_PLACEMENT` in a `CONSTRUCTIVE_GEOMETRY_REPRESENTATION` related to the face's
//!   representation (RP 4.1 §5.1.4). It reads back as the centre of that face; a centre of
//!   several faces derives from one aspect of them all, its geometry an axis or a middle `PLANE`;
//! - a size whose feature is a datum feature is one `DIMENSIONAL_SIZE_WITH_DATUM_FEATURE`
//!   whose `applies_to` is itself (WR1).

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{EdgeId, FaceId, VertexId};
use scx_p21::Exchange;
use scx_p21::exchange::{Instance, Param};

use crate::import::Built;

pub mod counts;
pub mod elements;
mod losses;
mod tolerance;

pub use losses::{Loss, Partial};

/// The records themselves, plain data: scx-pmi-model's, re-exported so paths are unchanged.
pub use scx_pmi_model::{
    AffectedPlane, Compartment, Contradiction, Datum, DatumModifier, DatumRef, DatumValue,
    Dimension, Limits, Location, Material, Measured, PerUnit, Pmi, Projection, Qualifier, Record,
    Size, Standard, Target, TargetKind, TargetShape, Tolerance, ToleranceKind, ToleranceModifier,
    Zone,
};

/// A face, an edge or a vertex of a written body, or the centre of a cylinder face.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// A face.
    Face(FaceId),
    /// An edge.
    Edge(EdgeId),
    /// A vertex.
    Vertex(VertexId),
    /// The axis of a cylinder face (a hole or boss seen end on); in its feature with other
    /// centres only.
    Centre(FaceId),
    /// The one centre of two faces or more together, in the file's order: the axis of a hole in
    /// halves, the middle plane of a slot's two sides. In its feature with other centres only.
    CentreOf(Vec<FaceId>),
}

/// An item of one body of a part: the body's index in the part (or in the imported bodies).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct On {
    /// The body's index.
    pub body: usize,
    /// The item.
    pub item: Item,
}

/// An item as the file names it: the entity id of an `ADVANCED_FACE`, `EDGE_CURVE` or
/// `VERTEX_POINT`, or the `ADVANCED_FACE` a centre of symmetry derives from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileItem {
    /// An `ADVANCED_FACE`.
    Face(u64),
    /// An `EDGE_CURVE`.
    Edge(u64),
    /// A `VERTEX_POINT`.
    Vertex(u64),
    /// The centre of symmetry of an `ADVANCED_FACE`.
    Centre(u64),
    /// The one centre of symmetry of several `ADVANCED_FACE`s together.
    CentreOf(Vec<u64>),
    /// Supplemental geometry the file names instead of a face, an edge or a vertex (RP 4.1
    /// §6.8: a point, a curve or a curve set, a surface, an axis, or a whole solid), by its
    /// entity id. No imported body has it, so [`on_bodies`] leaves a record with it out.
    Geometry(u64),
}

/// Why the reader left an entity out.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Skip {
    /// A shape aspect no usage names an item of.
    NoItems,
    /// A usage names something that is not a face, an edge, a vertex or supplemental geometry.
    NotAnItem {
        /// The entity named.
        entity: u64,
    },
    /// A centre of symmetry derived from something that is not a face, or from nothing.
    CentreNotOfOneFace,
    /// A datum feature with no datum letters, or a datum target related to no datum.
    NoLetters,
    /// A datum target whose description is none of the placed shapes (RP 4.1 Table 10) or the
    /// explicit `area` and `curve`.
    TargetKind(String),
    /// A size name not in RP 4.1 Table 4.
    SizeName(String),
    /// A location name not in RP 4.1 Table 1 or Table 2.
    LocationName(String),
    /// A pattern of features with fewer than two features.
    PatternTooSmall,
    /// A `GEOMETRIC_TOLERANCE_RELATIONSHIP` that is not `composite` (`precedence` and
    /// `simultaneity` are not recommended, RP 4.1 §6.9.9), or a composite one whose frames
    /// cannot be read as a chain below a frame (a cycle, a frame below two, or one too deep),
    /// or whose frame below was itself skipped (that frame is listed with its cause).
    ToleranceRelationship,
    /// A dimension with no nominal value, or one in the wrong unit.
    NoValue,
    /// A tolerance range that is neither a value nor an ISO 286 class.
    RangeKind,
    /// A tolerance with no length magnitude.
    NoMagnitude,
    /// A datum reference this reader does not read: one not on a `DATUM`, a nested common
    /// datum, or a common datum with a modifier of its own.
    DatumReference,
    /// A tolerance that says two things that exclude each other (Ⓜ and Ⓛ), or a value of one of
    /// its parts that is none.
    Contradiction(Contradiction),
    /// An entity missing or of the wrong kind where a reference points.
    Broken,
    /// A dimension or a tolerance of a kind this reader has no record for, by its entity's name:
    /// a size as an angle (`ANGULAR_SIZE`), a size or a location along a path
    /// (`DIMENSIONAL_SIZE_WITH_PATH`), or a `GEOMETRIC_TOLERANCE` of no [`ToleranceKind`].
    Kind(String),
    /// The file's notes (RP 4.1 §7.4: a property named `semantic text`), all in one entry with
    /// the first one's `PROPERTY_DEFINITION`.
    Notes(usize),
    /// The file's drawn PMI (`DRAUGHTING_CALLOUT` and its kinds), all in one entry with the
    /// first one: how the annotations are drawn, not what they say.
    Callouts(usize),
}

/// An entity the reader left out, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    /// The datum feature, dimension, tolerance or datum target; of notes and callouts the first.
    pub entity: u64,
    /// Why.
    pub why: Skip,
    /// What the file says of it that a record of it would not hold either (a projected zone on
    /// a tolerance with no items, say).
    pub lost: Vec<Loss>,
}

/// The PMI of one part of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct PartPmi {
    /// The part's `PRODUCT_DEFINITION_SHAPE`.
    pub shape: u64,
    /// Its PMI on the file's entities.
    pub pmi: Pmi<FileItem>,
}

/// What [`read`] finds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    /// Each part with PMI, in the order of its shape's id.
    pub parts: Vec<PartPmi>,
    /// What was not read.
    pub skipped: Vec<Skipped>,
    /// What the records that were read do not hold of the file, one entry for each thing.
    pub partial: Vec<Partial>,
}

/// The semantic PMI of `ex`, each part's on its own entities. A file with none reads as none;
/// what this reader does not understand is listed in [`Read::skipped`] and the rest is read,
/// with what a record does not hold in [`Read::partial`].
#[must_use]
pub fn read(ex: &Exchange) -> Read {
    let r = Reader::new(ex);
    let mut parts: BTreeMap<u64, Pmi<FileItem>> = BTreeMap::new();
    let mut skipped = Vec::new();
    let mut done = Done {
        room: ex.instances().count().saturating_add(ROOM),
        ..Done::default()
    };
    let shape_of = |aspect: u64| r.shape(aspect).unwrap_or(0);
    for (id, e) in ex.instances() {
        let is = |n: &str| e.has(n);
        if is("DATUM_FEATURE") && !is("DIMENSIONAL_SIZE_WITH_DATUM_FEATURE") {
            match r.datum(id) {
                Ok(d) => parts.entry(shape_of(id)).or_default().datums.push(d),
                Err(why) => r.skip(id, why, &mut done, &mut skipped),
            }
        } else if is("DIMENSIONAL_SIZE")
            || is("DIMENSIONAL_SIZE_WITH_DATUM_FEATURE")
            || is("DIMENSIONAL_LOCATION")
            || is("DIRECTED_DIMENSIONAL_LOCATION")
            || is("ANGULAR_LOCATION")
        {
            match r.dimension(id, e) {
                Ok((shape, d)) => {
                    r.keep(id, &mut done);
                    parts.entry(shape).or_default().dimensions.push(d);
                }
                Err(why) => r.skip(id, why, &mut done, &mut skipped),
            }
        } else if is("PLACED_DATUM_TARGET_FEATURE") || is("DATUM_TARGET") {
            match r.target(id, e) {
                Ok((shape, t)) => parts.entry(shape).or_default().targets.push(t),
                Err(why) => r.skip(id, why, &mut done, &mut skipped),
            }
        } else if r.lowers.contains(&id) {
            // A frame below another is read with it.
        } else if let Some(kind) = e.records().iter().find_map(|x| ToleranceKind::of(&x.name)) {
            match r.tolerance(id, e, kind) {
                Ok((shape, mut t)) => {
                    done.frames.insert(id);
                    r.keep(id, &mut done);
                    r.lower_frames(id, &mut t, 0, &mut done, &mut skipped);
                    parts.entry(shape).or_default().tolerances.push(t);
                }
                Err(why) => {
                    r.skip_frames(id, &why, &mut done, &mut skipped);
                }
            }
        } else if let Some(kind) = losses::unread(e) {
            let why = Skip::Kind(kind.to_owned());
            r.skip_frames(id, &why, &mut done, &mut skipped);
        }
    }
    // What no chain led to: a cycle of frames below one another, or a relationship of one.
    for &id in &r.lowers {
        if done.frames.insert(id) {
            r.skip(id, Skip::ToleranceRelationship, &mut done, &mut skipped);
        }
    }
    let composites = r.composites.iter().map(|c| c.0);
    for rel in composites.filter(|rel| done.relationships.insert(*rel)) {
        skipped.push(Skipped {
            entity: rel,
            why: Skip::ToleranceRelationship,
            lost: Vec::new(),
        });
    }
    skipped.extend(r.other_relationships.iter().map(|&rel| Skipped {
        entity: rel,
        why: Skip::ToleranceRelationship,
        lost: Vec::new(),
    }));
    skipped.extend(losses::notes_and_callouts(ex));
    done.partial.extend(r.duplicate_letters());
    if !parts.is_empty() {
        let standards = r.standards();
        for (&shape, pmi) in &mut parts {
            let pd = ex
                .get(shape)
                .and_then(|e| e.params().get(2))
                .and_then(Param::as_ref_id);
            pmi.standard = pd.and_then(|pd| standards.get(&pd).copied());
        }
    }
    Read {
        parts: parts
            .into_iter()
            .map(|(shape, pmi)| PartPmi { shape, pmi })
            .collect(),
        skipped,
        partial: done.partial,
    }
}

/// The PMI of one part on the imported bodies.
#[derive(Clone, Debug, PartialEq)]
pub struct PartOnBodies {
    /// The part's `PRODUCT_DEFINITION_SHAPE`.
    pub shape: u64,
    /// Its PMI on the bodies.
    pub pmi: Pmi<On>,
    /// Each record of the [`PartPmi`] left out, by its place there, with the item that came in
    /// as nothing.
    pub left: Vec<(Record, FileItem)>,
}

/// What [`on_bodies`] makes of a [`Read`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnBodies {
    /// Each part of the [`Read`], in its order.
    pub parts: Vec<PartOnBodies>,
    /// [`Read::skipped`].
    pub skipped: Vec<Skipped>,
    /// [`Read::partial`].
    pub partial: Vec<Partial>,
}

/// `read` on the imported bodies `built` (an [`Import`](crate::Import)'s `built`): each file
/// item becomes every item of every body that stands for it, a centre the one face it derives
/// from. A record with an item that came in as nothing is left out and listed with that item.
/// What the reader itself left out comes along in the same two lists.
#[must_use]
pub fn on_bodies(read: &Read, built: &[Built]) -> OnBodies {
    let mut faces: BTreeMap<u64, Vec<On>> = BTreeMap::new();
    let mut edges: BTreeMap<u64, Vec<On>> = BTreeMap::new();
    let mut vertices: BTreeMap<u64, Vec<On>> = BTreeMap::new();
    for (body, b) in built.iter().enumerate() {
        for &(id, f) in &b.faces {
            faces.entry(id).or_default().push(On {
                body,
                item: Item::Face(f),
            });
        }
        let mut seen = BTreeSet::new();
        for &(id, e) in &b.edges {
            if seen.insert((id, e)) {
                edges.entry(id).or_default().push(On {
                    body,
                    item: Item::Edge(e),
                });
            }
        }
        let mut seen = BTreeSet::new();
        for &(id, v) in &b.vertices {
            if seen.insert((id, v)) {
                vertices.entry(id).or_default().push(On {
                    body,
                    item: Item::Vertex(v),
                });
            }
        }
    }
    // The one face a file's face came in as, with its body; none for several.
    let one_face = |id: &u64| match faces.get(id).map(Vec::as_slice) {
        Some(
            [
                On {
                    body,
                    item: Item::Face(f),
                },
            ],
        ) => Some((*body, *f)),
        _ => None,
    };
    let on = |item: &FileItem| {
        let found = match item {
            FileItem::Face(id) => faces.get(id).cloned(),
            FileItem::Edge(id) => edges.get(id).cloned(),
            FileItem::Vertex(id) => vertices.get(id).cloned(),
            FileItem::Geometry(_) => None,
            FileItem::Centre(id) => one_face(id).map(|(body, f)| {
                vec![On {
                    body,
                    item: Item::Centre(f),
                }]
            }),
            // All on one body, as the item is.
            FileItem::CentreOf(ids) => ids
                .iter()
                .map(one_face)
                .collect::<Option<Vec<_>>>()
                .and_then(|found| {
                    let body = found.first()?.0;
                    let same = found.iter().all(|x| x.0 == body);
                    same.then(|| {
                        vec![On {
                            body,
                            item: Item::CentreOf(found.iter().map(|x| x.1).collect()),
                        }]
                    })
                }),
        };
        found.filter(|v| !v.is_empty()).ok_or_else(|| item.clone())
    };
    OnBodies {
        parts: read
            .parts
            .iter()
            .map(|part| {
                let (pmi, left) = part.pmi.map(on);
                PartOnBodies {
                    shape: part.shape,
                    pmi,
                    left,
                }
            })
            .collect(),
        skipped: read.skipped.clone(),
        partial: read.partial.clone(),
    }
}

/// The shape aspects whose items are their components' (ed4: `composite_shape_aspect` and its
/// subtypes, and `datum_feature`, a composite unit by RP 4.1 §6.5.2).
const COMPOSITES: [&str; 7] = [
    "COMPOSITE_SHAPE_ASPECT",
    "COMPOSITE_GROUP_SHAPE_ASPECT",
    "COMPOSITE_UNIT_SHAPE_ASPECT",
    "CONTINUOUS_SHAPE_ASPECT",
    "ALL_AROUND_SHAPE_ASPECT",
    "BETWEEN_SHAPE_ASPECT",
    "DATUM_FEATURE",
];

/// The geometric representation items a usage may name as supplemental geometry (RP 4.1 §6.8)
/// or, for a feature of a whole body, as its solid.
const SUPPLEMENTAL: [&str; 19] = [
    "CARTESIAN_POINT",
    "LINE",
    "CIRCLE",
    "ELLIPSE",
    "PARABOLA",
    "HYPERBOLA",
    "B_SPLINE_CURVE",
    "TRIMMED_CURVE",
    "COMPOSITE_CURVE",
    "POLYLINE",
    "GEOMETRIC_SET",
    "GEOMETRIC_CURVE_SET",
    "PLANE",
    "CYLINDRICAL_SURFACE",
    "B_SPLINE_SURFACE",
    "AXIS1_PLACEMENT",
    "AXIS2_PLACEMENT_3D",
    "MANIFOLD_SOLID_BREP",
    "BREP_WITH_VOIDS",
];

/// Push `item` unless `out` has it.
fn push_new(out: &mut Vec<FileItem>, item: FileItem) {
    if !out.contains(&item) {
        out.push(item);
    }
}

/// The file's relations the records need, gathered once.
struct Reader<'a> {
    ex: &'a Exchange,
    /// Each shape aspect's items, in file order.
    usages: BTreeMap<u64, Vec<u64>>,
    /// Each shape aspect's representation, that of its first usage.
    representations: BTreeMap<u64, u64>,
    /// Shape aspect relationships, relating to related, in file order.
    related: BTreeMap<u64, Vec<u64>>,
    /// Derived shape aspect to the aspects it derives from.
    derived_from: BTreeMap<u64, Vec<u64>>,
    /// Dimension to its value's `SHAPE_DIMENSION_REPRESENTATION`.
    values: BTreeMap<u64, u64>,
    /// Dimension to its `PLUS_MINUS_TOLERANCE` ranges.
    ranges: BTreeMap<u64, Vec<u64>>,
    /// Tolerance to its `TOLERANCE_ZONE`s, in file order.
    zones: BTreeMap<u64, Vec<u64>>,
    /// Tolerance zone to its definitions (`PROJECTED_ZONE_DEFINITION`), in file order.
    definitions: BTreeMap<u64, Vec<u64>>,
    /// Tolerance zone or toleranced feature to the shape aspects of its affected planes.
    planes: BTreeMap<u64, Vec<u64>>,
    /// Each `composite` `GEOMETRIC_TOLERANCE_RELATIONSHIP` (RP 4.1 §6.9.9): the relationship,
    /// then its relating (upper) and related (lower) frames.
    composites: Vec<(u64, u64, u64)>,
    /// The frames below another, by their entity ids.
    lowers: BTreeSet<u64>,
    /// The relationships that are not `composite`.
    other_relationships: Vec<u64>,
    /// Each property definition of a definition (a shape aspect), by the definition.
    properties: BTreeMap<u64, Vec<u64>>,
    /// Property definition to its `SHAPE_DEFINITION_REPRESENTATION`'s representation.
    shapes: BTreeMap<u64, u64>,
    /// Datum target to the feature aspect it lies on (`FEATURE_FOR_DATUM_TARGET_RELATIONSHIP`).
    target_features: BTreeMap<u64, u64>,
}

type Why<T> = Result<T, Skip>;

impl<'a> Reader<'a> {
    fn new(ex: &'a Exchange) -> Self {
        let mut r = Self {
            ex,
            usages: BTreeMap::new(),
            representations: BTreeMap::new(),
            related: BTreeMap::new(),
            derived_from: BTreeMap::new(),
            values: BTreeMap::new(),
            ranges: BTreeMap::new(),
            zones: BTreeMap::new(),
            definitions: BTreeMap::new(),
            planes: BTreeMap::new(),
            composites: Vec::new(),
            lowers: BTreeSet::new(),
            other_relationships: Vec::new(),
            properties: BTreeMap::new(),
            shapes: BTreeMap::new(),
            target_features: BTreeMap::new(),
        };
        for (id, e) in ex.instances() {
            let p = e.params();
            let at = |k: usize| p.get(k).and_then(Param::as_ref_id);
            match e.name() {
                "PROPERTY_DEFINITION" => {
                    if let Some(definition) = at(2) {
                        r.properties.entry(definition).or_default().push(id);
                    }
                }
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    if let (Some(property), Some(rep)) = (at(0), at(1)) {
                        r.shapes.insert(property, rep);
                    }
                }
                "FEATURE_FOR_DATUM_TARGET_RELATIONSHIP" => {
                    if let (Some(feature), Some(target)) = (at(2), at(3)) {
                        r.target_features.entry(target).or_insert(feature);
                    }
                }
                "GEOMETRIC_TOLERANCE_RELATIONSHIP" => {
                    match (p.first().and_then(Param::as_str), at(2), at(3)) {
                        (Some("composite"), Some(upper), Some(lower)) => {
                            r.composites.push((id, upper, lower));
                            r.lowers.insert(lower);
                        }
                        _ => r.other_relationships.push(id),
                    }
                }
                "GEOMETRIC_ITEM_SPECIFIC_USAGE" | "ITEM_IDENTIFIED_REPRESENTATION_USAGE" => {
                    if let Some(aspect) = at(2) {
                        if let Some(rep) = at(3) {
                            r.representations.entry(aspect).or_insert(rep);
                        }
                        let items = r.usages.entry(aspect).or_default();
                        // A set of items is a `SET_REPRESENTATION_ITEM` (a defined type in a
                        // select, so typed: ISO 10303-21 §12.1.8); a bare list is read too.
                        let item = match p.get(4) {
                            Some(Param::Typed { name, value })
                                if name == "SET_REPRESENTATION_ITEM"
                                    || name == "LIST_REPRESENTATION_ITEM" =>
                            {
                                Some(&**value)
                            }
                            x => x,
                        };
                        match item {
                            Some(Param::List(l)) => {
                                items.extend(l.iter().filter_map(Param::as_ref_id));
                            }
                            Some(x) => items.extend(x.as_ref_id()),
                            None => {}
                        }
                    }
                }
                "SHAPE_ASPECT_RELATIONSHIP" => {
                    if let (Some(a), Some(b)) = (at(2), at(3)) {
                        let to = if losses::affected_plane(p) {
                            &mut r.planes
                        } else {
                            &mut r.related
                        };
                        to.entry(a).or_default().push(b);
                    }
                }
                "SHAPE_ASPECT_DERIVING_RELATIONSHIP" => {
                    if let (Some(a), Some(b)) = (at(2), at(3)) {
                        r.derived_from.entry(a).or_default().push(b);
                    }
                }
                "DIMENSIONAL_CHARACTERISTIC_REPRESENTATION" => {
                    if let (Some(a), Some(b)) = (at(0), at(1)) {
                        r.values.insert(a, b);
                    }
                }
                "PLUS_MINUS_TOLERANCE" => {
                    if let (Some(a), Some(b)) = (at(0), at(1)) {
                        r.ranges.entry(b).or_default().push(a);
                    }
                }
                _ => {
                    if let Some(zone) = losses::zone_params(e) {
                        for t in losses::members(zone.first()) {
                            if let Some(t) = t.as_ref_id() {
                                r.zones.entry(t).or_default().push(id);
                            }
                        }
                    } else if let Some(zone) = losses::defined_zone(e) {
                        r.definitions.entry(zone).or_default().push(id);
                    }
                }
            }
        }
        r
    }

    fn get(&self, id: u64) -> Why<&'a Instance> {
        self.ex.get(id).ok_or(Skip::Broken)
    }

    /// The dimensioning standard of each product definition that has one (RP 4.1 §4): a
    /// document applied to a context the product definition is associated with, equivalent to
    /// a standard's product (ISO) or edition (ASME). Another document is no standard. One pass
    /// over the file.
    fn standards(&self) -> BTreeMap<u64, Standard> {
        let refs_at = |e: &Instance, k: usize| -> Vec<u64> {
            match e.params().get(k) {
                Some(Param::List(l)) => l.iter().filter_map(Param::as_ref_id).collect(),
                Some(p) => p.as_ref_id().into_iter().collect(),
                None => Vec::new(),
            }
        };
        let (mut contexts, mut applied, mut equivalent) = (Vec::new(), Vec::new(), Vec::new());
        for (_, e) in self.ex.instances().filter(|(_, e)| !e.is_complex()) {
            let at = |k| refs_at(e, k);
            match e.name() {
                "PRODUCT_DEFINITION_CONTEXT_ASSOCIATION" => contexts.push((at(0), at(1))),
                "APPLIED_DOCUMENT_REFERENCE" => applied.push((at(0), at(2))),
                "DOCUMENT_PRODUCT_EQUIVALENCE" => equivalent.push((at(2), at(3))),
                _ => {}
            }
        }
        let str_at = |id: u64, k: usize| {
            self.ex
                .get(id)
                .and_then(|e| e.params().get(k))
                .and_then(Param::as_str)
        };
        let standard_of = |related: u64| {
            let e = self.ex.get(related)?;
            match e.name() {
                "PRODUCT" => Standard::of(str_at(related, 0)?, None),
                "PRODUCT_DEFINITION_FORMATION" => {
                    let product = e.params().get(2)?.as_ref_id()?;
                    Standard::of(str_at(product, 0)?, Some(str_at(related, 0)?))
                }
                _ => None,
            }
        };
        let mut out = BTreeMap::new();
        for (pd, context) in &contexts {
            let documents = applied
                .iter()
                .filter(|(_, items)| items.iter().any(|i| context.contains(i)))
                .flat_map(|(d, _)| d);
            let found = documents.into_iter().find_map(|d| {
                equivalent
                    .iter()
                    .filter(|(doc, _)| doc.contains(d))
                    .flat_map(|(_, related)| related)
                    .find_map(|&r| standard_of(r))
            });
            if let (Some(&pd), Some(standard)) = (pd.first(), found) {
                out.entry(pd).or_insert(standard);
            }
        }
        out
    }

    /// The datum a datum reference compartment or element `r` names, with its modifiers.
    fn datum_ref(&self, r: &Instance) -> Why<DatumRef> {
        let d = r
            .params()
            .get(4)
            .and_then(Param::as_ref_id)
            .and_then(|d| self.ex.get(d))
            .filter(|d| d.name() == "DATUM");
        let letters = d
            .and_then(|d| d.params().get(4))
            .and_then(Param::as_str)
            .ok_or(Skip::DatumReference)?
            .to_owned();
        Ok(DatumRef {
            letters,
            entity: r.params().get(4).and_then(Param::as_ref_id),
            modifiers: self.held_datum_modifiers(r),
        })
    }

    /// The shape aspect attributes of `id`: a simple instance's own, a complex one's
    /// `SHAPE_ASPECT` record.
    fn aspect(&self, id: u64) -> Option<&'a [Param]> {
        let e = self.ex.get(id)?;
        if e.is_complex() {
            e.record("SHAPE_ASPECT")
        } else {
            Some(e.params())
        }
    }

    /// The `of_shape` of the shape aspect `id`.
    fn shape(&self, id: u64) -> Option<u64> {
        self.aspect(id)?.get(2)?.as_ref_id()
    }

    /// The items of the shape aspect `aspect`, in file order, each once: those its usages
    /// name or, for a composite aspect with none (RP 4.1 §6.4, §6.5.2: a feature of several
    /// geometric elements, a group, all around, between), those of its component aspects.
    fn items(&self, aspect: u64) -> Why<Vec<FileItem>> {
        let mut out = Vec::new();
        self.gather(aspect, &mut out, &mut BTreeSet::new())?;
        if out.is_empty() {
            return Err(Skip::NoItems);
        }
        Ok(out)
    }

    fn gather(&self, aspect: u64, out: &mut Vec<FileItem>, seen: &mut BTreeSet<u64>) -> Why<()> {
        if !seen.insert(aspect) {
            return Ok(());
        }
        let e = self.get(aspect)?;
        if e.has("CENTRE_OF_SYMMETRY") {
            push_new(out, self.centre(aspect, seen)?);
            return Ok(());
        }
        if let Some(list) = self.usages.get(&aspect) {
            for &id in list {
                push_new(out, self.item(id)?);
            }
            return Ok(());
        }
        let parts = self.components(aspect);
        if !parts.is_empty() && COMPOSITES.iter().any(|n| e.has(n)) {
            for m in parts {
                self.gather(m, out, seen)?;
            }
            return Ok(());
        }
        // A datum feature with neither: some writers name its items on the `DATUM` it
        // establishes (NIST ctc_02, ftc_06, stc_08).
        if e.has("DATUM_FEATURE") {
            for d in self.related.get(&aspect).into_iter().flatten() {
                if self.get(*d)?.has("DATUM")
                    && let Some(list) = self.usages.get(d)
                {
                    for &id in list {
                        push_new(out, self.item(id)?);
                    }
                }
            }
            if !out.is_empty() {
                return Ok(());
            }
        }
        Err(Skip::NoItems)
    }

    /// The centre of symmetry `aspect`, of the face or the faces together that it derives from:
    /// those of one feature, or of several it has a relationship to each of (a slot's sides).
    fn centre(&self, aspect: u64, seen: &mut BTreeSet<u64>) -> Why<FileItem> {
        let mut items = Vec::new();
        for source in self.derived_from.get(&aspect).into_iter().flatten() {
            match self.usages.get(source) {
                Some(list) => {
                    for &id in list {
                        push_new(&mut items, self.item(id)?);
                    }
                }
                None => self.gather(*source, &mut items, seen)?,
            }
        }
        let faces = items
            .into_iter()
            .map(|i| match i {
                FileItem::Face(f) => Ok(f),
                _ => Err(Skip::CentreNotOfOneFace),
            })
            .collect::<Why<Vec<_>>>()?;
        match faces.as_slice() {
            [] => Err(Skip::CentreNotOfOneFace),
            [face] => Ok(FileItem::Centre(*face)),
            _ => Ok(FileItem::CentreOf(faces)),
        }
    }

    /// The component aspects of `aspect`: what it relates to, but the `DATUM` a datum feature
    /// establishes.
    fn components(&self, aspect: u64) -> Vec<u64> {
        self.related
            .get(&aspect)
            .into_iter()
            .flatten()
            .copied()
            .filter(|m| self.ex.get(*m).is_some_and(|e| !e.has("DATUM")))
            .collect()
    }

    /// The face, edge or vertex `id`.
    fn item(&self, id: u64) -> Why<FileItem> {
        Ok(match self.get(id)?.name() {
            "ADVANCED_FACE" => FileItem::Face(id),
            "EDGE_CURVE" => FileItem::Edge(id),
            "VERTEX_POINT" => FileItem::Vertex(id),
            _ => {
                let e = self.get(id)?;
                if SUPPLEMENTAL.iter().any(|n| e.has(n)) {
                    FileItem::Geometry(id)
                } else {
                    return Err(Skip::NotAnItem { entity: id });
                }
            }
        })
    }

    /// The letters of the datum the datum feature `feature` establishes, and its `DATUM`.
    fn letters(&self, feature: u64) -> Option<(String, u64)> {
        self.related
            .get(&feature)?
            .iter()
            .find_map(|&d| Some((self.datum_letters(d)?.to_owned(), d)))
    }

    /// The letters of the `DATUM` `datum`, where it has some.
    fn datum_letters(&self, datum: u64) -> Option<&'a str> {
        let e = self.ex.get(datum).filter(|e| e.has("DATUM"))?;
        // A simple DATUM carries the identification after the shape aspect's four.
        let id = if e.is_complex() {
            e.record("DATUM").and_then(|p| p.first())
        } else {
            e.params().get(4)
        };
        id.and_then(Param::as_str).filter(|s| !s.is_empty())
    }

    /// The datum target `id` (a `PLACED_DATUM_TARGET_FEATURE` or a `DATUM_TARGET`) and its
    /// part's shape: its datum's letters, its number, and a placed shape's placement and sizes
    /// (the `SHAPE_REPRESENTATION_WITH_PARAMETERS` of its property definition) or an explicit
    /// target's geometry (its usages).
    fn target(&self, id: u64, e: &Instance) -> Why<(u64, Target<FileItem>)> {
        let p = e.params();
        let shape = self.shape(id).ok_or(Skip::Broken)?;
        let word = p.get(1).and_then(Param::as_str).unwrap_or("");
        let number = p.get(4).and_then(Param::as_str).unwrap_or("").to_owned();
        let (datum, entity) = self.letters(id).ok_or(Skip::NoLetters)?;
        let kind = match (e.has("DATUM_TARGET"), word) {
            (true, "area") => TargetKind::Area(self.items(id)?),
            (true, "curve") => TargetKind::Curve(self.items(id)?),
            (true, _) => return Err(Skip::TargetKind(word.to_owned())),
            (false, _) => self.placed(id, word)?,
        };
        Ok((
            shape,
            Target {
                datum,
                datum_entity: Some(entity),
                id: number,
                kind,
            },
        ))
    }

    /// A placed datum target of description `word`: where it is and how big, from the
    /// representation of its property definition (RP 4.1 §6.6.1, Table 10), and the feature it
    /// lies on.
    fn placed(&self, id: u64, word: &str) -> Why<TargetKind<FileItem>> {
        let rep = self
            .properties
            .get(&id)
            .into_iter()
            .flatten()
            .find_map(|property| self.shapes.get(property))
            .ok_or(Skip::Broken)?;
        let rep = self.get(*rep)?;
        let context = rep.params().get(2).and_then(Param::as_ref_id);
        let units = crate::units::resolve(self.ex, context, None)
            .map_err(|_| Skip::NoValue)?
            .units;
        let (mut at, mut movable) = (None, None);
        let (mut length, mut width, mut diameter) = (None, None, None);
        for item in rep
            .params()
            .get(1)
            .and_then(Param::as_list)
            .unwrap_or(&[])
            .iter()
            .filter_map(Param::as_ref_id)
        {
            let x = self.get(item)?;
            if x.name() == "AXIS2_PLACEMENT_3D" {
                if at.is_none() && x.params().first().and_then(Param::as_str) == Some("orientation")
                {
                    let placement = scx_p21::part42::read::Reader::new(self.ex, units)
                        .placement(item)
                        .map_err(|_| Skip::Broken)?;
                    at = Some(crate::geom::frame(&placement).ok_or(Skip::Broken)?);
                }
            } else if x.name() == "DIRECTION"
                && x.params().first().and_then(Param::as_str) == Some("movable direction")
            {
                let ratios = x.params().get(1).and_then(Param::as_list).unwrap_or(&[]);
                if let [a, b, c] = ratios {
                    movable = Some([
                        a.as_f64().ok_or(Skip::Broken)?,
                        b.as_f64().ok_or(Skip::Broken)?,
                        c.as_f64().ok_or(Skip::Broken)?,
                    ]);
                }
            } else if let Ok((v, label, false)) = self.measure(item) {
                match label.as_str() {
                    "target length" => length = Some(v),
                    "target width" => width = Some(v),
                    "target diameter" => diameter = Some(v),
                    _ => {}
                }
            }
        }
        let size = |v: Option<f64>| v.ok_or(Skip::NoValue);
        let shape = match word {
            "point" => TargetShape::Point,
            "line" => TargetShape::Line {
                length: size(length)?,
            },
            "circle" => TargetShape::Circle {
                diameter: size(diameter)?,
            },
            "circular curve" => TargetShape::CircularCurve {
                diameter: size(diameter)?,
            },
            "rectangle" => TargetShape::Rectangle {
                length: size(length)?,
                width: size(width)?,
            },
            other => return Err(Skip::TargetKind(other.to_owned())),
        };
        let on = match self.target_features.get(&id) {
            Some(feature) => self.items(*feature)?,
            None => Vec::new(),
        };
        Ok(TargetKind::Placed {
            shape,
            at: at.ok_or(Skip::Broken)?,
            on,
            movable,
        })
    }

    fn datum(&self, id: u64) -> Why<Datum<FileItem>> {
        let (letters, entity) = self.letters(id).ok_or(Skip::NoLetters)?;
        Ok(Datum {
            letters,
            entity: Some(entity),
            items: self.items(id)?,
        })
    }

    /// A measure's value in mm or radians, its representation item's name and whether it is a
    /// plane angle.
    fn measure(&self, id: u64) -> Why<(f64, String, bool)> {
        let e = self.get(id)?;
        let params = e
            .record("MEASURE_WITH_UNIT")
            .or_else(|| {
                e.records()
                    .iter()
                    .find(|r| r.name.ends_with("_MEASURE_WITH_UNIT") && !r.params.is_empty())
                    .map(|r| r.params.as_slice())
            })
            .ok_or(Skip::Broken)?;
        let (Some(Param::Typed { name, value }), Some(unit)) =
            (params.first(), params.get(1).and_then(Param::as_ref_id))
        else {
            return Err(Skip::Broken);
        };
        let v = value.as_f64().ok_or(Skip::Broken)?;
        let scale = unit_scale(self.ex, unit, 0).ok_or(Skip::NoValue)?;
        let label = e
            .record("REPRESENTATION_ITEM")
            .and_then(|p| p.first())
            .and_then(Param::as_str)
            .unwrap_or("")
            .to_owned();
        Ok((v * scale, label, name == "PLANE_ANGLE_MEASURE"))
    }

    fn dimension(&self, id: u64, e: &Instance) -> Why<(u64, Dimension<FileItem>)> {
        let size_of = |name: Option<&str>| {
            let name = name.unwrap_or("");
            Size::of(name).ok_or_else(|| Skip::SizeName(name.to_owned()))
        };
        let (mut datum, mut datum_entity) = (None, None);
        let (shape, measured) = if e.has("DIMENSIONAL_SIZE_WITH_DATUM_FEATURE") {
            // Simple: the shape aspect's four, then `applies_to` and the size's name.
            let (name, shape) = match e.record("DIMENSIONAL_SIZE").filter(|_| e.is_complex()) {
                Some(p) => (
                    p.get(1).and_then(Param::as_str),
                    e.record("SHAPE_ASPECT")
                        .and_then(|p| p.get(2))
                        .and_then(Param::as_ref_id),
                ),
                None => (
                    e.params().get(5).and_then(Param::as_str),
                    e.params().get(2).and_then(Param::as_ref_id),
                ),
            };
            let (letters, entity) = self.letters(id).ok_or(Skip::NoLetters)?;
            (datum, datum_entity) = (Some(letters), Some(entity));
            (
                shape.ok_or(Skip::Broken)?,
                Measured::Size {
                    size: size_of(name)?,
                    items: self.items(id)?,
                },
            )
        } else if e.has("DIMENSIONAL_SIZE") {
            let p = e.record("DIMENSIONAL_SIZE").unwrap_or_else(|| e.params());
            let size = size_of(p.get(1).and_then(Param::as_str))?;
            let aspect = p.first().and_then(Param::as_ref_id).ok_or(Skip::Broken)?;
            let shape = self.shape(aspect).ok_or(Skip::Broken)?;
            let a = self.get(aspect)?;
            let pattern = a.has("COMPOSITE_GROUP_SHAPE_ASPECT")
                || (a.has("COMPOSITE_SHAPE_ASPECT")
                    && self
                        .aspect(aspect)
                        .and_then(|p| p.get(1))
                        .and_then(Param::as_str)
                        == Some("pattern of features"));
            if pattern {
                let members = self.components(aspect);
                if members.len() < 2 {
                    return Err(Skip::PatternTooSmall);
                }
                let features = members
                    .iter()
                    .map(|m| self.items(*m))
                    .collect::<Why<Vec<_>>>()?;
                (shape, Measured::Pattern { size, features })
            } else {
                (
                    shape,
                    Measured::Size {
                        size,
                        items: self.items(aspect)?,
                    },
                )
            }
        } else {
            let p = e.params();
            let (Some(from), Some(to)) = (
                p.get(2).and_then(Param::as_ref_id),
                p.get(3).and_then(Param::as_ref_id),
            ) else {
                return Err(Skip::Broken);
            };
            let shape = self.shape(from).ok_or(Skip::Broken)?;
            let (from, to) = (self.items(from)?, self.items(to)?);
            if e.has("ANGULAR_LOCATION") {
                (shape, Measured::Angle { from, to })
            } else {
                let name = p.first().and_then(Param::as_str).unwrap_or("");
                let location =
                    Location::of(name).ok_or_else(|| Skip::LocationName(name.to_owned()))?;
                (shape, Measured::Distance { location, from, to })
            }
        };
        let angle = matches!(measured, Measured::Angle { .. });
        let rep = self.values.get(&id).ok_or(Skip::NoValue)?;
        let mut value = None;
        let items = losses::members(self.get(*rep)?.params().get(1));
        for item in items.iter().filter_map(Param::as_ref_id) {
            self.get(item)?;
            if let Ok((v, name, is_angle)) = self.measure(item)
                && name == "nominal value"
            {
                if is_angle != angle {
                    return Err(Skip::NoValue);
                }
                value = Some(v);
            }
        }
        let value = value.ok_or(Skip::NoValue)?;
        let mut limits = None;
        for range in self.ranges.get(&id).map_or(&[][..], Vec::as_slice) {
            let x = self.get(*range)?;
            let p = x.params();
            limits = Some(match x.name() {
                "TOLERANCE_VALUE" => {
                    let limit = |k: usize| {
                        p.get(k)
                            .and_then(Param::as_ref_id)
                            .ok_or(Skip::Broken)
                            .and_then(|l| self.measure(l))
                            .map(|m| m.0)
                    };
                    Limits::Deviations {
                        lower: limit(0)?,
                        upper: limit(1)?,
                    }
                }
                "LIMITS_AND_FITS" => {
                    let word = |k: usize| p.get(k).and_then(Param::as_str).unwrap_or("").to_owned();
                    Limits::Fit {
                        deviation: word(0),
                        grade: word(2),
                    }
                }
                _ => return Err(Skip::RangeKind),
            });
        }
        Ok((
            shape,
            Dimension {
                measured,
                value,
                limits,
                qualifier: self.qualifier(items),
                datum,
                datum_entity,
            },
        ))
    }

    fn tolerance(
        &self,
        id: u64,
        e: &Instance,
        kind: ToleranceKind,
    ) -> Why<(u64, Tolerance<FileItem>)> {
        let gt = e
            .record("GEOMETRIC_TOLERANCE")
            .unwrap_or_else(|| e.params());
        let name = gt.first().and_then(Param::as_str).unwrap_or("").to_owned();
        let magnitude = gt
            .get(2)
            .and_then(Param::as_ref_id)
            .ok_or(Skip::NoMagnitude)?;
        let (value_mm, _, is_angle) = self.measure(magnitude)?;
        if is_angle {
            return Err(Skip::NoMagnitude);
        }
        let aspect = gt.get(3).and_then(Param::as_ref_id).ok_or(Skip::Broken)?;
        // All over (RP 4.1 §6.3): the tolerance is on the part's shape itself.
        let all_over = self.get(aspect)?.has("PRODUCT_DEFINITION_SHAPE");
        let (shape, items) = if all_over {
            (aspect, Vec::new())
        } else {
            let shape = self.shape(aspect).ok_or(Skip::Broken)?;
            (shape, self.items(aspect)?)
        };
        let mut datums = Vec::new();
        for system in Self::systems(e)
            .and_then(Param::as_list)
            .unwrap_or(&[])
            .iter()
            .filter_map(Param::as_ref_id)
        {
            let s = self.get(system)?;
            if s.name() != "DATUM_SYSTEM" {
                return Err(Skip::DatumReference);
            }
            let compartments = s.params().get(4).and_then(Param::as_list).unwrap_or(&[]);
            for c in compartments.iter().filter_map(Param::as_ref_id) {
                let c = self.get(c)?;
                // One datum, or a common datum: a `COMMON_DATUM_LIST` of datum reference
                // elements, each on one datum, with no modifier of the compartment's own.
                let compartment = match c.params().get(4) {
                    Some(Param::Typed { name, value }) if name == "COMMON_DATUM_LIST" => {
                        if !matches!(c.params().get(5), None | Some(Param::Unset)) {
                            return Err(Skip::DatumReference);
                        }
                        let elements = value.as_list().ok_or(Skip::DatumReference)?;
                        let datums = elements
                            .iter()
                            .map(|e| {
                                let e = e.as_ref_id().ok_or(Skip::DatumReference)?;
                                self.datum_ref(self.get(e)?)
                            })
                            .collect::<Why<Vec<_>>>()?;
                        Compartment(datums)
                    }
                    _ => self.datum_ref(c)?.into(),
                };
                datums.push(compartment);
            }
        }
        let zone = self.held_zone(id);
        let planes = zone.map_or_else(Vec::new, |z| self.affected_planes(z));
        let projected = zone.map_or_else(Vec::new, |z| self.projections(z));
        let t = Tolerance {
            kind,
            name,
            value_mm,
            zone: self.zone(id),
            non_uniform: zone.is_some_and(|z| self.non_uniform(z)),
            projected: projected.into_iter().map(|p| p.1).collect(),
            affected_planes: planes.into_iter().map(|p| p.1).collect(),
            modifiers: tolerance::held_modifiers(e),
            per_unit: self.per_unit(e),
            unequal_mm: self.unequal(e),
            upper_limit_mm: self.upper_limit(e),
            datums,
            items,
            all_over,
            lower: Vec::new(),
        };
        match t.contradiction() {
            Some(c) => Err(Skip::Contradiction(c)),
            None => Ok((shape, t)),
        }
    }

    /// The datum systems of the tolerance `e`: a simple instance of a kind with datums carries
    /// them after the inherited four, a complex one in its datum reference record.
    fn systems(e: &Instance) -> Option<&Param> {
        match e.record("GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE") {
            Some(p) => p.first(),
            None if !e.is_complex() => e.params().get(4).filter(|p| p.as_list().is_some()),
            None => None,
        }
    }

    /// Lists what the record read of `id` does not hold.
    fn keep(&self, id: u64, done: &mut Done) {
        let lost = self.losses_within(id, &mut done.room);
        let partial = lost.into_iter().map(|lost| Partial { entity: id, lost });
        done.partial.extend(partial);
    }

    /// Lists the entity `id` as skipped for `why`, with what else hung on it.
    fn skip(&self, id: u64, why: Skip, done: &mut Done, skipped: &mut Vec<Skipped>) {
        skipped.push(Skipped {
            entity: id,
            why,
            lost: self.losses_within(id, &mut done.room),
        });
    }

    /// The frames below the frame `id` (RP 4.1 §6.9.9) read onto `t`, each with the frames
    /// below it. A frame that cannot be read, or that is already below another, is listed in
    /// `skipped` with its relationship, and the frames below it with it.
    fn lower_frames(
        &self,
        id: u64,
        t: &mut Tolerance<FileItem>,
        depth: usize,
        done: &mut Done,
        skipped: &mut Vec<Skipped>,
    ) {
        for &(rel, upper, lower) in &self.composites {
            if upper != id {
                continue;
            }
            done.relationships.insert(rel);
            let read = if depth >= MAX_COMPOSITE_DEPTH || done.frames.contains(&lower) {
                Err(Skip::ToleranceRelationship)
            } else {
                self.frame(lower, depth + 1, done, skipped)
            };
            match read {
                Ok(frame) => t.lower.push(frame),
                Err(why) => {
                    skipped.push(Skipped {
                        entity: rel,
                        why: why.clone(),
                        lost: Vec::new(),
                    });
                    self.skip_frames(lower, &why, done, skipped);
                }
            }
        }
    }

    /// The frame `id` with the frames below it; `Err` with its own cause where it is not read.
    fn frame(
        &self,
        id: u64,
        depth: usize,
        done: &mut Done,
        skipped: &mut Vec<Skipped>,
    ) -> Why<Tolerance<FileItem>> {
        let e = self.get(id)?;
        let kind = e
            .records()
            .iter()
            .find_map(|x| ToleranceKind::of(&x.name))
            .ok_or_else(|| losses::unread(e).map_or(Skip::Broken, |k| Skip::Kind(k.to_owned())))?;
        let (_, mut t) = self.tolerance(id, e, kind)?;
        done.frames.insert(id);
        self.keep(id, done);
        self.lower_frames(id, &mut t, depth, done, skipped);
        Ok(t)
    }

    /// Lists the frame `id` as skipped for `why`, and the frames below it, each once with its
    /// relationship. The frame `id` itself is listed unless it is already done.
    fn skip_frames(&self, id: u64, why: &Skip, done: &mut Done, skipped: &mut Vec<Skipped>) {
        let mut stack = vec![id];
        while let Some(f) = stack.pop() {
            if done.frames.insert(f) {
                self.skip(f, why.clone(), done, skipped);
            }
            for &(rel, upper, lower) in &self.composites {
                if upper == f && done.relationships.insert(rel) {
                    skipped.push(Skipped {
                        entity: rel,
                        why: why.clone(),
                        lost: Vec::new(),
                    });
                    stack.push(lower);
                }
            }
        }
    }
}

/// What a read has taken so far, and what its records do not hold.
#[derive(Default)]
struct Done {
    /// The losses of the records read.
    partial: Vec<Partial>,
    /// How many losses more are listed.
    room: usize,
    /// The frames read or skipped.
    frames: BTreeSet<u64>,
    /// The relationships read or skipped.
    relationships: BTreeSet<u64>,
}

/// How many losses a read lists beside one for each entity of the file. Records share zones and
/// datum systems, so what a few entities say could otherwise be listed for each of many.
const ROOM: usize = 1024;

/// The most frames below one another that are read: a chain longer than any drawing's.
const MAX_COMPOSITE_DEPTH: usize = 16;

/// How many mm (or radians, for a plane angle unit) one of `unit` is: an SI unit with its
/// prefix, or a conversion-based unit (an inch, a degree) through its measure.
fn unit_scale(ex: &Exchange, unit: u64, depth: u8) -> Option<f64> {
    let e = ex.get(unit)?;
    if let Some(si) = e.record("SI_UNIT") {
        let prefix = match si.first().and_then(Param::as_enum) {
            None => 1.0,
            Some("MILLI") => 1e-3,
            Some("CENTI") => 1e-2,
            Some("DECI") => 1e-1,
            Some("KILO") => 1e3,
            Some("MICRO") => 1e-6,
            Some(_) => return None,
        };
        return Some(if e.has("LENGTH_UNIT") {
            prefix * 1e3
        } else {
            prefix
        });
    }
    let conversion = e.record("CONVERSION_BASED_UNIT")?;
    if depth > 4 {
        return None;
    }
    let measure = ex.get(conversion.get(1)?.as_ref_id()?)?;
    let params = measure
        .record("MEASURE_WITH_UNIT")
        .unwrap_or_else(|| measure.params());
    Some(params.first()?.as_f64()? * unit_scale(ex, params.get(1)?.as_ref_id()?, depth + 1)?)
}

impl scx_brep::Located for Item {
    fn loci(&self) -> Vec<scx_brep::Locus> {
        match self {
            Self::Face(c0) | Self::Centre(c0) => c0.loci(),
            Self::Edge(c0) => c0.loci(),
            Self::Vertex(c0) => c0.loci(),
            Self::CentreOf(c0) => c0.iter().flat_map(scx_brep::Located::loci).collect(),
        }
    }
}

impl scx_brep::Located for On {
    fn loci(&self) -> Vec<scx_brep::Locus> {
        self.item.loci()
    }
}

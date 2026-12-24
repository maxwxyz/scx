// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! What a file's PMI says that the records do not hold. [`read`](super::read) keeps a tolerance
//! without its projected zone and a dimension without its statistical modifier, as each is still
//! worth having, and names what is missing here: one [`Loss`] for each thing, in
//! [`Read::partial`] for a record that was read and in [`Skipped::lost`] for one that was not.
//!
//! The names and enumerations are those of the CAx-IF recommended practice for semantic PMI 4.1
//! (RP 4.1): dimension modifiers §5.3, zones §6.9.2, tolerance modifiers §6.9.3, datum reference
//! modifiers §6.9.7.

use scx_p21::exchange::{Instance, Param};

use scx_p21::Exchange;
use std::collections::BTreeMap;

use super::dimensions::{ENTITIES, MAX_NOTES, grouped, label, note};
use super::{
    Bound, COMPOSITES, Format, Material, Modifier, Principle, Qualifier, Read, Reader, Skip,
    Skipped, ToleranceKind, Zone,
};

/// Something the file says of a record that the record does not hold. Lengths are millimetres,
/// angles radians; a number is `None` where the file's cannot be read.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Loss {
    /// A modifier of a tolerance beside the material one its record holds, by its word in RP 4.1
    /// Table 14 (`FREE_STATE`).
    Modifier(String),
    /// A modifier of a datum reference beside the material one its record holds.
    DatumModifier {
        /// The letters of the datum referenced; empty for a common datum's own modifier.
        letters: String,
        /// Its word in RP 4.1 Table 15 (`TRANSLATION`), or the kind of a modifier with a value.
        word: String,
        /// The value of a `DATUM_REFERENCE_MODIFIER_WITH_VALUE`.
        value_mm: Option<f64>,
    },
    /// A zone form whose name is not one of RP 4.1 Table 13's with a [`Zone`]: the zone is
    /// [`Zone::Unknown`]. Empty where the zone leads to no form.
    ZoneForm(String),
    /// A projected tolerance zone (Ⓟ, RP 4.1 §6.9.2.2).
    ProjectedZone {
        /// The `PROJECTED_ZONE_DEFINITION`; a zone may have several, one for each hole.
        definition: u64,
        /// How far it projects.
        length_mm: Option<f64>,
    },
    /// A zone that is not of one width all along (RP 4.1 §6.9.2.3), by its definition or by its
    /// form's name.
    NonUniformZone,
    /// An intersection or orientation plane the zone lies by (RP 4.1 §6.9.2.1).
    AffectedPlane {
        /// The plane's shape aspect.
        aspect: u64,
    },
    /// The value holds for each unit of length or area, not for the whole feature (RP 4.1
    /// §6.9.6).
    UnitBasis {
        /// The unit's size: a length, a circle's diameter, a square's side or a rectangle's
        /// first side.
        size_mm: Option<f64>,
        /// The unit area's kind (`CIRCULAR`, `RECTANGULAR`, `SQUARE`); none for a length.
        area: Option<String>,
        /// A rectangle's second side.
        second_mm: Option<f64>,
    },
    /// An unequally disposed zone (Ⓤ, RP 4.1 §6.9.4).
    Disposition {
        /// The part of the zone that lies outside the material.
        displacement_mm: Option<f64>,
    },
    /// The most a tolerance with a material condition may grow to (RP 4.1 §6.9.5).
    MaximumTolerance {
        /// That value.
        value_mm: Option<f64>,
    },
    /// A note of a dimension without words, or a second one of RP 4.1 Table 7. A modifier the
    /// record holds, one that is not of Table 8 by its words
    /// ([`Modifier::Other`](super::Modifier::Other)).
    DimensionNote(String),
    /// A qualifier of a dimension's nominal value beside the [`Bound`](super::Bound) the record
    /// holds (RP 4.1 Table 6: `maximum`, `minimum`, `average`), or any of a deviation or a limit
    /// (`designed`, NIST's `ctc_05`).
    ValueQualifier(String),
    /// A number format (RP 4.1 §5.4) that is not of Table 9's forms, a second one, or one of a
    /// number in a unit that is no [`Unit`](super::Unit).
    NumberFormat(String),
    /// Of the limits a dimension states as values (RP 4.1 §5.2.4) one is no number or in the
    /// wrong unit; the other, if there is one, is in the record's
    /// [`Range`](super::Range).
    ValueRange {
        /// The lower limit the record holds.
        lower: Option<f64>,
        /// The upper limit the record holds.
        upper: Option<f64>,
    },
    /// The name of a dimension's value that is no tolerance principle of RP 4.1 Table 5.
    TolerancePrinciple(String),
    /// Another datum of the part has the same letters: a reference names one of them by
    /// [`DatumRef::entity`](super::DatumRef::entity).
    DuplicateDatumLetters {
        /// The letters both have.
        letters: String,
        /// The first `DATUM` of the part with them.
        first: u64,
    },
    /// Something else on the record that the reader has no reading for, by its entity's name
    /// (`RUNOUT_ZONE_DEFINITION`, `DIRECTED_TOLERANCE_ZONE`).
    Entity(String),
    /// The record has more losses than the reader lists: of one record 64, of a file as many as
    /// it has entities and 1024 more.
    More,
}

/// A loss of a record that was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Partial {
    /// The record's entity: the tolerance, the dimension or the `DATUM`.
    pub entity: u64,
    /// What it does not hold.
    pub lost: Loss,
}

impl Read {
    /// Every loss with its entity: those of the records read, then those of the entities skipped.
    /// A file's projected zones, say, are all here, whether their tolerances were read or not.
    pub fn losses(&self) -> impl Iterator<Item = (u64, &Loss)> {
        let partial = self.partial.iter().map(|p| (p.entity, &p.lost));
        let skipped = self
            .skipped
            .iter()
            .flat_map(|s| s.lost.iter().map(|l| (s.entity, l)));
        partial.chain(skipped)
    }
}

/// The most losses listed of one record. Records share zones, datum systems and values, so
/// without a bound a file could ask for the product of two of its counts.
const MAX_LOSSES: usize = 64;

/// The most characters kept of a word or a text of the file: more than any name of RP 4.1 has.
/// Records share those too.
const MAX_TEXT: usize = 200;

/// The losses of one record, each once.
#[derive(Default)]
struct Lost(Vec<Loss>);

impl Lost {
    fn push(&mut self, loss: Loss) {
        if self.full() || self.0.contains(&loss) {
            return;
        }
        self.0.push(if self.0.len() == MAX_LOSSES {
            Loss::More
        } else {
            loss
        });
    }

    /// Whether nothing more is listed.
    fn full(&self) -> bool {
        self.0.len() > MAX_LOSSES
    }
}

pub(super) fn clip(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

/// The entities of RP 4.1 that are records of their own and that the reader has no reading for,
/// the most telling name of a complex instance first: a size as an angle, a size or a location
/// along a path, and a geometric tolerance of no [`ToleranceKind`].
const UNREAD: [&str; 8] = [
    "GEOMETRIC_TOLERANCE",
    "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE",
    "GEOMETRIC_TOLERANCE_WITH_MODIFIERS",
    "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT",
    "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT",
    "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE",
    "UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE",
    "MODIFIED_GEOMETRIC_TOLERANCE",
];

/// The kind of `e`, where it is a record of a kind the reader has no reading for. Asked of what
/// is no dimension and no tolerance the reader reads.
pub(super) fn unread(e: &Instance) -> Option<&'static str> {
    UNREAD.into_iter().find(|n| e.has(n))
}

/// The records of a complex tolerance the reader reads or names a loss of its own for.
const TOLERANCE_RECORDS: [&str; 7] = [
    "GEOMETRIC_TOLERANCE",
    "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE",
    "GEOMETRIC_TOLERANCE_WITH_MODIFIERS",
    "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT",
    "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT",
    "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE",
    "UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE",
];

/// The records of a complex dimension beside its [`ENTITIES`] and [`COMPOSITES`].
const DIMENSION_RECORDS: [&str; 2] = ["SHAPE_ASPECT", "SHAPE_ASPECT_RELATIONSHIP"];

/// The members of a set attribute: a list's, or the one value some files write without the list
/// (RP 4.1's own examples do).
pub(super) fn members(p: Option<&Param>) -> &[Param] {
    match p {
        None | Some(Param::Unset | Param::Derived) => &[],
        Some(p) => p.as_list().unwrap_or(core::slice::from_ref(p)),
    }
}

/// The modifiers of the tolerance `e`.
pub(super) fn modifiers(e: &Instance) -> &[Param] {
    members(
        e.record("GEOMETRIC_TOLERANCE_WITH_MODIFIERS")
            .and_then(|p| p.first()),
    )
}

/// The word of a tolerance's or a datum reference's modifier; none for one that is not a word.
fn word(modifier: &Param) -> Option<&str> {
    match modifier {
        Param::Typed { value, .. } => value.as_enum(),
        p => p.as_enum(),
    }
}

/// The material modifier the record holds: the first of `modifiers`.
pub(super) fn material(modifiers: &[Param]) -> Option<Material> {
    modifiers
        .iter()
        .find_map(|m| word(m).and_then(Material::of))
}

/// A zone form's name (RP 4.1 Table 13) as the record's zone, and what that leaves out. A zone
/// between lines or surfaces is a width. A form with no name, or named `unknown`, says that the
/// zone is not known; nothing is lost by saying the same.
fn form(name: &str) -> (Zone, Option<Loss>) {
    const DIAMETER: [&str; 3] = [
        "cylindrical or circular",
        "within a circle",
        "within a cylinder",
    ];
    const SPHERICAL: [&str; 2] = ["spherical", "within a sphere"];
    const WIDTH: [&str; 8] = [
        "between two concentric circles",
        "between two equidistant curves",
        "between two coaxial cylinders",
        "between two equidistant surfaces",
        "between two parallel circles on a conical surface",
        "between two parallel circles of the same diameter",
        "between two equidistant complex lines or two parallel straight lines",
        "between two equidistant complex surfaces or two parallel planes",
    ];
    const TAPERED: [&str; 2] = [
        "between two non-equidistant complex lines or two non-parallel straight lines",
        "between two non-equidistant complex surfaces or two non-parallel planes",
    ];
    let name = name.trim();
    let is = |names: &[&str]| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    if is(&DIAMETER) {
        (Zone::Diameter, None)
    } else if is(&SPHERICAL) {
        (Zone::SphericalDiameter, None)
    } else if is(&WIDTH) {
        (Zone::Width, None)
    } else if is(&TAPERED) {
        (Zone::Width, Some(Loss::NonUniformZone))
    } else if is(&["non uniform"]) {
        (Zone::Unknown, Some(Loss::NonUniformZone))
    } else if is(&["", "unknown"]) {
        (Zone::Unknown, None)
    } else {
        (Zone::Unknown, Some(Loss::ZoneForm(clip(name))))
    }
}

impl Reader<'_> {
    /// The zone of the tolerance `id`: that of its (last) `TOLERANCE_ZONE`, a width without one.
    pub(super) fn zone(&self, id: u64) -> Zone {
        self.zones
            .get(&id)
            .and_then(|z| z.last())
            .map_or(Zone::Width, |z| self.form(*z).0)
    }

    /// The form of the `TOLERANCE_ZONE` `zone`.
    fn form(&self, zone: u64) -> (Zone, Option<Loss>) {
        let name = self.form_name(zone);
        name.map_or_else(
            || (Zone::Unknown, Some(Loss::ZoneForm(String::new()))),
            form,
        )
    }

    fn form_name(&self, zone: u64) -> Option<&str> {
        let zone = zone_params(self.ex.get(zone)?)?;
        let form = self.ex.get(zone.get(1)?.as_ref_id()?)?;
        form.record("TOLERANCE_ZONE_FORM")?.first()?.as_str()
    }

    /// A length in mm; none for what is not one.
    fn length(&self, p: Option<&Param>) -> Option<f64> {
        let (v, _, is_angle) = self.measure(p?.as_ref_id()?).ok()?;
        (v.is_finite() && !is_angle).then_some(v)
    }

    /// What the file says of the entity `id`, a tolerance or a dimension, that its record does
    /// not hold; nothing for any other entity.
    fn losses(&self, id: u64) -> Vec<Loss> {
        let mut lost = Lost::default();
        if let Some(e) = self.ex.get(id) {
            let tolerance = e.records().iter().any(|r| {
                TOLERANCE_RECORDS.contains(&r.name.as_str()) || ToleranceKind::of(&r.name).is_some()
            });
            if tolerance {
                self.tolerance_losses(id, e, &mut lost);
            } else if self.values.contains_key(&id) {
                self.dimension_losses(id, e, &mut lost);
            }
        }
        lost.0
    }

    /// [`Reader::losses`], as long as `room` for losses is left in the read.
    pub(super) fn losses_within(&self, id: u64, room: &mut usize) -> Vec<Loss> {
        let lost = self.losses(id);
        match room.checked_sub(lost.len()) {
            Some(left) => {
                *room = left;
                lost
            }
            None => vec![Loss::More],
        }
    }

    /// The datums of a part with the letters of one before them.
    pub(super) fn duplicate_letters(&self) -> Vec<Partial> {
        let mut first: BTreeMap<(Option<u64>, &str), u64> = BTreeMap::new();
        let mut out = Vec::new();
        for (id, _) in self.ex.instances() {
            let Some(letters) = self.datum_letters(id) else {
                continue;
            };
            let first = *first.entry((self.shape(id), letters)).or_insert(id);
            if first != id {
                out.push(Partial {
                    entity: id,
                    lost: Loss::DuplicateDatumLetters {
                        letters: clip(letters),
                        first,
                    },
                });
            }
        }
        out
    }

    fn tolerance_losses(&self, id: u64, e: &Instance, lost: &mut Lost) {
        let held = material(modifiers(e));
        for m in modifiers(e) {
            let word = word(m).unwrap_or("");
            if held.is_none() || Material::of(word) != held {
                lost.push(Loss::Modifier(clip(word)));
            }
            if lost.full() {
                return;
            }
        }
        if e.is_complex() {
            for r in e.records() {
                let p = r.params.first();
                match r.name.as_str() {
                    "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT" => {
                        let area = e.record("GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT");
                        lost.push(self.unit_basis(p, area));
                    }
                    // Named with its size above; alone it has none.
                    "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT" => {
                        if !e.has("GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT") {
                            lost.push(self.unit_basis(None, Some(&r.params)));
                        }
                    }
                    "UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE" => lost.push(Loss::Disposition {
                        displacement_mm: self.length(p),
                    }),
                    "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE" => {
                        lost.push(Loss::MaximumTolerance {
                            value_mm: self.length(p),
                        });
                    }
                    n if TOLERANCE_RECORDS.contains(&n) || ToleranceKind::of(n).is_some() => {}
                    n => lost.push(Loss::Entity(clip(n))),
                }
            }
        }
        self.datum_losses(e, lost);
        self.zone_losses(id, lost);
        let toleranced = e
            .record("GEOMETRIC_TOLERANCE")
            .unwrap_or_else(|| e.params())
            .get(3)
            .and_then(Param::as_ref_id);
        if let Some(aspect) = toleranced {
            self.plane_losses(aspect, lost);
        }
    }

    fn unit_basis(&self, size: Option<&Param>, area: Option<&[Param]>) -> Loss {
        Loss::UnitBasis {
            size_mm: self.length(size),
            area: area.map(|a| clip(a.first().and_then(Param::as_enum).unwrap_or(""))),
            second_mm: self.length(area.and_then(|a| a.get(1))),
        }
    }

    /// The modifiers of the datum references of the tolerance `e`.
    fn datum_losses(&self, e: &Instance, lost: &mut Lost) {
        let refs = |p: Option<&Param>| -> Vec<&Instance> {
            members(p)
                .iter()
                .filter_map(|r| self.ex.get(r.as_ref_id()?))
                .collect()
        };
        for system in refs(Self::systems(e)) {
            if system.name() != "DATUM_SYSTEM" {
                continue;
            }
            for c in refs(system.params().get(4)) {
                self.reference_losses(c, lost);
                if let Some(Param::Typed { name, value }) = c.params().get(4)
                    && name == "COMMON_DATUM_LIST"
                {
                    for element in refs(Some(&**value)) {
                        self.reference_losses(element, lost);
                        if lost.full() {
                            return;
                        }
                    }
                }
                if lost.full() {
                    return;
                }
            }
        }
    }

    /// The modifiers of one datum reference compartment or element.
    fn reference_losses(&self, reference: &Instance, lost: &mut Lost) {
        let modifiers = members(reference.params().get(5));
        let held = material(modifiers);
        if modifiers.is_empty() {
            return;
        }
        let letters = reference
            .params()
            .get(4)
            .and_then(Param::as_ref_id)
            .and_then(|d| self.datum_letters(d))
            .map_or_else(String::new, clip);
        for m in modifiers {
            let valued = m.as_ref_id().and_then(|m| self.ex.get(m));
            let (word, value_mm) = match valued {
                Some(v) => (
                    v.params().first().and_then(Param::as_enum),
                    self.length(v.params().get(1)),
                ),
                None => (word(m), None),
            };
            let word = word.unwrap_or("");
            if valued.is_some() || held.is_none() || Material::of(word) != held {
                lost.push(Loss::DatumModifier {
                    letters: letters.clone(),
                    word: clip(word),
                    value_mm,
                });
            }
            if lost.full() {
                return;
            }
        }
    }

    /// What the zones of the tolerance `id` say beyond [`Reader::zone`].
    fn zone_losses(&self, id: u64, lost: &mut Lost) {
        let held = self.zone(id);
        for &zone in self.zones.get(&id).map_or(&[][..], Vec::as_slice) {
            let (shape, loss) = self.form(zone);
            match loss {
                Some(loss) => lost.push(loss),
                None if shape != held => {
                    lost.push(Loss::ZoneForm(clip(self.form_name(zone).unwrap_or(""))));
                }
                None => {}
            }
            for r in self.ex.get(zone).map_or(&[][..], Instance::records) {
                if !matches!(r.name.as_str(), "TOLERANCE_ZONE" | "SHAPE_ASPECT") {
                    lost.push(Loss::Entity(clip(&r.name)));
                }
            }
            for &definition in self.definitions.get(&zone).map_or(&[][..], Vec::as_slice) {
                let Some(d) = self.ex.get(definition) else {
                    continue;
                };
                for r in d.records() {
                    match r.name.as_str() {
                        "PROJECTED_ZONE_DEFINITION" | "PROJECTED_ZONE_DEFINITION_WITH_OFFSET" => {
                            let own = if d.is_complex() { 1 } else { 3 };
                            lost.push(Loss::ProjectedZone {
                                definition,
                                length_mm: self.length(r.params.get(own)),
                            });
                            if r.name.ends_with("_OFFSET") {
                                lost.push(Loss::Entity(r.name.clone()));
                            }
                        }
                        "NON_UNIFORM_ZONE_DEFINITION" => lost.push(Loss::NonUniformZone),
                        // The kind of definition is in another record.
                        "TOLERANCE_ZONE_DEFINITION" if d.is_complex() => {}
                        name => lost.push(Loss::Entity(clip(name))),
                    }
                }
                if lost.full() {
                    return;
                }
            }
            self.plane_losses(zone, lost);
            if lost.full() {
                return;
            }
        }
    }

    /// The affected planes related to `aspect`, a zone or a toleranced feature.
    fn plane_losses(&self, aspect: u64, lost: &mut Lost) {
        for &plane in self.planes.get(&aspect).map_or(&[][..], Vec::as_slice) {
            lost.push(Loss::AffectedPlane { aspect: plane });
            if lost.full() {
                return;
            }
        }
    }

    /// What the dimension `id` says that its record has no field for.
    fn dimension_losses(&self, id: u64, e: &Instance, lost: &mut Lost) {
        for r in e.records() {
            let n = r.name.as_str();
            // A simple instance's one record is its kind, which is read or skipped by name.
            let known = ENTITIES.contains(&n) || DIMENSION_RECORDS.contains(&n);
            if e.is_complex() && !known && !COMPOSITES.contains(&n) {
                lost.push(Loss::Entity(clip(n)));
            }
        }
        for deviation in self.deviation_measures(id).into_iter().flatten() {
            self.qualifier_losses(deviation, false, lost);
        }
        let Some(rep) = self.values.get(&id).and_then(|r| self.ex.get(*r)) else {
            return;
        };
        if let Some(name) = rep.params().first().and_then(Param::as_str)
            && !name.trim().is_empty()
            && Principle::of(name).is_none()
        {
            lost.push(Loss::TolerancePrinciple(clip(name)));
        }
        let items = members(rep.params().get(1));
        self.note_losses(items, lost);
        let angle = e.has("ANGULAR_SIZE") || e.has("ANGULAR_LOCATION");
        if let (range, true) = self.range(items, angle) {
            let range = range.unwrap_or_default();
            lost.push(Loss::ValueRange {
                lower: range.lower.map(|l| l.value),
                upper: range.upper.map(|l| l.value),
            });
        }
        for item in items.iter().filter_map(Param::as_ref_id) {
            let Some(x) = self.ex.get(item) else {
                continue;
            };
            if x.name() == "COMPOUND_REPRESENTATION_ITEM" {
                let others = grouped(x)
                    .iter()
                    .take(MAX_NOTES)
                    .filter_map(|m| self.ex.get(m.as_ref_id()?))
                    .filter(|m| m.name() != "DESCRIPTIVE_REPRESENTATION_ITEM");
                for m in others {
                    lost.push(Loss::Entity(clip(m.name())));
                }
            } else if x.name() != "DESCRIPTIVE_REPRESENTATION_ITEM" {
                match label(x) {
                    "nominal value" => self.qualifier_losses(item, true, lost),
                    "lower limit" | "upper limit" => self.qualifier_losses(item, false, lost),
                    _ => lost.push(Loss::Entity(clip(x.name()))),
                }
            }
            if lost.full() {
                return;
            }
        }
    }

    /// The notes of a dimension that are neither its qualifier nor one of its modifiers: a
    /// second one of Table 7, one without words.
    fn note_losses(&self, items: &[Param], lost: &mut Lost) {
        let notes = self.notes(items);
        let (held, modifiers) = (self.qualifier(items), self.modifiers(items));
        for note in notes.iter().take(MAX_NOTES) {
            let kept = match Qualifier::of(note) {
                Some(q) => held == Some(q),
                None => modifiers.contains(&Modifier::of(&clip(note))),
            };
            if !kept {
                lost.push(Loss::DimensionNote(clip(note)));
            }
        }
        if notes.len() > MAX_NOTES {
            lost.push(Loss::More);
        }
    }

    /// The qualifiers of the measure `id` that the record does not hold: one that is no bound of
    /// a `nominal` value, a number format of another form or in a unit that is not known, and
    /// any other kind.
    fn qualifier_losses(&self, id: u64, nominal: bool, lost: &mut Lost) {
        let bound = self.bound(id).filter(|_| nominal);
        let format = self.format(id);
        for q in self.qualifiers(id) {
            let text = q.params().first().and_then(Param::as_str).unwrap_or("");
            match q.name() {
                "TYPE_QUALIFIER" => {
                    if bound.is_none() || Bound::of(text) != bound {
                        lost.push(Loss::ValueQualifier(clip(text)));
                    }
                }
                "VALUE_FORMAT_TYPE_QUALIFIER" => {
                    let held = format.map(|f| Format { unit: None, ..f });
                    if held.is_none() || Format::of(text) != held {
                        lost.push(Loss::NumberFormat(clip(text)));
                    }
                }
                name => lost.push(Loss::Entity(clip(name))),
            }
            if lost.full() {
                return;
            }
        }
    }
}

/// A `TOLERANCE_ZONE`'s own attributes, its tolerances and its form, whether the zone is that or
/// a kind of it (`DIRECTED_TOLERANCE_ZONE`), simple or complex; none for any other entity.
pub(super) fn zone_params(e: &Instance) -> Option<&[Param]> {
    /// The tolerance zone and its kinds.
    const ZONES: [&str; 4] = [
        "TOLERANCE_ZONE",
        "TOLERANCE_ZONE_WITH_DATUM",
        "DIRECTED_TOLERANCE_ZONE",
        "ORIENTED_TOLERANCE_ZONE",
    ];
    if e.is_complex() {
        e.record("TOLERANCE_ZONE")
    } else if ZONES.contains(&e.name()) {
        // After the shape aspect's four.
        e.params().get(4..)
    } else {
        None
    }
}

/// The tolerance zone `e` defines something of (`PROJECTED_ZONE_DEFINITION`); none for any other
/// entity.
pub(super) fn defined_zone(e: &Instance) -> Option<u64> {
    let defines = |n: &str| {
        n.strip_suffix("_WITH_OFFSET")
            .unwrap_or(n)
            .ends_with("_ZONE_DEFINITION")
    };
    if !e.records().iter().any(|r| defines(&r.name)) {
        return None;
    }
    e.record("TOLERANCE_ZONE_DEFINITION")
        .unwrap_or_else(|| e.params())
        .first()?
        .as_ref_id()
}

/// Whether a `SHAPE_ASPECT_RELATIONSHIP` of the attributes `p` relates a tolerance zone to a
/// plane it lies by (RP 4.1 §6.9.2.1).
pub(super) fn affected_plane(p: &[Param]) -> bool {
    p.iter().take(2).any(|x| {
        x.as_str()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("affected plane association"))
    })
}

/// The notes and the drawn callouts of `ex`, one entry for each of the two that it has.
pub(super) fn notes_and_callouts(ex: &Exchange) -> Vec<Skipped> {
    let (mut notes, mut callouts) = ((0, 0), (0, 0));
    let count = |(first, n): &mut (u64, usize), id| {
        if *n == 0 {
            *first = id;
        }
        *n += 1;
    };
    for (id, e) in ex.instances() {
        let note = e
            .record("PROPERTY_DEFINITION")
            .and_then(|p| p.first())
            .and_then(Param::as_str)
            .is_some_and(|n| n.trim().eq_ignore_ascii_case("semantic text"));
        if note {
            count(&mut notes, id);
        } else if e.records().iter().any(|r| r.name.ends_with("_CALLOUT")) {
            count(&mut callouts, id);
        }
    }
    let entry = |entity, why| Skipped {
        entity,
        why,
        lost: Vec::new(),
    };
    [
        (notes.1 > 0).then(|| entry(notes.0, Skip::Notes(notes.1))),
        (callouts.1 > 0).then(|| entry(callouts.0, Skip::Callouts(callouts.1))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

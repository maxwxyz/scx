// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! What the zones of a file's tolerances hold, each zone read once. Any number of tolerances may
//! be of one zone, and any number of its projections from one feature, so what is read and what is
//! handed to a tolerance is within the room of the read ([`Room`](super::losses::Room)): past it a
//! tolerance has none of its zone's projections and planes, and [`losses`](super::losses) names
//! them.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::exchange::{Instance, Param};
use scx_p21::units::Units;

use super::losses::{Room, attributes, compartments};
use super::{AffectedPlane, FileItem, FrameIds, Projection, Reader, ZoneDirection, ZoneWithDatum};

/// What one zone holds, by the file's entities: the definition of each projection, the shape
/// aspect of each plane.
#[derive(Default)]
struct HeldZone {
    projections: Vec<(u64, Projection<FileItem>)>,
    planes: Vec<(u64, AffectedPlane)>,
    /// How many visits handing them to one tolerance takes.
    size: usize,
}

/// The units of each representation context, none where they cannot be read.
pub(super) type ContextUnits = BTreeMap<Option<u64>, Option<Units>>;

/// The zones read so far.
#[derive(Default)]
pub(super) struct HeldZones {
    zones: BTreeMap<u64, HeldZone>,
    units: ContextUnits,
    /// The tolerances there was no room for their zone's projections and planes.
    without: BTreeSet<u64>,
    /// Frames that hold the zone's own datum system and direction or orientation.
    pub(super) directed: BTreeSet<u64>,
}

impl HeldZones {
    /// The definitions of the projections and the aspects of the planes that the record of the
    /// tolerance `id` holds of `zone`.
    pub(super) fn of(&self, id: u64, zone: u64) -> (Vec<u64>, Vec<u64>) {
        let held = self.zones.get(&zone);
        held.filter(|_| !self.without.contains(&id))
            .map_or_else(Default::default, |z| {
                let projections = z.projections.iter().map(|p| p.0).collect();
                (projections, z.planes.iter().map(|p| p.0).collect())
            })
    }
}

impl Reader<'_> {
    /// A plane angle in radians, never a length or a number without a unit.
    fn zone_angle(&self, value: &Param) -> Option<f64> {
        let (v, _, angle) = self.measure(value.as_ref_id()?).ok()?;
        (angle && v.is_finite()).then_some(v)
    }

    /// The two subtypes are alternatives. An oriented zone takes an angle exactly when
    /// angular (ISO 10303-47, oriented_tolerance_zone WR1).
    fn direction(&self, e: &Instance) -> Option<ZoneDirection> {
        use ZoneDirection as D;
        let directed = "DIRECTED_TOLERANCE_ZONE";
        let oriented = "ORIENTED_TOLERANCE_ZONE";
        match (e.has(directed), e.has(oriented)) {
            (true, false) => {
                let [word] = attributes(e, directed, 7) else {
                    return None;
                };
                match word.as_enum()? {
                    "PARALLEL" => Some(D::DirectedParallel),
                    "PERPENDICULAR" => Some(D::DirectedPerpendicular),
                    "INCLUDING" => Some(D::Including),
                    "SYMMETRICAL_TO" => Some(D::SymmetricalTo),
                    "ANGULAR" => Some(D::DirectedAngular),
                    _ => None,
                }
            }
            (false, true) => {
                let [word, angle] = attributes(e, oriented, 7) else {
                    return None;
                };
                match (word.as_enum()?, angle) {
                    ("PARALLEL", Param::Unset) => Some(D::OrientedParallel),
                    ("PERPENDICULAR", Param::Unset) => Some(D::OrientedPerpendicular),
                    ("ANGULAR", value) => Some(D::OrientedAngular(self.zone_angle(value)?)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Keep a zone's direction only with its own complete datum system. In particular,
    /// never borrow the frame's system when a zone has none.
    pub(super) fn zone_with_datum(
        &self,
        zone: u64,
        shape: u64,
        room: &mut Room,
        ids: &mut FrameIds,
    ) -> Option<ZoneWithDatum> {
        let e = self.find(zone)?;
        let direction = self.direction(e)?;
        let system = zone_system(e)?;
        let id = system.as_ref_id()?;
        let parts = compartments(self.find(id)?)?;
        if !(1..=3).contains(&parts.len())
            || self.shape(zone) != Some(shape)
            || self.shape(id) != Some(shape)
        {
            return None;
        }
        for part in parts {
            let c = part.as_ref_id()?;
            if !self.find(c)?.has("DATUM_REFERENCE_COMPARTMENT") || self.shape(c) != Some(shape) {
                return None;
            }
        }
        let systems = core::slice::from_ref(system);
        let (datums, references) = self.read_systems(systems, shape, room).ok()?;
        for c in &datums {
            let mut letters = BTreeSet::new();
            if c.0.is_empty() {
                return None;
            }
            for d in &c.0 {
                if d.letters.is_empty() || !letters.insert(&d.letters) {
                    return None;
                }
            }
        }
        ids.datums.extend(references.datums);
        room.zones.directed.insert(ids.entity);
        Some(ZoneWithDatum { direction, datums })
    }

    /// The projections and the planes the record of the tolerance `id` holds of its `zone`: all
    /// that the zone holds, or none where they are more than the `left` visits.
    pub(super) fn of_zone(
        &self,
        id: u64,
        zone: u64,
        zones: &mut HeldZones,
        left: &mut usize,
    ) -> (Vec<Projection<FileItem>>, Vec<AffectedPlane>) {
        let units = &mut zones.units;
        let held = zones.zones.entry(zone).or_insert_with(|| {
            let projections = self.projections(zone, left);
            let planes = self.affected_planes(zone, units);
            let from = projections.iter().map(|(_, p)| match &*p.from {
                [] => 1,
                from => from.iter().map(size).sum(),
            });
            let size = from.sum::<usize>() + planes.len();
            HeldZone {
                projections,
                planes,
                size,
            }
        });
        let Some(rest) = left.checked_sub(held.size) else {
            zones.without.insert(id);
            return Default::default();
        };
        *left = rest;
        (
            held.projections.iter().map(|p| p.1.clone()).collect(),
            held.planes.iter().map(|p| p.1).collect(),
        )
    }
}

/// A system on the zone itself follows the four shape aspect and two zone attributes.
pub(super) fn zone_system(e: &Instance) -> Option<&Param> {
    attributes(e, "TOLERANCE_ZONE_WITH_DATUM", 6).first()
}

/// How many entities `item` names.
fn size(item: &FileItem) -> usize {
    match item {
        FileItem::CentreOf(faces) => faces.len(),
        _ => 1,
    }
}

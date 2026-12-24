// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! What a geometric tolerance says beside its kind, value and datums (CAx-IF recommended practice
//! 4.1, RP 4.1): its modifiers and those of its datum references (§6.9.3, §6.9.7), its zone with
//! its projections and planes (§6.9.2), and its unit, shift and upper limit (§6.9.4-6).
//!
//! Each function gives what a record holds of it. [`losses`](super::losses) asks the same
//! functions and names the rest, so what is neither held nor named cannot be.

use scx_p21::exchange::{Instance, Param};

use super::losses::{MAX_TEXT, defined_zone, members, modifiers, word, zone_params};
use super::{
    AffectedPlane, DatumModifier, DatumValue, FileItem, PerUnit, Projection, Reader, Skip,
    ToleranceModifier, Zone,
};

/// The most modifiers, projections and planes one record holds, more than the tables have: a
/// file's records share datum systems and zones, so without a bound it could ask for the product
/// of two of its counts.
const MAX_HELD: usize = 64;

/// The word of a modifier a record can hold: not empty and not past what is kept of a text.
fn short(modifier: &Param) -> Option<&str> {
    word(modifier).filter(|w| !w.is_empty() && w.len() <= MAX_TEXT)
}

/// The modifiers the record of the tolerance `e` holds: those of its first [`MAX_HELD`] that have
/// a word, each once, a word of no table as it is.
pub(super) fn held_modifiers(e: &Instance) -> Vec<ToleranceModifier> {
    let mut out = Vec::new();
    for m in modifiers(e).iter().take(MAX_HELD).filter_map(short) {
        let m = ToleranceModifier::of(m);
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// The `PROJECTED_ZONE_DEFINITION` attributes of `e`, its feature and its length, simple or
/// complex; none for any other entity.
pub(super) fn projection_params(e: &Instance) -> Option<&[Param]> {
    if e.is_complex() {
        return e.record("PROJECTED_ZONE_DEFINITION");
    }
    matches!(
        e.name(),
        "PROJECTED_ZONE_DEFINITION" | "PROJECTED_ZONE_DEFINITION_WITH_OFFSET"
    )
    .then(|| e.params().get(2..))
    .flatten()
}

impl Reader<'_> {
    /// A positive length in mm.
    fn size(&self, p: Option<&Param>) -> Option<f64> {
        self.length(p).filter(|v| *v > 0.0)
    }

    /// The modifier `m` of a datum reference, where a record can hold it: a word, or a kind and
    /// its positive value.
    pub(super) fn datum_modifier(&self, m: &Param) -> Option<DatumModifier> {
        let Some(valued) = m.as_ref_id() else {
            return short(m).map(DatumModifier::of);
        };
        let v = self
            .ex
            .get(valued)
            .filter(|v| v.name() == "DATUM_REFERENCE_MODIFIER_WITH_VALUE")?;
        Some(DatumModifier::Valued {
            kind: DatumValue::of(v.params().first().and_then(short)?),
            value_mm: self.size(v.params().get(1))?,
        })
    }

    /// The modifiers a record holds of the datum reference compartment or element `reference`.
    pub(super) fn held_datum_modifiers(&self, reference: &Instance) -> Vec<DatumModifier> {
        let mut out = Vec::new();
        for m in members(reference.params().get(5)).iter().take(MAX_HELD) {
            if let Some(m) = self.datum_modifier(m)
                && !out.contains(&m)
            {
                out.push(m);
            }
        }
        out
    }

    /// The unit the value of the tolerance `e` holds for; none for no unit, and for one that
    /// cannot be read whole.
    pub(super) fn per_unit(&self, e: &Instance) -> Option<PerUnit> {
        let size = self.size(e.record("GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT")?.first())?;
        let Some(area) = e.record("GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT") else {
            return PerUnit::of(None, size, None);
        };
        let second = match area.get(1) {
            None | Some(Param::Unset | Param::Derived) => None,
            p => Some(self.size(p)?),
        };
        PerUnit::of(Some(area.first()?.as_enum()?), size, second)
    }

    /// The shift of the unequally disposed zone of the tolerance `e`.
    pub(super) fn unequal(&self, e: &Instance) -> Option<f64> {
        self.length(e.record("UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE")?.first())
    }

    /// The upper limit of the value of the tolerance `e`.
    pub(super) fn upper_limit(&self, e: &Instance) -> Option<f64> {
        self.length(
            e.record("GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE")?
                .first(),
        )
    }

    /// The `TOLERANCE_ZONE` the record of the tolerance `id` holds: its last.
    pub(super) fn held_zone(&self, id: u64) -> Option<u64> {
        self.zones.get(&id)?.last().copied()
    }

    /// The name of the form of the `TOLERANCE_ZONE` `zone`.
    pub(super) fn form_name(&self, zone: u64) -> Option<&str> {
        let zone = zone_params(self.ex.get(zone)?)?;
        let form = self.ex.get(zone.get(1)?.as_ref_id()?)?;
        form.record("TOLERANCE_ZONE_FORM")?.first()?.as_str()
    }

    /// The shape of the `TOLERANCE_ZONE` `zone`; none where it leads to no form, or to one with
    /// a longer name than is kept.
    pub(super) fn form(&self, zone: u64) -> Option<Zone> {
        self.form_name(zone)
            .filter(|n| n.len() <= MAX_TEXT)
            .map(Zone::of)
    }

    /// The definitions of the `TOLERANCE_ZONE` `zone`, in file order.
    pub(super) fn zone_definitions(&self, zone: u64) -> &[u64] {
        self.definitions.get(&zone).map_or(&[], Vec::as_slice)
    }

    /// Whether a definition of `zone` says that it is not uniform.
    pub(super) fn non_uniform(&self, zone: u64) -> bool {
        self.zone_definitions(zone).iter().any(|d| {
            self.ex
                .get(*d)
                .is_some_and(|e| e.has("NON_UNIFORM_ZONE_DEFINITION"))
        })
    }

    /// The projections of `zone` a record holds, by their definitions: those with a length and a
    /// feature, which may name no item.
    pub(super) fn projections(&self, zone: u64) -> Vec<(u64, Projection<FileItem>)> {
        let read = |d: u64| {
            let e = self.ex.get(d).filter(|e| defined_zone(e) == Some(zone))?;
            let p = projection_params(e)?;
            let from = match self.items(p.first()?.as_ref_id()?) {
                Ok(items) => items,
                Err(Skip::NoItems) => Vec::new(),
                Err(_) => return None,
            };
            let length_mm = self.size(p.get(1))?;
            Some((d, Projection { length_mm, from }))
        };
        let definitions = self.zone_definitions(zone).iter();
        definitions
            .take(MAX_HELD)
            .filter_map(|&d| read(d))
            .collect()
    }

    /// The planes `zone` lies by that a record holds, by their shape aspects: those given as a
    /// placement or as a line of two points.
    pub(super) fn affected_planes(&self, zone: u64) -> Vec<(u64, AffectedPlane)> {
        let planes = self.planes.get(&zone).map_or(&[][..], Vec::as_slice).iter();
        planes
            .take(MAX_HELD)
            .filter_map(|&aspect| Some((aspect, self.affected_plane(aspect)?)))
            .collect()
    }

    fn affected_plane(&self, aspect: u64) -> Option<AffectedPlane> {
        let [item] = self.usages.get(&aspect)?.as_slice() else {
            return None;
        };
        let rep = self.ex.get(*self.representations.get(&aspect)?)?;
        let context = rep.params().get(2).and_then(Param::as_ref_id);
        let units = crate::units::resolve(self.ex, context, None).ok()?.units;
        let geometry = scx_p21::part42::read::Reader::new(self.ex, units);
        let e = self.ex.get(*item)?;
        match e.name() {
            "AXIS2_PLACEMENT_3D" => {
                let placement = geometry.placement(*item).ok()?;
                crate::geom::frame(&placement).map(AffectedPlane::Plane)
            }
            "POLYLINE" => {
                let [from, to] = members(e.params().get(1)) else {
                    return None;
                };
                let point = |p: &Param| geometry.point(p.as_ref_id()?).ok();
                let (from, to) = (point(from)?, point(to)?);
                (from != to).then_some(AffectedPlane::Line { from, to })
            }
            _ => None,
        }
    }
}

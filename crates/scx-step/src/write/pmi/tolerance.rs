// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! What a geometric tolerance says beside its kind, value and datums, written: its modifiers,
//! unit, shift and upper limit as records of the tolerance itself, its zone with its projections
//! and planes as entities on it (CAx-IF recommended practice 4.1 §6.9.2-7). The reading is
//! `pmi/tolerance.rs`. A tolerance with none of it is written as before.

use scx_num::frame::Frame;
use scx_p21::exchange::{Param, Record as P21Record};

use super::super::{axis_item, geometry, p42, r, refs, s};
use super::{E, Out, PmiCause, R, centre, logical, real};
use crate::pmi::{
    AffectedPlane, DatumModifier, DatumRef, On, Record, Tolerance, ToleranceModifier,
};

/// A datum reference in a datum system's name: its letters and each modifier in parentheses,
/// `A(M)`. Two systems with one name are one, so a name says every modifier.
pub(super) fn reference_name(d: &DatumRef) -> String {
    let mut name = d.letters.clone();
    for m in &d.modifiers {
        let word = match m {
            DatumModifier::MaximumMaterial => "M".to_owned(),
            DatumModifier::LeastMaterial => "L".to_owned(),
            DatumModifier::Valued { kind, value_mm } => format!("{} {value_mm:?}", kind.word()),
            m => m.word().to_owned(),
        };
        name.push('(');
        name.push_str(&word);
        name.push(')');
    }
    name
}

fn word(word: &str) -> Param {
    Param::Enum(word.to_owned())
}

impl Out<'_, '_, '_> {
    /// A length in mm.
    pub(super) fn length(&mut self, mm: f64) -> R<u64> {
        let unit = self.at.mm;
        self.add(
            "LENGTH_MEASURE_WITH_UNIT",
            vec![Param::typed("LENGTH_MEASURE", real(mm)), r(unit)],
        )
    }

    /// A datum reference's modifiers.
    pub(super) fn datum_modifiers(&mut self, modifiers: &[DatumModifier]) -> R<Param> {
        if modifiers.is_empty() {
            return Ok(Param::Unset);
        }
        let mut list = Vec::with_capacity(modifiers.len());
        for m in modifiers {
            list.push(match m {
                DatumModifier::Valued { kind, value_mm } => {
                    let value = self.length(*value_mm)?;
                    r(self.add(
                        "DATUM_REFERENCE_MODIFIER_WITH_VALUE",
                        vec![word(kind.word()), r(value)],
                    )?)
                }
                m => Param::typed("SIMPLE_DATUM_REFERENCE_MODIFIER", word(m.word())),
            });
        }
        Ok(Param::List(list))
    }

    /// What the tolerance `t` is on: the shape aspect of its items, or the part's shape for one
    /// that is all over (§6.3).
    pub(super) fn toleranced(&mut self, rec: Record, t: &Tolerance<On>) -> R<u64> {
        if t.all_over {
            return Ok(self.at.pds);
        }
        let of_a_centre = matches!(t.items.as_slice(), [on] if centre::faces(&on.item).is_some());
        if t.modifiers.contains(&ToleranceModifier::CircleA) && !of_a_centre {
            // Ⓐ is of the feature's derived element, which is not product definitional
            // (`geometric_tolerance_with_modifiers` WR1).
            let p = self.four("", false);
            let aspect = self.add("SHAPE_ASPECT", p)?;
            self.usages(rec, aspect, &t.items)?;
            return Ok(aspect);
        }
        self.aspect(rec, &t.items)
    }

    /// The records of `t` that make it more than its kind: none for a plain tolerance.
    pub(super) fn tolerance_records(&mut self, t: &Tolerance<On>) -> R<Vec<P21Record>> {
        let mut records = Vec::new();
        if !t.modifiers.is_empty() {
            let words = t.modifiers.iter().map(|m| word(m.word())).collect();
            records.push(P21Record::new(
                "GEOMETRIC_TOLERANCE_WITH_MODIFIERS",
                vec![Param::List(words)],
            ));
        }
        if let Some(limit) = t.upper_limit_mm {
            let limit = self.length(limit)?;
            records.push(P21Record::new(
                "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE",
                vec![r(limit)],
            ));
        }
        if let Some(unit) = t.per_unit {
            let (size, second) = unit.sizes();
            let size = self.length(size)?;
            records.push(P21Record::new(
                "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT",
                vec![r(size)],
            ));
            if let Some(area) = unit.area() {
                let second = match second {
                    Some(v) => r(self.length(v)?),
                    None => Param::Unset,
                };
                records.push(P21Record::new(
                    "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT",
                    vec![word(area), second],
                ));
            }
        }
        if let Some(shift) = t.unequal_mm {
            let shift = self.length(shift)?;
            records.push(P21Record::new(
                "UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE",
                vec![r(shift)],
            ));
        }
        Ok(records)
    }

    /// The zone of `t`, written as `tolerance`, with what is said of it; nothing for a plain
    /// width, which has no form.
    pub(super) fn zone(&mut self, rec: Record, t: &Tolerance<On>, tolerance: u64) -> R<()> {
        let Some(form) = t.zone.name() else {
            return Ok(());
        };
        let form = self.add("TOLERANCE_ZONE_FORM", vec![s(form)])?;
        let mut p = self.four("", false);
        p.extend([refs(&[tolerance]), r(form)]);
        let zone = self.add("TOLERANCE_ZONE", p)?;
        for projection in &t.projected {
            let from = if projection.from.is_empty() {
                let p = self.four("", false);
                self.add("SHAPE_ASPECT", p)?
            } else {
                self.aspect(rec, &projection.from)?
            };
            let length = self.length(projection.length_mm)?;
            self.add(
                "PROJECTED_ZONE_DEFINITION",
                vec![r(zone), refs(&[]), r(from), r(length)],
            )?;
        }
        if t.non_uniform {
            self.add("NON_UNIFORM_ZONE_DEFINITION", vec![r(zone), refs(&[])])?;
        }
        for plane in &t.affected_planes {
            self.affected_plane(rec, zone, plane)?;
        }
        Ok(())
    }

    /// A plane `zone` lies by (§6.9.2.1, Figures 53 and 54): a shape aspect of the plane's
    /// placement, or of a line square to it, related to the zone.
    fn affected_plane(&mut self, rec: Record, zone: u64, plane: &AffectedPlane) -> R<()> {
        let (item, description) = match plane {
            AffectedPlane::Plane(frame) => (
                axis_item(self.w, "", frame)?,
                "representative plane element",
            ),
            AffectedPlane::Line { from, to } => {
                let ends = [p42::point(self.w, *from)?, p42::point(self.w, *to)?];
                (
                    self.add("POLYLINE", vec![s(""), refs(&ends)])?,
                    "representative line element",
                )
            }
        };
        let at = self.at;
        let shape = at.solid_rep.or(at.sheet_rep);
        let shape = shape.ok_or(E::Pmi((rec, PmiCause::NoItems)))?;
        let aspect = self.add(
            "SHAPE_ASPECT",
            vec![s(""), s(description), r(at.pds), logical(false)],
        )?;
        self.supplemental(shape, aspect, item)?;
        self.add(
            "SHAPE_ASPECT_RELATIONSHIP",
            vec![
                s("affected plane association"),
                Param::Unset,
                r(zone),
                r(aspect),
            ],
        )?;
        Ok(())
    }

    /// `item` as supplemental geometry beside the representation `shape`, and identified with
    /// `aspect` (RP 4.1 §5.1.4, §6.8).
    pub(super) fn supplemental(&mut self, shape: u64, aspect: u64, item: u64) -> R<()> {
        let context = self.at.ctx;
        let supplemental = self.add(
            "CONSTRUCTIVE_GEOMETRY_REPRESENTATION",
            vec![s("supplemental geometry"), refs(&[item]), r(context)],
        )?;
        self.add(
            "CONSTRUCTIVE_GEOMETRY_REPRESENTATION_RELATIONSHIP",
            vec![s("supplemental geometry"), s(""), r(shape), r(supplemental)],
        )?;
        self.add(
            "GEOMETRIC_ITEM_SPECIFIC_USAGE",
            vec![s(""), Param::Unset, r(aspect), r(supplemental), r(item)],
        )?;
        Ok(())
    }

    /// The z axis of `frame`: a point and a direction.
    pub(super) fn axis(&mut self, frame: &Frame) -> R<u64> {
        let point = p42::point(self.w, geometry::pt(frame.origin()))?;
        let along = p42::direction(self.w, geometry::arr(*frame.z()))?;
        self.add("AXIS1_PLACEMENT", vec![s("axis"), r(point), r(along)])
    }
}

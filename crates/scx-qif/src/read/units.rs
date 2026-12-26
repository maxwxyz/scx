// Written for solidcorex. Apache-2.0.
//! The units of a document's lengths and angles.
//!
//! A value is in the unit it names (`linearUnit`, `angularUnit`), which `FileUnits` states, or in
//! the primary one. What is required and measured is in the primary PMI unit where there is one
//! (`PrimaryUnitsType`).
//!
//! A unit is a name and a conversion to the SI unit, which the schema lets a document leave out.
//! Published samples do so, of QIF 3 for `degree` and of QIF 2 also for `mm` and `inch`: such a
//! unit is what its name says, not the SI unit. Where the name is not one of [`LENGTHS`] or [`ANGLES`], or says another unit than
//! the conversion does, the document does not say how large the unit is, and a value in it is
//! not read.

use core::f64::consts::PI;
use std::collections::BTreeMap;

use super::error::Malformed;
use super::tree::{At, Wrong, number};

/// What a value measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// A length, given in mm.
    Length,
    /// An angle, given in radians.
    Angle,
}

/// The names of lengths and what one of each is in mm. Case does not count.
const LENGTHS: [(&[&str], f64); 9] = [
    (
        &[
            "mm",
            "millimeter",
            "millimeters",
            "millimetre",
            "millimetres",
        ],
        1.0,
    ),
    (&["in", "inch", "inches"], 25.4),
    (&["m", "meter", "meters", "metre", "metres"], 1000.0),
    (
        &[
            "cm",
            "centimeter",
            "centimeters",
            "centimetre",
            "centimetres",
        ],
        10.0,
    ),
    (
        &[
            "um",
            "\u{B5}m",
            "\u{3BC}m",
            "micron",
            "microns",
            "micrometer",
            "micrometre",
        ],
        0.001,
    ),
    (&["km", "kilometer", "kilometre"], 1e6),
    (&["ft", "foot", "feet"], 304.8),
    (&["mi", "mile", "miles"], 1_609_344.0),
    (&["mil", "mils", "thou"], 0.0254),
];

/// The names of angles and what one of each is in radians.
const ANGLES: [(&[&str], f64); 3] = [
    (&["rad", "radian", "radians"], 1.0),
    (&["deg", "degree", "degrees"], DEGREE),
    (&["revolution", "revolutions"], 2.0 * PI),
];

const DEGREE: f64 = PI / 180.0;

/// How far a conversion may be from the unit its name says, as a part of it. Between two units
/// of the tables lies far more, and a rounded factor or a survey foot is well within.
const ANOTHER: f64 = 1e-3;

/// The factors that take a document's values to mm and radians.
#[derive(Debug, Default)]
pub(crate) struct Units {
    lengths: Table,
    angles: Table,
    assumed: Option<scx_p21::units::Units>,
}

/// How large a unit is that the document states.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Size {
    /// The factor to mm or radians.
    Of(f64),
    /// The document does not say, or says two.
    Unsaid,
}

/// The units stated for one quantity.
#[derive(Debug, Default)]
struct Table {
    named: BTreeMap<String, Size>,
    primary: Option<Size>,
    pmi: Option<Size>,
}

impl Units {
    /// Those `document` states, and `assumed` where it states no primary one.
    pub fn read(
        document: At<'_, '_>,
        assumed: Option<scx_p21::units::Units>,
    ) -> Result<Self, Wrong> {
        let mut out = Self {
            assumed,
            ..Self::default()
        };
        let Some(units) = document.only("FileUnits")? else {
            return Ok(out);
        };
        units.only("PrimaryUnits")?;
        for list in units.children() {
            let primary = list.name() == "PrimaryUnits";
            for u in list.children() {
                let (table, quantity) = match u.name() {
                    "LinearUnit" | "PMILinearUnit" => (&mut out.lengths, Quantity::Length),
                    "AngularUnit" | "PMIAngularUnit" => (&mut out.angles, Quantity::Angle),
                    _ => continue,
                };
                let (name, factor) = unit(u, quantity)?;
                if primary {
                    let slot = if u.name().starts_with("PMI") {
                        &mut table.pmi
                    } else {
                        &mut table.primary
                    };
                    if slot.replace(factor).is_some() {
                        return Err(u.wrong(Malformed::Unit));
                    }
                }
                // Two sizes under one name are none.
                table
                    .named
                    .entry(name.to_owned())
                    .and_modify(|f| {
                        if *f != factor {
                            *f = Size::Unsaid;
                        }
                    })
                    .or_insert(factor);
            }
        }
        Ok(out)
    }

    /// The factor for a PMI value of `quantity` that names the unit `name`, or none; `None`
    /// where the document does not state it.
    pub fn pmi(&self, quantity: Quantity, name: Option<&str>) -> Option<f64> {
        let (table, assumed) = match quantity {
            Quantity::Length => (&self.lengths, self.assumed.map(|a| a.len)),
            Quantity::Angle => (&self.angles, self.assumed.map(|a| a.ang)),
        };
        let stated = match name {
            Some(name) => Some(*table.named.get(name)?),
            None => table.pmi.or(table.primary),
        };
        match stated {
            Some(Size::Of(factor)) => Some(factor),
            Some(Size::Unsaid) => None,
            None => assumed,
        }
    }
}

/// The name of the unit `u` and its size.
fn unit<'t>(u: At<'t, '_>, quantity: Quantity) -> Result<(&'t str, Size), Wrong> {
    let wrong = || u.wrong(Malformed::Unit);
    let name = u.only("UnitName")?.map_or("", At::text);
    let (si, table): (_, &[(&[&str], f64)]) = match quantity {
        Quantity::Length => ("meter", &LENGTHS),
        Quantity::Angle => ("radian", &ANGLES),
    };
    if name.is_empty()
        || u.only("SIUnitName")?
            // An empty element has the value the schema fixes.
            .is_some_and(|n| !n.text().is_empty() && n.text() != si)
    {
        return Err(wrong());
    }
    let known = table
        .iter()
        .find(|(names, _)| names.iter().any(|n| n.eq_ignore_ascii_case(name)))
        .map(|u| u.1);
    let Some(c) = u.only("UnitConversion")? else {
        return Ok((name, known.map_or(Size::Unsaid, Size::Of)));
    };
    // A length or angle of nothing is nothing in every unit.
    if c.only("Offset")?
        .is_some_and(|o| number(o.text()) != Some(0.0))
    {
        return Err(wrong());
    }
    let stated = c.only("Factor")?.ok_or_else(wrong)?.text();
    let stated = match quantity {
        Quantity::Length => thousandfold(stated),
        Quantity::Angle => number(stated),
    }
    .filter(|f| *f > 0.0 && f.is_normal())
    .ok_or_else(wrong)?;
    let near = |f: f64, part: f64| (stated - f).abs() <= part * f;
    let factor = match (quantity, known) {
        (_, Some(k)) if !near(k, ANOTHER) => Size::Unsaid,
        // No decimal is a degree's factor: the name says which number a rounded one means.
        (Quantity::Angle, Some(k)) => Size::Of(k),
        (Quantity::Angle, None) if near(DEGREE, 1e-9) => Size::Of(DEGREE),
        _ => Size::Of(stated),
    };
    Ok((name, factor))
}

/// The double nearest to a thousand times the number `text` writes, which a product of two
/// doubles need not be.
fn thousandfold(text: &str) -> Option<f64> {
    number(text)?;
    let (digits, power) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let power = power.parse::<i32>().ok()?.checked_add(3)?;
    number(&format!("{digits}e{power}"))
}

/// What the number `text` writes is in mm or radians, `factor` of them to its unit; `None` for
/// what is no finite number and for one that is not 0 but would be.
///
/// Where `factor` is 1 it is the double nearest to the number written. Elsewhere it is within
/// 4 / 2^53 of the exact product, as a part of it: the reading of the number, the factor (a
/// degree's is a quotient of two doubles) and the product are each rounded.
pub(crate) fn scaled(text: &str, factor: f64) -> Option<f64> {
    let read = number(text)?;
    let out = read * factor;
    let digits = text.split(['e', 'E']).next().unwrap_or(text);
    if !digits.bytes().any(|c| matches!(c, b'1'..=b'9')) {
        return Some(out).filter(|x| x.is_finite());
    }
    // Below the normal numbers a rounding has no bound as a part of the number.
    let kept = if factor.to_bits() == 1.0f64.to_bits() {
        out != 0.0
    } else {
        read.is_normal() && out.is_normal()
    };
    kept.then_some(out).filter(|x| x.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_factor_in_metres_is_not_rounded_twice() {
        assert_eq!(thousandfold("0.0254"), Some(25.4));
        assert_eq!(thousandfold("2.54E-2"), Some(25.4));
        assert_eq!(thousandfold("+0.001"), Some(1.0));
        for k in 1..5000 {
            let exact: f64 = format!("{k}e-4").parse().unwrap_or(f64::NAN);
            assert_eq!(thousandfold(&format!("{k}e-7")), Some(exact));
        }
        for bad in ["", "e", "1e", "1e308", "1e99999999999", "1e2147483647", "x"] {
            assert_eq!(thousandfold(bad), None, "{bad}");
        }
    }

    /// What is not 0 does not become 0, and a 0 stays one.
    #[test]
    fn a_number_is_not_lost_to_zero() {
        assert_eq!(scaled("-0.0e-999", 25.4), Some(0.0));
        assert_eq!(scaled("5e-324", 1.0), Some(f64::from_bits(1)));
        for (text, factor) in [
            ("1e-400", 1.0),
            ("0.00000001e-320", 1.0),
            ("5e-324", 25.4),
            ("1e-300", 1e-20),
            ("1e300", 1e20),
        ] {
            assert_eq!(scaled(text, factor), None, "{text} {factor}");
        }
    }
}

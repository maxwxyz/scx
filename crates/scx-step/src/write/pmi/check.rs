// Written for solidcorex. Apache-2.0.
//! Which records of a part's PMI write, decided for every record before the first is written:
//! a record left out leaves no entity behind, and every one that does not write is named, not
//! only the first.
//!
//! **What hangs on a record left out goes with it.** A tolerance to `A` without its datum `A` is
//! a different requirement, and so is one to an `A` that rests on fewer datum targets than it
//! was given (ISO 5459, ASME Y14.5: the targets are what establishes the datum). Neither is
//! written; each is listed with the cause [`PmiCause::DatumLeftOut`] or
//! [`PmiCause::DatumTargetLeftOut`]. Where letters are given twice, the datum a frame means is
//! not known, so the frames that name them go too, though one of the two is written.

use std::collections::BTreeSet;

use super::super::error::PmiCause;
use super::Anchors;
use crate::pmi::counts::{self, Count};
use crate::pmi::{
    Datum, Dimension, Item, Limits, Measured, On, Pmi, Qualifier, Record, Target, TargetKind,
    TargetShape, Tolerance,
};

/// The records of a part's PMI: those that write, each with its index in its list, and those
/// that do not, in the order the writer comes to them.
#[derive(Default)]
pub(super) struct Checked<'p> {
    pub datums: Vec<(usize, &'p Datum<On>)>,
    pub dimensions: Vec<(usize, &'p Dimension<On>)>,
    pub targets: Vec<(usize, &'p Target<On>)>,
    pub tolerances: Vec<(usize, &'p Tolerance<On>)>,
    pub left: Vec<(Record, PmiCause)>,
}

impl Checked<'_> {
    /// Whether no record writes.
    pub fn is_empty(&self) -> bool {
        self.datums.is_empty()
            && self.dimensions.is_empty()
            && self.targets.is_empty()
            && self.tolerances.is_empty()
    }

    /// The counts of the records that write ([`Pmi::counts`]), read off them where they are: a
    /// copy of a composite tolerance recurses into its frames.
    pub fn counts(&self) -> [(Count, u64); 7] {
        let dimensions: Vec<_> = self.dimensions.iter().map(|r| r.1).collect();
        let tolerances: Vec<_> = self.tolerances.iter().map(|r| r.1).collect();
        counts::of_records(
            self.datums.len(),
            &dimensions,
            &tolerances,
            self.targets.len(),
        )
    }
}

/// Checks every record of `pmi` for the part `at` names, in the order they are written: datums,
/// then dimensions (a size may establish a datum), targets and tolerances. With `figures` a
/// target must have an area or length its validation property can state.
pub(super) fn check<'p>(at: &Anchors<'_>, pmi: &'p Pmi<On>, figures: bool) -> Checked<'p> {
    let mut out = Checked::default();
    let mut seen = Seen {
        at,
        figures,
        datums: BTreeSet::new(),
        lost: BTreeSet::new(),
        reduced: BTreeSet::new(),
        targets: BTreeSet::new(),
    };
    for (k, d) in pmi.datums.iter().enumerate() {
        match seen.datum(d) {
            Ok(()) => out.datums.push((k, d)),
            Err(cause) => {
                seen.lost.insert(&d.letters);
                out.left.push((Record::Datum(k), cause));
            }
        }
    }
    for (k, d) in pmi.dimensions.iter().enumerate() {
        match seen.dimension(d) {
            Ok(()) => out.dimensions.push((k, d)),
            Err(cause) => {
                seen.lost.extend(d.datum.as_deref());
                out.left.push((Record::Dimension(k), cause));
            }
        }
    }
    for (k, t) in pmi.targets.iter().enumerate() {
        match seen.target(t) {
            Ok(()) => out.targets.push((k, t)),
            Err(cause) => {
                seen.reduced.insert(&t.datum);
                out.left.push((Record::Target(k), cause));
            }
        }
    }
    for (k, t) in pmi.tolerances.iter().enumerate() {
        match seen.tolerance(t) {
            Ok(()) => out.tolerances.push((k, t)),
            Err(cause) => out.left.push((Record::Tolerance(k), cause)),
        }
    }
    out
}

/// What the records checked so far establish and lose.
struct Seen<'a, 'p> {
    at: &'a Anchors<'a>,
    /// Whether a target's area or length is stated.
    figures: bool,
    /// The letters of the datums that write.
    datums: BTreeSet<&'p str>,
    /// The letters a record left out was to establish.
    lost: BTreeSet<&'p str>,
    /// The letters of the datums a target of which is left out.
    reduced: BTreeSet<&'p str>,
    /// The (datum letters, number) of each datum target that writes.
    targets: BTreeSet<(&'p str, &'p str)>,
}

type Check = Result<(), PmiCause>;

impl<'p> Seen<'_, 'p> {
    /// The items of a feature: at least one, each written.
    fn items(&self, items: &[On]) -> Check {
        if items.is_empty() {
            return Err(PmiCause::NoItems);
        }
        items
            .iter()
            .try_for_each(|on| self.at.entities(*on).map(drop))
    }

    /// The items of a feature, or the lone centre of a cylinder face.
    fn feature(&self, items: &[On]) -> Check {
        match items {
            [
                On {
                    body,
                    item: Item::Centre(face),
                },
            ] => self.at.cylinder(*body, *face).map(drop),
            _ => self.items(items),
        }
    }

    /// `letters` for a datum of their own.
    fn letters(&self, letters: &str) -> Check {
        if letters.is_empty() || self.datums.contains(letters) {
            return Err(PmiCause::Letters {
                letters: letters.to_owned(),
            });
        }
        Ok(())
    }

    /// Whether the datum `letters` is in the file for another record to name.
    fn written(&self, letters: &str) -> Check {
        let letters = letters.to_owned();
        if self.lost.contains(letters.as_str()) {
            Err(PmiCause::DatumLeftOut { letters })
        } else if self.datums.contains(letters.as_str()) {
            Ok(())
        } else {
            Err(PmiCause::UnknownDatum { letters })
        }
    }

    fn datum(&mut self, d: &'p Datum<On>) -> Check {
        self.letters(&d.letters)?;
        self.items(&d.items)?;
        self.datums.insert(&d.letters);
        Ok(())
    }

    fn dimension(&mut self, d: &'p Dimension<On>) -> Check {
        let angle = matches!(d.measured, Measured::Angle { .. });
        if angle {
            if !(d.value.is_finite() && d.value > 0.0 && d.value < core::f64::consts::TAU) {
                return Err(PmiCause::NotAnAngle { value: d.value });
            }
        } else if !(d.value.is_finite() && d.value > 0.0) {
            return Err(PmiCause::NotALength { value: d.value });
        }
        match (&d.limits, d.qualifier) {
            (Some(_), Some(Qualifier::Theoretical)) => {
                return Err(PmiCause::TheoreticalToleranced);
            }
            (Some(Limits::Deviations { upper, lower }), _)
                if !(upper.is_finite() && lower.is_finite() && upper > lower) =>
            {
                return Err(PmiCause::Deviations {
                    upper: *upper,
                    lower: *lower,
                });
            }
            (Some(Limits::Fit { .. }), _) if angle => return Err(PmiCause::FitOnAngle),
            (Some(Limits::Fit { deviation, grade }), _) if !fit_class(deviation, grade) => {
                return Err(PmiCause::NotAFit {
                    class: format!("{deviation}{grade}"),
                });
            }
            _ => {}
        }
        if d.datum.is_some() && !matches!(d.measured, Measured::Size { .. }) {
            return Err(PmiCause::DatumNotOnASize);
        }
        match &d.measured {
            Measured::Size { items, .. } => match &d.datum {
                None => self.feature(items),
                Some(letters) => {
                    self.items(items)?;
                    self.letters(letters)?;
                    self.datums.insert(letters);
                    Ok(())
                }
            },
            Measured::Pattern { features, .. } => {
                if features.len() < 2 {
                    return Err(PmiCause::PatternTooSmall);
                }
                features.iter().try_for_each(|items| self.feature(items))
            }
            Measured::Distance { from, to, .. } | Measured::Angle { from, to } => {
                self.feature(from)?;
                self.feature(to)
            }
        }
    }

    fn target(&mut self, t: &'p Target<On>) -> Check {
        let TargetKind::Placed {
            shape, on, movable, ..
        } = &t.kind
        else {
            return Err(PmiCause::TargetGeometry);
        };
        self.written(&t.datum)?;
        let number = (t.datum.as_str(), t.id.as_str());
        if t.id.is_empty() || self.targets.contains(&number) {
            return Err(PmiCause::TargetId {
                datum: t.datum.clone(),
                id: t.id.clone(),
            });
        }
        let sizes = match *shape {
            TargetShape::Point => [None, None],
            TargetShape::Line { length } => [Some(length), None],
            TargetShape::Circle { diameter } | TargetShape::CircularCurve { diameter } => {
                [Some(diameter), None]
            }
            TargetShape::Rectangle { length, width } => [Some(length), Some(width)],
        };
        if let Some(value) = sizes
            .into_iter()
            .flatten()
            .find(|v| !(v.is_finite() && *v > 0.0))
        {
            return Err(PmiCause::NotALength { value });
        }
        if let Some(d) = movable
            && !(d.iter().all(|v| v.is_finite()) && d.iter().any(|v| *v != 0.0))
        {
            return Err(PmiCause::TargetMovable);
        }
        if !on.is_empty() {
            self.feature(on)?;
        }
        let mut stated = [shape.area(), shape.length()].into_iter().flatten();
        if self.figures && !stated.all(f64::is_finite) {
            return Err(PmiCause::TargetExtent);
        }
        self.targets.insert(number);
        Ok(())
    }

    /// A tolerance and the frames below it, each before those below it as they are written: a
    /// composite tolerance writes whole or not at all.
    fn tolerance(&self, t: &Tolerance<On>) -> Check {
        self.frame(t)?;
        let mut stack = vec![t];
        while let Some(above) = stack.pop() {
            for lower in &above.lower {
                self.frame(lower)?;
                stack.push(lower);
            }
        }
        Ok(())
    }

    fn frame(&self, t: &Tolerance<On>) -> Check {
        if t.datums.len() > 3 {
            return Err(PmiCause::TooManyDatums);
        }
        if t.kind.needs_datums() && t.datums.is_empty() {
            return Err(PmiCause::NeedsDatum);
        }
        if t.kind.takes_no_datums() && !t.datums.is_empty() {
            return Err(PmiCause::TakesNoDatum);
        }
        if !(t.value_mm.is_finite() && t.value_mm >= 0.0) {
            return Err(PmiCause::NotALength { value: t.value_mm });
        }
        self.feature(&t.items)?;
        for c in &t.datums {
            let mut letters = BTreeSet::new();
            if c.0.is_empty() || !c.0.iter().all(|d| letters.insert(&d.letters)) {
                return Err(PmiCause::Compartment);
            }
        }
        for d in t.datums.iter().flat_map(|c| &c.0) {
            self.written(&d.letters)?;
            if self.reduced.contains(d.letters.as_str()) {
                return Err(PmiCause::DatumTargetLeftOut {
                    letters: d.letters.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Whether `deviation` and `grade` are an ISO 286-1 class: one or two letters of one case,
/// grade `01`, `0` or `1` to `18`.
fn fit_class(deviation: &str, grade: &str) -> bool {
    let letters = (1..=2).contains(&deviation.len())
        && deviation.chars().all(|c| c.is_ascii_alphabetic())
        && (deviation.chars().all(|c| c.is_ascii_uppercase())
            || deviation.chars().all(|c| c.is_ascii_lowercase()));
    let grade_ok = grade == "01"
        || grade
            .parse::<u8>()
            .is_ok_and(|g| g <= 18 && grade == g.to_string());
    letters && grade_ok
}

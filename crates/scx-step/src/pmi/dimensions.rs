// Written for solidcorex (docs/research/100-step-pmi.md, slice 14); the reading of what is
// measured moved from `pmi.rs`. Apache-2.0.
//! Reading a dimension: what it measures, and what its `SHAPE_DIMENSION_REPRESENTATION` and its
//! `PLUS_MINUS_TOLERANCE` say of its value (RP 4.1 §5.1 to §5.4). What the record has no field
//! for is a [`Loss`](super::Loss).

use scx_p21::exchange::{Instance, Param};
use scx_pmi_model::{
    AngleSide, Bound, Dimension, DimensionModifier, Format, Formats, Limit, Limits, Location,
    Measured, Principle, Qualifier, Range, Size, Unit,
};

use super::losses::{clip, members};
use super::{FileItem, Reader, Skip, Why, unit_scale};

/// The entities that are dimensions, simple or as a record of a complex instance.
pub(super) const ENTITIES: [&str; 8] = [
    "DIMENSIONAL_SIZE",
    "DIMENSIONAL_SIZE_WITH_DATUM_FEATURE",
    "DIMENSIONAL_SIZE_WITH_PATH",
    "ANGULAR_SIZE",
    "DIMENSIONAL_LOCATION",
    "DIRECTED_DIMENSIONAL_LOCATION",
    "DIMENSIONAL_LOCATION_WITH_PATH",
    "ANGULAR_LOCATION",
];

/// The most notes of one dimension, and qualifiers of one value, that are looked at: more than
/// Tables 6 to 8 have. Dimensions share both, so without a bound a file could ask for the product
/// of two of its counts.
pub(super) const MAX_NOTES: usize = 64;

/// The attribute `name` adds to what it inherits: the first of its own record, or of a simple
/// instance the one after its `inherited` ones.
fn own<'e>(e: &'e Instance, name: &str, inherited: usize) -> Option<&'e Param> {
    let k = if e.is_complex() { 0 } else { inherited };
    e.record(name)?.get(k)
}

/// The text of a `DESCRIPTIVE_REPRESENTATION_ITEM`.
pub(super) fn note(item: &Instance) -> &str {
    item.params().get(1).and_then(Param::as_str).unwrap_or("")
}

/// The name of a representation item.
pub(super) fn label(item: &Instance) -> &str {
    item.record("REPRESENTATION_ITEM")
        .or_else(|| item.record("MEASURE_REPRESENTATION_ITEM"))
        .and_then(|p| p.first())
        .and_then(Param::as_str)
        .unwrap_or("")
}

impl Reader<'_> {
    pub(super) fn dimension(&self, id: u64, e: &Instance) -> Why<(u64, Dimension<FileItem>)> {
        let (shape, measured) = if e.has("DIMENSIONAL_SIZE_WITH_DATUM_FEATURE") {
            // Simple: the shape aspect's four, then `applies_to` and the size's name.
            let (name, shape) = if e.is_complex() {
                (
                    e.record("DIMENSIONAL_SIZE").and_then(|p| p.get(1)),
                    e.record("SHAPE_ASPECT").and_then(|p| p.get(2)),
                )
            } else {
                (e.params().get(5), e.params().get(2))
            };
            let shape = shape.and_then(Param::as_ref_id).ok_or(Skip::Broken)?;
            let size = Self::size_of(e, name)?;
            let items = self.items(id)?;
            (shape, Measured::Size { size, items })
        } else if [
            "DIMENSIONAL_SIZE",
            "DIMENSIONAL_SIZE_WITH_PATH",
            "ANGULAR_SIZE",
        ]
        .iter()
        .any(|n| e.has(n))
        {
            let p = e.record("DIMENSIONAL_SIZE").unwrap_or_else(|| e.params());
            let size = Self::size_of(e, p.get(1))?;
            let aspect = p.first().and_then(Param::as_ref_id).ok_or(Skip::Broken)?;
            self.sized(size, aspect)?
        } else {
            self.located(e)?
        };
        let (mut datum, mut datum_entity) = (None, None);
        if e.has("DIMENSIONAL_SIZE_WITH_DATUM_FEATURE") {
            let (letters, entity) = self.letters(id).ok_or(Skip::NoLetters)?;
            (datum, datum_entity) = (Some(letters), Some(entity));
        }
        let mut path = Vec::new();
        for (name, inherited) in [
            ("DIMENSIONAL_SIZE_WITH_PATH", 2),
            ("DIMENSIONAL_LOCATION_WITH_PATH", 4),
        ] {
            if e.has(name) {
                let aspect = own(e, name, inherited).and_then(Param::as_ref_id);
                path = self.items(aspect.ok_or(Skip::Broken)?)?;
            }
        }
        let rep = match self.values.get(&id) {
            Some(rep) => self.get(*rep)?.params(),
            None => &[],
        };
        let items = members(rep.get(1));
        let angle = measured.is_angle();
        let nominal = self.nominal(items, angle)?;
        let (limits, [lower, upper]) = self.deviations(id)?;
        Ok((
            shape,
            Dimension {
                measured,
                path,
                value: nominal.map(|n| n.1),
                bound: nominal.and_then(|n| self.bound(n.0)),
                limits,
                range: self.range(items, angle).0,
                formats: Formats {
                    value: nominal.and_then(|n| self.format(n.0)),
                    upper: upper.and_then(|m| self.format(m)),
                    lower: lower.and_then(|m| self.format(m)),
                },
                principle: rep.first().and_then(Param::as_str).and_then(Principle::of),
                qualifier: self.qualifier(items),
                modifiers: self.modifiers(items),
                datum,
                datum_entity,
            },
        ))
    }

    /// The size of a dimension: the angle of an `ANGULAR_SIZE`, else the one of its name.
    fn size_of(e: &Instance, name: Option<&Param>) -> Why<Size> {
        if e.has("ANGULAR_SIZE") {
            let side = own(e, "ANGULAR_SIZE", 2).and_then(Param::as_enum);
            return side
                .and_then(AngleSide::of)
                .map(Size::Angle)
                .ok_or(Skip::Broken);
        }
        let name = name.and_then(Param::as_str).unwrap_or("");
        Size::of(name).ok_or_else(|| Skip::SizeName(name.to_owned()))
    }

    /// A size of the shape aspect `aspect`, of each of its features where it is a pattern of
    /// them, with the part's shape.
    fn sized(&self, size: Size, aspect: u64) -> Why<(u64, Measured<FileItem>)> {
        let shape = self.shape(aspect).ok_or(Skip::Broken)?;
        let a = self.get(aspect)?;
        let pattern = a.has("COMPOSITE_GROUP_SHAPE_ASPECT")
            || (a.has("COMPOSITE_SHAPE_ASPECT")
                && self
                    .aspect(aspect)
                    .and_then(|p| p.get(1))
                    .and_then(Param::as_str)
                    == Some("pattern of features"));
        if !pattern {
            let items = self.items(aspect)?;
            return Ok((shape, Measured::Size { size, items }));
        }
        let features = self.components(aspect);
        if features.len() < 2 {
            return Err(Skip::PatternTooSmall);
        }
        let features = features
            .iter()
            .map(|m| self.items(*m))
            .collect::<Why<Vec<_>>>()?;
        Ok((shape, Measured::Pattern { size, features }))
    }

    /// A distance or an angle between two features, with the part's shape.
    fn located(&self, e: &Instance) -> Why<(u64, Measured<FileItem>)> {
        let p = e
            .record("SHAPE_ASPECT_RELATIONSHIP")
            .unwrap_or_else(|| e.params());
        let end = |k: usize| p.get(k).and_then(Param::as_ref_id).ok_or(Skip::Broken);
        let (from, to) = (end(2)?, end(3)?);
        let shape = self.shape(from).ok_or(Skip::Broken)?;
        let (from, to) = (self.items(from)?, self.items(to)?);
        if e.has("ANGULAR_LOCATION") {
            return Ok((shape, Measured::Angle { from, to }));
        }
        let name = p.first().and_then(Param::as_str).unwrap_or("");
        let location = Location::of(name).ok_or_else(|| Skip::LocationName(name.to_owned()))?;
        Ok((shape, Measured::Distance { location, from, to }))
    }

    /// The nominal value of a dimension's value items with its entity, the last one; none where
    /// no item is named so. One that is no number of the dimension's kind is no value to go by.
    fn nominal(&self, items: &[Param], angle: bool) -> Why<Option<(u64, f64)>> {
        let mut nominal = None;
        for item in items.iter().filter_map(Param::as_ref_id) {
            if label(self.get(item)?) == "nominal value" {
                let v = self.number(item, angle).ok_or(Skip::NoValue)?;
                nominal = Some((item, v));
            }
        }
        Ok(nominal)
    }

    /// The finite number of the measure `item`, an angle or a length as asked.
    fn number(&self, item: u64, angle: bool) -> Option<f64> {
        let (v, _, is_angle) = self.measure(item).ok()?;
        (v.is_finite() && is_angle == angle).then_some(v)
    }

    /// The limits written as values among a dimension's value items (RP 4.1 §5.2.4), and whether
    /// one of them is no number of the dimension's kind and so not in the range.
    pub(super) fn range(&self, items: &[Param], angle: bool) -> (Option<Range>, bool) {
        let (mut range, mut unread) = (Range::default(), false);
        for item in items.iter().filter_map(Param::as_ref_id) {
            let end = match self.ex.get(item).map(label) {
                Some("lower limit") => &mut range.lower,
                Some("upper limit") => &mut range.upper,
                _ => continue,
            };
            match self.number(item, angle) {
                Some(value) => {
                    let format = self.format(item);
                    *end = Some(Limit { value, format });
                }
                None => unread = true,
            }
        }
        let some = range.lower.is_some() || range.upper.is_some();
        (some.then_some(range), unread)
    }

    /// The tolerance of the dimension `id`, and the measures of its lower and upper deviation.
    fn deviations(&self, id: u64) -> Why<(Option<Limits>, [Option<u64>; 2])> {
        let (mut limits, mut ends) = (None, [None; 2]);
        for range in self.ranges.get(&id).map_or(&[][..], Vec::as_slice) {
            let x = self.get(*range)?;
            let p = x.params();
            limits = Some(match x.name() {
                "TOLERANCE_VALUE" => {
                    let end = |k: usize| {
                        let m = p.get(k).and_then(Param::as_ref_id).ok_or(Skip::Broken)?;
                        Ok((m, self.measure(m)?.0))
                    };
                    let (lower, upper) = (end(0)?, end(1)?);
                    ends = [Some(lower.0), Some(upper.0)];
                    Limits::Deviations {
                        lower: lower.1,
                        upper: upper.1,
                    }
                }
                "LIMITS_AND_FITS" => {
                    ends = [None; 2];
                    let word = |k: usize| p.get(k).and_then(Param::as_str).unwrap_or("");
                    let (deviation, grade) = fit(word(0), word(2));
                    Limits::Fit {
                        deviation: deviation.to_owned(),
                        grade: grade.to_owned(),
                    }
                }
                _ => return Err(Skip::RangeKind),
            });
        }
        Ok((limits, ends))
    }

    /// The measures of the deviations of the dimension `id`, for what else they say.
    pub(super) fn deviation_measures(&self, id: u64) -> [Option<u64>; 2] {
        self.deviations(id).map_or([None; 2], |d| d.1)
    }

    /// What qualifies the measure `id` (RP 4.1 §5.2.2, §5.4): the qualifiers of its own record,
    /// or those a `MEASURE_QUALIFICATION` gives a measure that is no representation item, up to
    /// [`MAX_NOTES`] and one more.
    pub(super) fn qualifiers(&self, id: u64) -> impl Iterator<Item = &Instance> {
        let own = self
            .ex
            .get(id)
            .and_then(|e| e.record("QUALIFIED_REPRESENTATION_ITEM"))
            .and_then(|p| p.first());
        let given = self.qualifications.get(&id).into_iter().flatten();
        members(own)
            .iter()
            .filter_map(Param::as_ref_id)
            .chain(given.copied())
            .filter_map(|q| self.ex.get(q))
            .take(MAX_NOTES + 1)
    }

    /// The first bound among the qualifiers of the nominal value `id`.
    pub(super) fn bound(&self, id: u64) -> Option<Bound> {
        self.qualifiers(id)
            .filter(|q| q.name() == "TYPE_QUALIFIER")
            .find_map(|q| Bound::of(q.params().first()?.as_str()?))
    }

    /// The first number format among the qualifiers of the measure `id`, with the unit the file
    /// has the number in. In a unit that is not one of [`Unit`] the digits say nothing of the
    /// record's number, so there is none.
    pub(super) fn format(&self, id: u64) -> Option<Format> {
        let mut format = self
            .qualifiers(id)
            .filter(|q| q.name() == "VALUE_FORMAT_TYPE_QUALIFIER")
            .find_map(|q| Format::of(q.params().first()?.as_str()?))?;
        let (value, unit) = self.measured(id)?;
        let scale = unit_scale(self.ex, unit, 0)?;
        let angle = matches!(value, Param::Typed { name, .. } if name == "PLANE_ANGLE_MEASURE");
        // A file rounds what a degree is; no two units are this near one another.
        let near = |s: f64| (scale - s).abs() <= 1e-6 * s;
        if !near(1.0) {
            let unit = Unit::ALL
                .into_iter()
                .find(|u| u.is_angle() == angle && near(u.scale()));
            format.unit = Some(unit?);
        }
        Some(format)
    }

    /// The notes among a dimension's value items, those a `COMPOUND_REPRESENTATION_ITEM` groups
    /// in its place (RP 4.1 §5.3), up to [`MAX_NOTES`] and one more.
    pub(super) fn notes(&self, items: &[Param]) -> Vec<&str> {
        let mut notes = Vec::new();
        for x in items.iter().filter_map(|i| self.ex.get(i.as_ref_id()?)) {
            let room = (MAX_NOTES + 1).saturating_sub(notes.len());
            if x.name() == "DESCRIPTIVE_REPRESENTATION_ITEM" {
                notes.extend(core::iter::once(note(x)).take(room));
            } else if x.name() == "COMPOUND_REPRESENTATION_ITEM" {
                let grouped = grouped(x)
                    .iter()
                    .take(room)
                    .filter_map(|m| self.ex.get(m.as_ref_id()?))
                    .filter(|x| x.name() == "DESCRIPTIVE_REPRESENTATION_ITEM");
                notes.extend(grouped.map(note));
            }
        }
        notes
    }

    /// The qualifier the record holds of a dimension's value items: the last of Table 7.
    pub(super) fn qualifier(&self, items: &[Param]) -> Option<Qualifier> {
        self.notes(items).into_iter().rev().find_map(Qualifier::of)
    }

    /// The modifiers of a dimension's value items: the notes that are not of Table 7, each once.
    pub(super) fn modifiers(&self, items: &[Param]) -> Vec<DimensionModifier> {
        let mut modifiers = Vec::new();
        for words in self.notes(items).into_iter().take(MAX_NOTES) {
            let modifier = DimensionModifier::of(&clip(words));
            if !words.trim().is_empty()
                && Qualifier::of(words).is_none()
                && !modifiers.contains(&modifier)
            {
                modifiers.push(modifier);
            }
        }
        modifiers
    }
}

/// The items a `COMPOUND_REPRESENTATION_ITEM` groups.
pub(super) fn grouped(compound: &Instance) -> &[Param] {
    match compound.params().get(1) {
        Some(Param::Typed { value, .. }) => members(Some(&**value)),
        p => members(p),
    }
}

/// The deviation and the grade of an ISO 286 class; some files have both in the first and
/// nothing in the second (`'G6','hole',''`, NIST's `ftc_10`).
fn fit<'t>(variance: &'t str, grade: &'t str) -> (&'t str, &'t str) {
    let letters = variance.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &variance[letters.len()..];
    if grade.is_empty() && !letters.is_empty() && !digits.is_empty() {
        (letters, digits)
    } else {
        (variance, grade)
    }
}

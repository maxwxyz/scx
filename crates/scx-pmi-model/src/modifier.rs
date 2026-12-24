// Written for solidcorex (docs/research/100-step-pmi.md, slice 13). Apache-2.0.
//! What a dimension says of itself beside its value: the modifiers of RP 4.1 Table 8 and the
//! tolerance principle of Table 5.

/// A modifier of a dimension (RP 4.1 §5.3, Table 8), by the words a file has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Modifier {
    ControlledRadius,
    /// The same dimension twice, at a right angle.
    Square,
    Statistical,
    ContinuousFeature,
    TwoPointSize,
    LocalSizeBySphere,
    LeastSquares,
    MaximumInscribed,
    MinimumCircumscribed,
    CircumferenceDiameter,
    AreaDiameter,
    VolumeDiameter,
    MaximumRankSize,
    MinimumRankSize,
    AverageRankSize,
    MedianRankSize,
    MidRangeRankSize,
    RangeRankSize,
    AnyPart,
    AnyCrossSection,
    SpecificFixedCrossSection,
    CommonTolerance,
    FreeState,
    UnitedFeature,
    /// Words that are not in the table, as the file has them. Not written.
    Other(String),
}

/// Each modifier of Table 8 and its `descriptive_representation_item.description`.
const MODIFIERS: [(Modifier, &str); 24] = [
    (Modifier::ControlledRadius, "controlled radius"),
    (Modifier::Square, "square"),
    (Modifier::Statistical, "statistical"),
    (Modifier::ContinuousFeature, "continuous feature"),
    (Modifier::TwoPointSize, "two point size"),
    (
        Modifier::LocalSizeBySphere,
        "local size defined by a sphere",
    ),
    (Modifier::LeastSquares, "least squares association criteria"),
    (
        Modifier::MaximumInscribed,
        "maximum inscribed association criteria",
    ),
    (
        Modifier::MinimumCircumscribed,
        "minimum circumscribed association criteria",
    ),
    (
        Modifier::CircumferenceDiameter,
        "circumference diameter calculated size",
    ),
    (Modifier::AreaDiameter, "area diameter calculated size"),
    (Modifier::VolumeDiameter, "volume diameter calculated size"),
    (Modifier::MaximumRankSize, "maximum rank order size"),
    (Modifier::MinimumRankSize, "minimum rank order size"),
    (Modifier::AverageRankSize, "average rank order size"),
    (Modifier::MedianRankSize, "median rank order size"),
    (Modifier::MidRangeRankSize, "mid range rank order size"),
    (Modifier::RangeRankSize, "range rank order size"),
    (Modifier::AnyPart, "any part of the feature"),
    (Modifier::AnyCrossSection, "any cross section"),
    (
        Modifier::SpecificFixedCrossSection,
        "specific fixed cross section",
    ),
    (Modifier::CommonTolerance, "common tolerance"),
    (Modifier::FreeState, "free state condition"),
    (Modifier::UnitedFeature, "united feature of size"),
];

impl Modifier {
    /// The modifiers of Table 8, in its order.
    pub fn all() -> impl Iterator<Item = Self> {
        MODIFIERS.iter().map(|(m, _)| m.clone())
    }

    /// Its words.
    #[must_use]
    pub fn words(&self) -> &str {
        match self {
            Self::Other(words) => words,
            m => MODIFIERS
                .iter()
                .find(|(k, _)| k == m)
                .map_or("", |(_, w)| w),
        }
    }

    /// The modifier `words` name, whatever their case; [`Modifier::Other`] where none does.
    #[must_use]
    pub fn of(words: &str) -> Self {
        let words = words.trim();
        MODIFIERS
            .iter()
            .find(|(_, w)| w.eq_ignore_ascii_case(words))
            .map_or_else(|| Self::Other(words.to_owned()), |(m, _)| m.clone())
    }
}

/// The tolerance principle a dimension names for itself (RP 4.1 §5.2.1, Table 5). One that names
/// none has its standard's: the envelope requirement in ASME, independency in ISO (§4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Principle {
    /// Size and form are each held on their own.
    Independency,
    /// The size also bounds the form.
    Envelope,
}

impl Principle {
    /// Its `shape_dimension_representation.name`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Independency => "independency",
            Self::Envelope => "envelope requirement",
        }
    }

    /// The principle a `shape_dimension_representation.name` gives.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        [Self::Independency, Self::Envelope]
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(name.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_modifier_is_found_by_its_words_and_other_words_are_kept() {
        assert_eq!(Modifier::all().count(), 24);
        for m in Modifier::all() {
            assert_eq!(Modifier::of(m.words()), m);
            assert_eq!(Modifier::of(&format!(" {} ", m.words().to_uppercase())), m);
        }
        let between = Modifier::of("between");
        assert_eq!(between, Modifier::Other("between".into()));
        assert_eq!(between.words(), "between");
    }

    #[test]
    fn a_principle_is_found_by_its_name() {
        for p in [Principle::Independency, Principle::Envelope] {
            assert_eq!(Principle::of(p.name()), Some(p));
        }
        assert_eq!(Principle::of(""), None);
    }
}

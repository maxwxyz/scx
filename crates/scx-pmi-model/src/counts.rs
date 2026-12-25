// Written for solidcorex (docs/research/100-step-pmi.md); moved from scx-step's `pmi.rs`. Apache-2.0.
//! The semantic PMI counts of a part (CAx-IF recommended practice 4.1 §10.1.1, Table 22).

use crate::part::Pmi;
use crate::{Dimension, Tolerance};

/// One of the part-level counts of RP 4.1 Table 22.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Count {
    /// `number of semantic pmi elements`: the datums, dimensions, geometric tolerances and datum
    /// targets together (a size on a datum feature counts once here and once in each of its
    /// own).
    Elements,
    /// `number of dimensional locations`: distances and angles.
    Locations,
    /// `number of dimensional sizes`.
    Sizes,
    /// `number of geometric tolerances`: every frame of a composite tolerance counts.
    Tolerances,
    /// `number of composite tolerances`: the `composite` relationships, one for each frame
    /// below another.
    CompositeTolerances,
    /// `number of datums`.
    Datums,
    /// `number of datum features`: the name older files give the datums' count (NIST's
    /// `ctc_01`, `stc_07`), the same figure here.
    DatumFeatures,
    /// `number of datum targets`: the placed and the explicit ones.
    DatumTargets,
}

impl Count {
    /// Every count the writer states, in the order it writes them.
    pub const WRITTEN: [Self; 7] = [
        Self::Elements,
        Self::Locations,
        Self::Sizes,
        Self::Tolerances,
        Self::CompositeTolerances,
        Self::Datums,
        Self::DatumTargets,
    ];

    /// Its representation item's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Elements => "number of semantic pmi elements",
            Self::Locations => "number of dimensional locations",
            Self::Sizes => "number of dimensional sizes",
            Self::Tolerances => "number of geometric tolerances",
            Self::CompositeTolerances => "number of composite tolerances",
            Self::Datums => "number of datums",
            Self::DatumFeatures => "number of datum features",
            Self::DatumTargets => "number of datum targets",
        }
    }

    /// The count a representation item's name gives.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let all = [Self::DatumFeatures]
            .into_iter()
            .chain(Self::WRITTEN)
            .collect::<Vec<_>>();
        all.into_iter().find(|c| c.name() == name)
    }
}

impl<I> Pmi<I> {
    /// Each count of `Count::WRITTEN` of these records.
    #[must_use]
    pub fn counts(&self) -> [(Count, u64); 7] {
        let dimensions: Vec<_> = self.dimensions.iter().collect();
        let tolerances: Vec<_> = self.tolerances.iter().collect();
        of_records(
            self.datums.len(),
            &dimensions,
            &tolerances,
            self.targets.len(),
        )
    }
}

/// Each count of `Count::WRITTEN` of these records, `features` of them datum features and
/// `targets` datum targets: of a choice of a part's records, without a copy of them.
#[must_use]
pub fn of_records<I>(
    features: usize,
    dimensions: &[&Dimension<I>],
    tolerances: &[&Tolerance<I>],
    targets: usize,
) -> [(Count, u64); 7] {
    use crate::dimension::Measured::{Angle, Distance};
    let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    let frames: usize = tolerances.iter().map(|t| t.frames().len()).sum();
    let locations = dimensions
        .iter()
        .filter(|d| matches!(d.measured, Distance { .. } | Angle { .. }))
        .count();
    // A datum's letters are written once, whether from a datum feature or from a size.
    let datums = features + dimensions.iter().filter(|d| d.datum.is_some()).count();
    [
        (
            Count::Elements,
            n(features + dimensions.len() + frames + targets),
        ),
        (Count::Locations, n(locations)),
        (Count::Sizes, n(dimensions.len() - locations)),
        (Count::Tolerances, n(frames)),
        (Count::CompositeTolerances, n(frames - tolerances.len())),
        (Count::Datums, n(datums)),
        (Count::DatumTargets, n(targets)),
    ]
}

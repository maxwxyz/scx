// Written for solidcorex (docs/research/100-step-pmi.md); moved from scx-step's `pmi.rs`. Apache-2.0.
//! The semantic PMI counts of a part (CAx-IF recommended practice 4.1 §10.1.1, Table 22) and
//! those of its text notes (§7.4.3, Table 17).

use crate::note::NoteOn;
use crate::part::Pmi;

/// One of the part-level counts of RP 4.1 Tables 22 and 17.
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
    /// `number of semantic text notes`: all of the part's. A note is no PMI element
    /// ([`Self::Elements`], §10.1.1).
    Notes,
    /// `number of semantic text notes on part`.
    NotesOnPart,
    /// `number of semantic text notes on geometry`.
    NotesOnGeometry,
    /// `number of semantic text notes on PMI`.
    NotesOnPmi,
}

impl Count {
    /// Every count the writer states of a part with PMI, in the order it writes them.
    pub const WRITTEN: [Self; 7] = [
        Self::Elements,
        Self::Locations,
        Self::Sizes,
        Self::Tolerances,
        Self::CompositeTolerances,
        Self::Datums,
        Self::DatumTargets,
    ];

    /// The counts it states after those of a part with notes.
    pub const OF_NOTES: [Self; 4] = [
        Self::Notes,
        Self::NotesOnPart,
        Self::NotesOnGeometry,
        Self::NotesOnPmi,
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
            Self::Notes => "number of semantic text notes",
            Self::NotesOnPart => "number of semantic text notes on part",
            Self::NotesOnGeometry => "number of semantic text notes on geometry",
            Self::NotesOnPmi => "number of semantic text notes on PMI",
        }
    }

    /// The count a representation item's name gives.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let mut all = [Self::DatumFeatures]
            .into_iter()
            .chain(Self::WRITTEN)
            .chain(Self::OF_NOTES);
        all.find(|c| c.name() == name)
    }
}

impl<I> Pmi<I> {
    /// Each count of `Count::WRITTEN` of these records.
    #[must_use]
    pub fn counts(&self) -> [(Count, u64); 7] {
        use crate::dimension::Measured::{Angle, Distance};
        let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
        let tolerances = || {
            let general = self.overall.iter().chain(&self.unspecified);
            self.tolerances.iter().chain(general)
        };
        let frames: usize = tolerances().map(|t| t.frames().len()).sum();
        let locations = self
            .dimensions
            .iter()
            .filter(|d| matches!(d.measured, Distance { .. } | Angle { .. }))
            .count();
        // A datum's letters are written once, whether from a datum feature or from a size.
        let datums =
            self.datums.len() + self.dimensions.iter().filter(|d| d.datum.is_some()).count();
        [
            (
                Count::Elements,
                n(self.datums.len() + self.dimensions.len() + frames + self.targets.len()),
            ),
            (Count::Locations, n(locations)),
            (Count::Sizes, n(self.dimensions.len() - locations)),
            (Count::Tolerances, n(frames)),
            (Count::CompositeTolerances, n(frames - tolerances().count())),
            (Count::Datums, n(datums)),
            (Count::DatumTargets, n(self.targets.len())),
        ]
    }

    /// Each count of `Count::OF_NOTES` of these records.
    #[must_use]
    pub fn note_counts(&self) -> [(Count, u64); 4] {
        let (mut part, mut geometry, mut pmi) = (0, 0, 0);
        for note in &self.notes {
            match note.on {
                NoteOn::Part => part += 1,
                NoteOn::Items(_) => geometry += 1,
                NoteOn::Record(_) => pmi += 1,
            }
        }
        [
            (Count::Notes, part + geometry + pmi),
            (Count::NotesOnPart, part),
            (Count::NotesOnGeometry, geometry),
            (Count::NotesOnPmi, pmi),
        ]
    }
}

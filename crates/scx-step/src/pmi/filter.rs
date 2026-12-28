// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! The filters of a frame, in the order of the two lists in AP242 edition 4.

use scx_p21::exchange::Param;

use super::Reader;

/// One entry of a frame's filtration specification. The owning tolerance is
/// [`FrameIds::entity`](super::FrameIds::entity). A missing or unreadable list still
/// gives an entry, so it cannot mean the frame has no filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpsFilter {
    /// The `GPS_FILTRATION_SPECIFICATION`.
    pub specification: u64,
    /// The reference as given, even where it does not lead to a `GPS_FILTER`.
    pub filter: Option<u64>,
    /// What filter the file names.
    pub kind: FilterKind,
    /// The measures in list order, including a place for each unread one.
    pub parameters: Vec<FilterParameter>,
}

/// The choices of `GPS_FILTRATION_ENUMERATION` this reader recognises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FilterKind {
    /// `GAUSSIAN`.
    Gaussian,
    /// `CUTOFF_LENGTH`.
    CutoffLength,
    /// An unsupported choice, broken record or list outside the reader's bounds.
    Unread,
}

/// One measure of a filter. Its place alone gives it no further meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FilterParameter {
    /// A length in the unit the measure names.
    Length(FilterLength),
    /// A broken or unsupported measure, with its reference where given.
    Unread(Option<u64>),
}

/// A length as stated and in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterLength {
    /// The `MEASURE_WITH_UNIT`.
    pub measure: u64,
    /// Its unit in the file.
    pub unit: u64,
    value: f64,
    mm_per_unit: f64,
}

// Both numbers are private and finite by construction.
impl Eq for FilterLength {}

impl FilterLength {
    /// The number in the file.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.value
    }

    /// The size of one unit in millimetres.
    #[must_use]
    pub const fn mm_per_unit(self) -> f64 {
        self.mm_per_unit
    }

    /// The length in millimetres.
    #[must_use]
    pub fn mm(self) -> f64 {
        self.value * self.mm_per_unit
    }
}

impl GpsFilter {
    pub(super) fn unread(specification: u64, filter: Option<u64>) -> Self {
        Self {
            specification,
            filter,
            kind: FilterKind::Unread,
            parameters: Vec::new(),
        }
    }
}

impl FilterKind {
    pub(super) fn of(params: &[Param]) -> Self {
        let [Param::Typed { name, value }, Param::List(values)] = params else {
            return Self::Unread;
        };
        if name != "GPS_FILTRATION_ENUMERATION" || values.is_empty() {
            return Self::Unread;
        }
        match value.as_enum() {
            Some("GAUSSIAN") => Self::Gaussian,
            Some("CUTOFF_LENGTH") => Self::CutoffLength,
            _ => Self::Unread,
        }
    }
}

impl Reader<'_> {
    pub(super) fn filter_parameter(&self, p: &Param) -> FilterParameter {
        let id = p.as_ref_id();
        let length = |measure| {
            let (value, unit, mm_per_unit, angle) = self.quantity(measure).ok()?;
            (!angle).then_some(FilterLength {
                measure,
                unit,
                value,
                mm_per_unit,
            })
        };
        match id.and_then(length) {
            Some(l) => FilterParameter::Length(l),
            None => FilterParameter::Unread(id),
        }
    }
}

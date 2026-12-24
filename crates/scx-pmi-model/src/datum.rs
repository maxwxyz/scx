// Written for solidcorex (docs/research/100-step-pmi.md); moved from scx-step's `pmi.rs`. Apache-2.0.
//! Datums: a datum feature with its letters, and what a datum system refers to.

/// A material modifier, on a tolerance or a datum reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Ⓜ.
    Maximum,
    /// Ⓛ.
    Least,
}

impl Material {
    /// Its AP242 word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Maximum => "MAXIMUM_MATERIAL_REQUIREMENT",
            Self::Least => "LEAST_MATERIAL_REQUIREMENT",
        }
    }

    /// The modifier `word` names.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        match word {
            "MAXIMUM_MATERIAL_REQUIREMENT" => Some(Self::Maximum),
            "LEAST_MATERIAL_REQUIREMENT" => Some(Self::Least),
            _ => None,
        }
    }
}

/// A datum feature and the datum it establishes.
#[derive(Clone, Debug, PartialEq)]
pub struct Datum<I> {
    /// The datum's letters (`A`, `AB`).
    pub letters: String,
    /// The file's `DATUM`, its identity where two datums of a part have the same letters; none
    /// for a datum that is no file's. The writer does not use it.
    pub entity: Option<u64>,
    /// The items of its datum feature, at least one.
    pub items: Vec<I>,
}

/// One compartment of a datum system: one datum, or several of equal weight (a common datum
/// `A-B`, RP 4.1 §6.9.8), in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compartment(
    /// Its datums, at least one, each once.
    pub Vec<DatumRef>,
);

impl From<DatumRef> for Compartment {
    fn from(d: DatumRef) -> Self {
        Self(vec![d])
    }
}

/// A datum of a compartment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatumRef {
    /// The letters of a datum of the same part.
    pub letters: String,
    /// The file's `DATUM`, as that datum's [`Datum::entity`].
    pub entity: Option<u64>,
    /// Its material modifier.
    pub material: Option<Material>,
}

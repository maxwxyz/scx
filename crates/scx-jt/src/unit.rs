// Written for solidcorex. Apache-2.0.
//! [`Unit`]: the length unit of a part's coordinates (§11.9.3).

/// The property that names the unit.
pub(crate) const KEY: &str = "JT_PROP_MEASUREMENT_UNITS";

/// A length unit a file can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// 0.001 mm.
    Micrometre,
    /// 1 mm.
    Millimetre,
    /// 10 mm.
    Centimetre,
    /// 100 mm.
    Decimetre,
    /// 1000 mm.
    Metre,
    /// 1 000 000 mm.
    Kilometre,
    /// 0.0254 mm.
    Mil,
    /// 25.4 mm.
    Inch,
    /// 304.8 mm.
    Foot,
    /// 914.4 mm.
    Yard,
    /// 1 609 344 mm.
    Mile,
}

impl Unit {
    /// Every unit.
    pub const ALL: [Self; 11] = [
        Self::Micrometre,
        Self::Millimetre,
        Self::Centimetre,
        Self::Decimetre,
        Self::Metre,
        Self::Kilometre,
        Self::Mil,
        Self::Inch,
        Self::Foot,
        Self::Yard,
        Self::Mile,
    ];

    /// Its length in millimetres.
    #[must_use]
    pub const fn mm(self) -> f64 {
        match self {
            Self::Micrometre => 0.001,
            Self::Millimetre => 1.0,
            Self::Centimetre => 10.0,
            Self::Decimetre => 100.0,
            Self::Metre => 1000.0,
            Self::Kilometre => 1.0e6,
            Self::Mil => 0.0254,
            Self::Inch => 25.4,
            Self::Foot => 304.8,
            Self::Yard => 914.4,
            Self::Mile => 1_609_344.0,
        }
    }

    /// The name a file gives it.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Micrometre => "micrometers",
            Self::Millimetre => "millimeters",
            Self::Centimetre => "centimeters",
            Self::Decimetre => "decimeters",
            Self::Metre => "meters",
            Self::Kilometre => "kilometers",
            Self::Mil => "mils",
            Self::Inch => "inches",
            Self::Foot => "feet",
            Self::Yard => "yards",
            Self::Mile => "miles",
        }
    }

    /// The unit a file names, in either letter case.
    #[must_use]
    pub fn from_file_name(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|u| u.file_name().eq_ignore_ascii_case(name))
    }
}

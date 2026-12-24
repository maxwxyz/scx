// Written for solidcorex. Apache-2.0.
//! How far what was built may be from what a file states ([`Limits`]), by the kind of value.

/// How far each kind of value may be from the file's for [`compare`](super::compare) to say that
/// it matches. The defaults are the practice's examples from industry (CAx-IF, geometric and
/// assembly validation properties 4.6, section 4.13.3), which a caller changes field by field:
///
/// ```
/// use scx_step::validation::Limits;
/// let mut limits = Limits::default();
/// limits.volume = 1e-3;
/// ```
///
/// A limit that is not a number, or is below 0, matches nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Limits {
    /// Of a volume, as a fraction of the file's: 0.005 (0.5 %).
    pub volume: f64,
    /// Of an area, as a fraction of the file's: 0.005 (0.5 %).
    pub area: f64,
    /// Of a length, as a fraction of the file's: 0.005 (0.5 %).
    pub length: f64,
    /// Of a centre, by the size of what it is the centre of: 0.02 mm and 0.001 (0.1 %) of it.
    pub centre: Near,
    /// Of a corner of a bounding box, by the box's space diagonal: 0.005 (0.5 %) of it.
    pub corner: Near,
    /// Of a notional solids centroid, by its distance from the assembly's origin: 0.0001 mm, and
    /// a millionth of it for the digits a file writes.
    pub notional: Near,
}

/// How far a point may be from the file's: a distance, and a fraction of a size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// The distance (mm).
    pub distance: f64,
    /// The fraction of the size, which is added to it.
    pub of_size: f64,
}

impl Near {
    /// Whether two points `distance` apart are near for something of this `size`. Not when either
    /// is no number.
    pub(super) fn holds(self, distance: f64, size: f64) -> bool {
        distance <= self.distance + self.of_size * size
    }
}

impl Default for Limits {
    fn default() -> Self {
        let near = |distance, of_size| Near { distance, of_size };
        Self {
            volume: 5e-3,
            area: 5e-3,
            length: 5e-3,
            centre: near(0.02, 1e-3),
            corner: near(0.0, 5e-3),
            notional: near(1e-4, 1e-6),
        }
    }
}

impl Limits {
    /// One fraction for all ([`check`](super::check)'s).
    pub(super) const fn all(fraction: f64) -> Self {
        let near = Near {
            distance: 0.0,
            of_size: fraction,
        };
        Self {
            volume: fraction,
            area: fraction,
            length: fraction,
            centre: near,
            corner: near,
            notional: near,
        }
    }
}

// Written for solidcorex. Apache-2.0.
//! Where the references of a datum system meet, exactly: points as quotients of exact sums
//! ([`Expansion`]), so a reference given by a far point loses nothing to the subtraction of that
//! point.
// perf: exact sums cost some 60,000 instructions for a system of references along simple
// directions, about a million on average for slanted ones and some millions where the numbers are
// of any size; sums in `f64` took under 10,000. A list is worked out once and read many times.

use scx_num::expansion::Expansion;
use scx_num::math::Point3;
use scx_num::vector3d::{UnitVec3, Vec3};

/// The most a unit direction read from `f64` is off in each part, relative: its length and its
/// quotient are each rounded.
const DIRECTION_ROUNDING: f64 = 2.0 * f64::EPSILON;

/// A direction of any length but 0, exactly.
#[derive(Clone, Debug)]
pub(super) struct Way([Expansion; 3]);

impl Way {
    pub(super) fn of(v: Vec3) -> Self {
        Self(v.to_array().map(Expansion::of))
    }

    fn dot(&self, other: &Self) -> Expansion {
        let [x, y, z] = &self.0;
        let [a, b, c] = &other.0;
        x.mul(a).add(&y.mul(b)).add(&z.mul(c))
    }

    pub(super) fn cross(&self, other: &Self) -> Self {
        let [x, y, z] = &self.0;
        let [a, b, c] = &other.0;
        Self([
            y.mul(c).sub(&z.mul(b)),
            z.mul(a).sub(&x.mul(c)),
            x.mul(b).sub(&y.mul(a)),
        ])
    }

    fn scaled(&self, by: &Expansion) -> Self {
        Self([0, 1, 2].map(|i| self.part(i).mul(by)))
    }

    fn sub(&self, other: &Self) -> Self {
        Self([0, 1, 2].map(|i| self.part(i).sub(other.part(i))))
    }

    /// Its part square to `other`, times the square of `other`'s length.
    pub(super) fn square_to(&self, other: &Self) -> Self {
        self.scaled(&other.dot(other))
            .sub(&other.scaled(&self.dot(other)))
    }

    /// Itself over `by`, each part converted out of its exact sums once.
    fn over(&self, by: &Expansion) -> Vec3 {
        Vec3::from_array([0, 1, 2].map(|i| self.part(i).quotient(by)))
    }

    /// The sum of its parts' magnitudes: a measure to read it by whatever its size.
    fn size(&self) -> Expansion {
        self.0.iter().fold(Expansion::of(0.0), |sum, part| {
            if part.sign() < 0 {
                sum.sub(part)
            } else {
                sum.add(part)
            }
        })
    }

    /// Its unit direction, for the frame's axes; `None` for one of length 0.
    pub(super) fn unit(&self) -> Option<UnitVec3> {
        let (_, unit) = self.over(&self.size()).length_and_unit()?;
        Some(unit)
    }

    /// Whether it is exactly square to `v`: read before anything is converted, as a cosine that
    /// is not 0 can be too small for `f64`.
    pub(super) fn is_square(&self, v: UnitVec3) -> bool {
        self.dot(&Self::of(*v)).sign() == 0
    }

    /// Whether it is exactly parallel to `v`, read in the same way.
    pub(super) fn is_parallel(&self, v: UnitVec3) -> bool {
        self.cross(&Self::of(*v)).0.iter().all(|x| x.sign() == 0)
    }

    /// The cosine of its angle to `v`, converted once: not for its sign or whether it is 0.
    pub(super) fn cosine(&self, v: UnitVec3) -> f64 {
        let size = self.size();
        self.dot(&Self::of(*v)).quotient(&size) / length(self.over(&size))
    }

    /// The sine of its angle to `v`, converted once: not for whether it is 0.
    pub(super) fn sine(&self, v: UnitVec3) -> f64 {
        let size = self.size();
        length(self.cross(&Self::of(*v)).over(&size)) / length(self.over(&size))
    }

    #[allow(clippy::indexing_slicing)] // three parts, and every caller counts to three
    fn part(&self, i: usize) -> &Expansion {
        &self.0[i]
    }
}

/// The length of a finite `v`, whatever the size of its squares.
fn length(v: Vec3) -> f64 {
    v.length_and_unit().map_or(0.0, |(length, _)| length)
}

/// The way between two places, exactly: `way / over`.
pub(super) struct Offset {
    way: Way,
    over: Expansion,
}

impl Offset {
    /// Itself, converted once.
    pub(super) fn converted(&self) -> Vec3 {
        self.way.over(&self.over)
    }

    /// The unit direction of one longer than `linear`, a length from 0: with 0, of any that is not
    /// exactly 0. Taken from the exact way, and turned round where the divisor is negative.
    pub(super) fn past(&self, linear: f64) -> Option<UnitVec3> {
        let unit = self.way.unit()?;
        if linear > 0.0 && length(self.converted()) <= linear {
            return None;
        }
        Some(if self.over.sign() < 0 { -unit } else { unit })
    }
}

/// A point, exactly: `from / over` from the system's base.
#[derive(Clone, Debug)]
pub(super) struct Place {
    from: Way,
    over: Expansion,
}

impl Place {
    /// `point` as seen from `base`: both finite.
    pub(super) fn seen(point: Point3, base: Point3) -> Self {
        let (p, b) = (point.to_vec(), base.to_vec());
        Self {
            from: Way([
                Expansion::difference(p.x, b.x),
                Expansion::difference(p.y, b.y),
                Expansion::difference(p.z, b.z),
            ]),
            over: Expansion::of(1.0),
        }
    }

    /// The point in the coordinates `base` is given in, converted once.
    pub(super) fn in_world(&self, base: Point3) -> Point3 {
        let whole = Way::of(base.to_vec()).scaled(&self.over);
        let sum = Way([0, 1, 2].map(|i| self.from.part(i).add(whole.part(i))));
        sum.over(&self.over).to_point()
    }

    /// The way here from `other`, times both divisors.
    pub(super) fn way_from(&self, other: &Self) -> Way {
        self.from
            .scaled(&other.over)
            .sub(&other.from.scaled(&self.over))
    }

    /// The way here from `other`.
    pub(super) fn from(&self, other: &Self) -> Offset {
        Offset {
            way: self.way_from(other),
            over: self.over.mul(&other.over),
        }
    }

    /// Where the line through here along `way` crosses the plane through `at` square to `normal`;
    /// `None` for a line exactly along it.
    pub(super) fn crossing(&self, way: &Way, at: &Self, normal: &Way) -> Option<Self> {
        let rate = way.dot(normal);
        if rate.sign() == 0 {
            return None;
        }
        let own = at.over.mul(&rate);
        let run = way.scaled(&at.way_from(self).dot(normal));
        Some(Self {
            from: Way([0, 1, 2].map(|i| self.from.part(i).mul(&own).add(run.part(i)))),
            over: self.over.mul(&own),
        })
    }

    /// The point nearest `at` of the line through here along `way`.
    pub(super) fn foot(&self, way: &Way, at: &Self) -> Option<Self> {
        self.crossing(way, at, way)
    }

    /// The way here from the line through `on` along `way`, square to it.
    pub(super) fn off(&self, on: &Self, way: &Way) -> Offset {
        Offset {
            way: self.way_from(on).square_to(way),
            over: self.over.mul(&on.over).mul(&way.dot(way)),
        }
    }

    /// How far here a line given by `at` along `direction` may be off by the rounding of its
    /// direction, and with `is_normal` a plane square to it. A part of 0 or 1 is exact: a plane
    /// or an axis square to the world stays where it is however far away it is given.
    pub(super) fn unsure(&self, at: &Self, direction: UnitVec3, is_normal: bool) -> f64 {
        let way = self.from(at).converted().to_array();
        way.into_iter()
            .zip(direction.to_array())
            .filter(|(_, d)| *d != 0.0 && d.abs() != 1.0)
            .map(|(way, d)| (way * if is_normal { d } else { 1.0 }).abs() * DIRECTION_ROUNDING)
            .sum()
    }
}

/// The most the sine or cosine of two unit directions is off by their rounding.
pub(super) const TILT_ROUNDING: f64 = 2.0 * DIRECTION_ROUNDING;

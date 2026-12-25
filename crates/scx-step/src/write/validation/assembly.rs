// Written for solidcorex. Apache-2.0.
//! What a file states of its assemblies and of the parts placed in them, written for
//! [`crate::validation::compare`] (its `assembly` module has the practice's definitions): an
//! assembly's number of children and its notional solids centroid, and of each placed part the
//! centroids of the solids and of the sheets it places, in the assembly's frame.
//!
//! The centroids follow from the parts' own ([`Validation`]). One that depends on a part whose
//! own are not written ([`Written::omitted`](crate::write::Written::omitted) has the cause) is
//! left out with them; the assembly's structure is stated all the same.
//!
//! Each centroid is written only where it is known well enough, the rounding of the places and of
//! the sums included: that of an instance as a part's own is ([`within`](super::within)), and that
//! of the notional solids to what [`Limits`] allows a reader. One that is not is in
//! [`Written::omitted`](crate::write::Written::omitted) too.

use std::collections::BTreeMap;

use scx_mass::RelAccuracy;
use scx_num::frame::Frame;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::exchange::{Instance, Param};
use scx_p21::{P21Error, Writer};

use super::{GEOMETRIC, Property, SHEET_CENTROID, Validation, point, property, s};
use crate::validation::{ASSEMBLY, Limits, Moment, NOTIONAL_NAME};
use crate::write::{Omitted, Part};

/// A child as it was written.
pub(crate) struct Placed {
    /// The assembly it is in (its index in the list written).
    pub parent: usize,
    /// Which of its children it is (the index in the assembly's own list).
    pub index: usize,
    /// The part it places (its index).
    pub child: usize,
    /// Where.
    pub placement: Frame,
    /// The occurrence's name.
    pub name: String,
    /// The occurrence's `PRODUCT_DEFINITION_SHAPE` (entity id).
    pub shape: u64,
}

/// The entities the parts were written as, by their index.
pub(crate) struct Ids<'a> {
    /// Their `PRODUCT_DEFINITION`s.
    pub definitions: &'a [u64],
    /// Their `PRODUCT_DEFINITION_SHAPE`s.
    pub shapes: &'a [u64],
    /// The context of the file's units.
    pub ctx: u64,
}

/// Where `placement` puts `p`, and how far its rounding may put it from there, mm: some last
/// places of `p`, for the turn, and one of where it comes to stand.
fn to_world(placement: &Frame, p: Point3) -> (Point3, f64) {
    let at = placement.to_world(p);
    let error = f64::EPSILON * (8.0 * p.to_vec().length() + at.to_vec().length());
    (at, error)
}

/// The volume or the area of some bodies, and its centroid in some frame.
#[derive(Clone, Copy)]
struct Weighed {
    weight: f64,
    /// How far the weight may be off.
    weight_error: f64,
    at: Point3,
    /// How far the centroid may be off, mm.
    error: f64,
    /// No point of the bodies is farther than this from the centroid, mm: what its error is held
    /// against, as a part's is against its box. Whatever the turns, it is the same in every frame,
    /// and where the parts' centroids are good enough so is that of all of them.
    reach: f64,
}

/// The solids and the sheets, each `None` where it is not known.
type Both = [Option<Weighed>; 2];

impl Weighed {
    const NONE: Self = Self {
        weight: 0.0,
        weight_error: 0.0,
        at: Point3::ORIGIN,
        error: 0.0,
        reach: 0.0,
    };

    /// Those of a part, whose properties are `v`.
    fn own(v: &Validation) -> Both {
        let of = |weight, weight_error, [x, y, z]: [f64; 3], error| Self {
            weight,
            weight_error,
            at: Point3::new(x, y, z),
            error,
            reach: v.size,
        };
        [
            match (v.volume, v.centroid) {
                (Some(w), Some(c)) => Some(of(w, v.volume_error, c, v.centroid_error)),
                _ => Some(Self::NONE),
            },
            match (v.sheet_area, v.sheet_centroid) {
                (Some(w), Some(c)) => Some(of(w, v.sheet_area_error, c, v.sheet_centroid_error)),
                (Some(_), None) => None,
                (None, _) => Some(Self::NONE),
            },
        ]
    }

    /// These, standing at `placement`.
    fn placed(self, placement: &Frame) -> Self {
        let (at, error) = to_world(placement, self.at);
        Self {
            at,
            error: self.error + error,
            ..self
        }
    }

    /// All of these together.
    fn sum(all: &[Self]) -> Self {
        let some = || all.iter().filter(|b| b.weight > 0.0);
        let weight: f64 = some().map(|b| b.weight).sum();
        // The moments are about the centroid as it comes out first: about the origin, the error of
        // a weight would count times the distance.
        let about = some().fold(Point3::ORIGIN, |sum, b| {
            sum + b.at.to_vec() * (b.weight / weight)
        });
        let (mut sum, mut off) = (Moment::default(), 0.0);
        for b in some() {
            let from = b.at - about;
            let first = from * b.weight;
            let rounding = Vec3::splat(f64::EPSILON * first.length());
            sum.add(1.0, [b.weight, b.weight_error], [first, rounding]);
            off += (b.weight + b.weight_error) * b.error + b.weight_error * from.length();
        }
        let Some(([x, y, z], rounding)) = sum.centroid(about) else {
            return Self::NONE;
        };
        let at = Point3::new(x, y, z);
        let reach = some().map(|b| (b.at - at).length() + b.reach);
        Self {
            weight: sum.amount.value,
            weight_error: sum.amount.error,
            at,
            // Past every limit where the weight may be none.
            error: rounding + off / (sum.amount.value - sum.amount.error).max(0.0),
            reach: reach.fold(0.0, f64::max),
        }
    }

    /// Whether the centroid is known to `accuracy`.
    fn known(&self, accuracy: RelAccuracy) -> bool {
        self.error <= accuracy.get() * self.reach
    }
}

/// What the parts written weigh, everything below them included.
struct Below<'a> {
    parts: &'a [Part<'a>],
    own: BTreeMap<usize, &'a Validation>,
    done: BTreeMap<usize, Both>,
}

impl Below<'_> {
    /// Those of part `part`, in its frame. No part holds itself, the writer has walked them. But
    /// where assemblies share parts, one may be nested deeper than the writer went to come to it:
    /// the way down is kept here and not on the call stack.
    fn of(&mut self, part: usize) -> Both {
        let mut way = vec![(part, false)];
        while let Some((part, below_done)) = way.pop() {
            if self.done.contains_key(&part) {
                continue;
            }
            let children = self.parts.get(part).map_or(&[][..], |p| &p.children);
            if below_done || children.is_empty() {
                let sum = self.sum(part);
                self.done.insert(part, sum);
            } else {
                way.push((part, true));
                way.extend(children.iter().map(|c| (c.part, false)));
            }
        }
        self.done.get(&part).copied().unwrap_or([None; 2])
    }

    /// Those of part `part`, when what it places has its own.
    fn sum(&self, part: usize) -> Both {
        let Some(p) = self.parts.get(part) else {
            return [None; 2];
        };
        let own = match self.own.get(&part) {
            Some(v) => Weighed::own(v),
            None if p.bodies.is_empty() => [Some(Weighed::NONE); 2],
            None => [None; 2],
        };
        let mut all = own.map(|own| own.map(|own| vec![own]));
        for c in &p.children {
            let more = self.done.get(&c.part).copied().unwrap_or([None; 2]);
            for (all, more) in all.iter_mut().zip(more) {
                match (all.as_mut(), more) {
                    (Some(all), Some(more)) => all.push(more.placed(&c.placement)),
                    _ => *all = None,
                }
            }
        }
        all.map(|all| all.map(|all| Weighed::sum(&all)))
    }
}

/// Writes what the assemblies of `placed` (in the order written) state: `parts` and `own` are
/// the parts and the validation properties written of them, at `accuracy`. Gives what is not known
/// well enough to be written, each with the index of its assembly.
pub(crate) fn write(
    w: &mut Writer,
    placed: &[Placed],
    parts: &[Part<'_>],
    own: &[Validation],
    accuracy: RelAccuracy,
    ids: &Ids<'_>,
) -> Result<Vec<(usize, Omitted)>, P21Error> {
    let mut omitted = Vec::new();
    let mut below = Below {
        parts,
        own: own.iter().map(|v| (v.part, v)).collect(),
        done: BTreeMap::new(),
    };
    for children in placed.chunk_by(|a, b| a.parent == b.parent) {
        let Some(parent) = children.first().map(|c| c.parent) else {
            continue;
        };
        let (Some(&definition), Some(&shape)) =
            (ids.definitions.get(parent), ids.shapes.get(parent))
        else {
            continue;
        };
        let left = structure(w, children, definition, shape, ids.ctx)?;
        omitted.extend(left.map(|error| (parent, Omitted::Notional { error })));
        for c in children {
            let [solids, open] = below.of(c.child);
            for (all, sheets, item, name) in [
                (solids, false, "centre point", "centroid"),
                (open, true, "surface centre point", SHEET_CENTROID),
            ] {
                let Some(all) = all.filter(|all| all.weight > 0.0) else {
                    continue;
                };
                let all = all.placed(&c.placement);
                if !all.known(accuracy) {
                    let left = Omitted::Instance {
                        child: c.index,
                        sheets,
                        error: all.error,
                    };
                    omitted.push((parent, left));
                    continue;
                }
                let item = point(w, item, all.at.to_array())?;
                let p = Property {
                    family: GEOMETRIC,
                    of: c.shape,
                    description: &format!("centroid of instance {}", c.name),
                    name,
                    items: &[item],
                    ctx: ids.ctx,
                };
                property(w, &p)?;
            }
        }
    }
    Ok(omitted)
}

/// Writes the number of `children` of the assembly `definition`, and the centroid of their
/// notional solids on its `shape`. Where that is not known well enough for a reader to find it
/// right, gives how far it may be off (mm) instead.
fn structure(
    w: &mut Writer,
    children: &[Placed],
    definition: u64,
    shape: u64,
    ctx: u64,
) -> Result<Option<f64>, P21Error> {
    // An integer item's value is a real number in the file: the schema's type of it is NUMBER
    // (the practice's section 4.10.1).
    let (mut n, mut sum) = (0.0, Moment::default());
    for c in children {
        n += 1.0;
        let (at, error) = to_world(&c.placement, Point3::new(10.0, 10.0, 10.0));
        sum.point(at, error);
    }
    let count = "number of children";
    let item = w.add_distinct(Instance::simple(
        "INTEGER_REPRESENTATION_ITEM",
        vec![s(count), Param::Real(n)],
    ))?;
    let p = Property {
        family: ASSEMBLY,
        of: definition,
        description: count,
        name: count,
        items: &[item],
        ctx,
    };
    property(w, &p)?;
    let Some((mean, error)) = sum.centroid(Point3::ORIGIN) else {
        return Ok(None);
    };
    // The reader allows for its own rounding beside the limit.
    let distance = Vec3::from(mean).length();
    if !Limits::PRACTICE.notional.holds(error, distance) {
        return Ok(Some(error));
    }
    let item = point(w, "centre point", mean)?;
    let p = Property {
        family: ASSEMBLY,
        of: shape,
        description: NOTIONAL_NAME,
        name: NOTIONAL_NAME,
        items: &[item],
        ctx,
    };
    property(w, &p)?;
    Ok(None)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Bodies whose weights and centroids are just within the accuracy are so together, however
    /// far apart they are, and so are assemblies of them; and however each of them is off within
    /// its errors, the centroid of all is within its own.
    #[test]
    fn what_is_known_well_enough_is_so_together() {
        let accuracy = RelAccuracy::new(1e-6).unwrap();
        let body = |weight: f64, x: f64, reach: f64| Weighed {
            weight,
            weight_error: 0.999e-6 * weight,
            at: Point3::new(x, 0.0, 0.0),
            error: 0.999e-6 * reach,
            reach,
        };
        for away in [0.0, 1e3, 1e8] {
            let all = [
                body(1.0, away - 50.0, 1.0),
                body(3.0, away + 50.0, 2.0),
                body(5.0, away + 70.0, 0.5),
            ];
            assert!(all.iter().all(|b| b.known(accuracy)));
            let sum = Weighed::sum(&all);
            assert!(sum.known(accuracy), "{} {}", sum.error, sum.reach);
            assert!((sum.at.x - away - 50.0).abs() < 1e-6, "{:?}", sum.at);
            let far = body(9.0, away - 1e4, 1.0);
            assert!(Weighed::sum(&[sum, far]).known(accuracy));

            let ends = [-1.0, 1.0];
            for (heavier, right) in ends.iter().flat_map(|a| ends.map(|b| (a, b))) {
                let (mut weight, mut first) = (0.0, 0.0);
                for b in &all {
                    // The right ones heavier and the left ones lighter, or the other way round.
                    let side = (b.at.x - sum.at.x).signum();
                    let w = b.weight + heavier * side * b.weight_error;
                    weight += w;
                    first += w * (b.at.x - away + right * b.error);
                }
                let off = (first / weight - (sum.at.x - away)).abs();
                assert!(off <= sum.error, "{off} {}", sum.error);
            }
        }
    }
}

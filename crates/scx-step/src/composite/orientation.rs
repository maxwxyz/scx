// Written for solidcorex. Apache-2.0.
//! The basis directions ply angles are measured from (the practice's section 3.1.2.2).

use scx_num::vector3d::Vec3;
use scx_p21::exchange::{Exchange, Instance, Param};
use scx_p21::part42::geom::Placement;

use super::graph::{Graph, items, plain, representation, text};
use super::shape::{Geometry, Outline, angle};
use super::{Unread, UnreadKind};

/// A fibre angle of a ply and the basis it is measured from.
#[derive(Clone, Debug, PartialEq)]
pub struct Orientation {
    /// The `PLY_ANGLE_REPRESENTATION` (entity id).
    pub entity: u64,
    /// The angle's name, such as `45`; empty: none.
    pub name: String,
    /// The angle as stated (radians), right-handed about the direction from the base surface to
    /// the topmost ply.
    pub angle: f64,
    /// The basis (an index into [`Composites::rosettes`](super::Composites::rosettes)); `None`
    /// where the file gives none.
    pub rosette: Option<usize>,
}

/// A basis direction, commonly called a rosette (`REINFORCEMENT_ORIENTATION_BASIS`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rosette {
    /// The basis (entity id).
    pub entity: u64,
    /// Its item's name, or its own where that is blank.
    pub name: String,
    /// The direction.
    pub basis: Basis,
}

/// Where the fibres of a ply of 0° run. In every kind the 33 direction is the normal of the
/// base surface at the point, from it towards the topmost ply, and a ply's angle turns the 11
/// direction about it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Basis {
    /// `CARTESIAN_11`: along the placement's X, whose Z is the 33 direction.
    Placement(Placement),
    /// `CURVE_11`: along the curve's tangent.
    Curve {
        /// The curve.
        curve: Outline,
        /// An angle added to every ply's (`fiber_11_offset`, radians); 0 where none is stated.
        offset: f64,
        /// The tangent is taken against the curve's sense.
        reverse: bool,
    },
    /// `CYLINDRICAL_11`: along the cylinder's surface in a plane through its centre line. The
    /// curve is that intersection.
    Cylinder(Outline),
    /// `POLAR_11`: outwards from the placement's origin.
    Radial(Placement),
    /// A basis that is not read: [`Composites::unread`](super::Composites::unread) says what it
    /// is.
    Unread,
}

impl Rosette {
    /// The direction (a unit vector) the fibres of a ply at `angle` run, where it is the same at
    /// every point: for [`Basis::Placement`] with usable directions. `None` for the others.
    #[must_use]
    pub fn fibre(&self, angle: f64) -> Option<Vec3> {
        let Basis::Placement(p) = &self.basis else {
            return None;
        };
        let turned = crate::geom::frame(p)?.turned(angle)?;
        Some(turned.x().as_vec())
    }
}

/// The basis `#id`; what of it is not read goes to `unread`.
pub(super) fn rosette(
    ex: &Exchange,
    graph: &Graph<'_>,
    geometry: &mut Geometry<'_>,
    id: u64,
    unread: &mut Vec<Unread>,
) -> Option<Rosette> {
    let e = ex
        .get(id)
        .filter(|e| e.has("REINFORCEMENT_ORIENTATION_BASIS"))?;
    let p = representation(e)?;
    let context = p.get(2).and_then(Param::as_ref_id);
    // The schema has one item; the practice's figure 18 lists a curve's offset and sense beside
    // it.
    let item = items(e).find_map(|i| {
        let e = ex.get(i)?;
        let kind = BASES.iter().find(|k| e.has(k.0))?;
        Some((i, e, kind.1))
    });
    let mut say = |entity, what| {
        unread.push(Unread { entity, what });
        Basis::Unread
    };
    let basis = match item {
        None => say(id, UnreadKind::OtherBasis),
        Some((_, _, Kind::PointArray)) => say(id, UnreadKind::PointArray),
        Some((_, _, Kind::UserDefined)) => say(id, UnreadKind::UserDefined),
        Some((i, e, kind)) => {
            let read = match kind {
                Kind::Cartesian => geometry.placement(context, i).map(Basis::Placement),
                Kind::Polar => geometry.placement(context, i).map(Basis::Radial),
                Kind::Curve => geometry.outline(context, i).map(|curve| {
                    let (offset, reverse) = of_curve(ex, graph, i, e);
                    Basis::Curve {
                        curve: (*curve).clone(),
                        offset,
                        reverse,
                    }
                }),
                _ => geometry
                    .outline(context, i)
                    .map(|curve| Basis::Cylinder((*curve).clone())),
            };
            read.unwrap_or_else(|e| say(id, UnreadKind::Malformed(Box::new(e))))
        }
    };
    let name = item
        .map(|(_, e, _)| item_name(e))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| text(p, 0));
    Some(Rosette {
        entity: id,
        name: name.to_owned(),
        basis,
    })
}

#[derive(Clone, Copy)]
enum Kind {
    Cartesian,
    Curve,
    Cylindrical,
    Polar,
    PointArray,
    UserDefined,
}

/// The members of the schema's `basis_11_direction_member`.
const BASES: [(&str, Kind); 6] = [
    ("CARTESIAN_11", Kind::Cartesian),
    ("CURVE_11", Kind::Curve),
    ("CYLINDRICAL_11", Kind::Cylindrical),
    ("POLAR_11", Kind::Polar),
    ("POINT_ARRAY", Kind::PointArray),
    ("USER_DEFINED_11", Kind::UserDefined),
];

/// The name of a representation item.
pub(super) fn item_name(e: &Instance) -> &str {
    if e.is_complex() {
        e.record("REPRESENTATION_ITEM").map_or("", |p| text(p, 0))
    } else {
        text(e.params(), 0)
    }
}

/// The offset (radians) and sense of the `CURVE_11` `#id`: its own measure (the practice's
/// example), else the plane angle and the boolean of a representation that lists it (its
/// figure 18). One of several is the one named so.
fn of_curve(ex: &Exchange, graph: &Graph<'_>, id: u64, e: &Instance) -> (f64, bool) {
    let own = angle(ex, e);
    let (mut offsets, mut senses) = (Vec::new(), Vec::new());
    for rep in graph.curve_11.get(&id).map_or(&[][..], Vec::as_slice) {
        for item in ex.get(*rep).into_iter().flat_map(items) {
            let Some(e) = ex.get(item).filter(|_| item != id) else {
                continue;
            };
            if let Some(a) = angle(ex, e) {
                offsets.push((plain(item_name(e)), a));
            } else if let Some(b) = boolean(e) {
                senses.push((plain(item_name(e)), b));
            }
        }
    }
    (
        own.or_else(|| one_of(&offsets, "offset")).unwrap_or(0.0),
        one_of(&senses, "reverse").unwrap_or(false),
    )
}

/// The one value of `found`: of those whose name has `word`, else of all. `None` where they
/// differ.
pub(super) fn one_of<T: Copy + PartialEq>(found: &[(String, T)], word: &str) -> Option<T> {
    let any = found.iter().any(|(n, _)| n.contains(word));
    let mut values = found
        .iter()
        .filter(|(n, _)| !any || n.contains(word))
        .map(|f| f.1);
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

/// The value of a `BOOLEAN_REPRESENTATION_ITEM`.
fn boolean(e: &Instance) -> Option<bool> {
    let own = e.record("BOOLEAN_REPRESENTATION_ITEM")?;
    if e.is_complex() {
        e.record("BOOLEAN_LITERAL")?.first()?.as_bool()
    } else {
        own.get(1)?.as_bool()
    }
}

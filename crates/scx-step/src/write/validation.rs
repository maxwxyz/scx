// Written for solidcorex. Apache-2.0.
//! Geometric validation properties (CAx-IF recommended practice): the volume, surface area and
//! centroid of a part, written beside its shape so a reader can check what it built, and read
//! back by [`crate::validation::read`]. What an assembly states of its structure and of the
//! parts it places is in [`assembly`], what single bodies, faces and edges state in [`items`],
//! what its meshes do in [`meshes`].
//!
//! A property is a `PROPERTY_DEFINITION` named `geometric validation property` on the part's
//! `PRODUCT_DEFINITION_SHAPE`, with a `PROPERTY_DEFINITION_REPRESENTATION` to a
//! `REPRESENTATION` of one `MEASURE_REPRESENTATION_ITEM` (`volume measure`, `surface area
//! measure`) or one `CARTESIAN_POINT` (`centre point`) for its solids, and of `independent surface
//! area measure` and `surface centre point` for its sheets. The measures are in cubic and square
//! millimetres, each a `DERIVED_UNIT` of the context's millimetre (a `VOLUME_UNIT` or
//! `AREA_UNIT`), as the recommended practice spells them; the centroid is in the context's
//! millimetres, like every coordinate. [`crate::validation::read`] reads them back.
//!
//! The part's box is the two `bounding box corner point`s of one representation, in the same
//! context (the practice's section 4.11): the tight box of its bodies, by the values their points
//! reach ([`scx_bodyq::tight_body_boxes`]).
//!
//! The values come from [`scx_mass::mass`] at the accuracy the caller asks for, and are written
//! only where the integrator's own estimate is within it; otherwise the part is listed in
//! [`Written::omitted`](super::Written::omitted) with the cause.

use scx_bodyq::{BodyqError, tight_body_boxes};
use scx_brep::op::{Cx, Scratch};
use scx_brep::{Brep, Face, FaceSide};
use scx_mass::{MassError, MassSpec, RelAccuracy, face_area, mass};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Owed;
use scx_num::extent3d::Extent3d;
use scx_num::vector3d::Point3;
use scx_p21::exchange::{Instance, Param, Record};
use scx_p21::{P21Error, Writer};

pub(crate) mod assembly;
pub(crate) mod items;
pub(crate) mod meshes;

/// The name every geometric validation property carries.
const GEOMETRIC: &str = "geometric validation property";

/// The validation properties a part's bodies have, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Validation {
    /// The part (its index in the list written).
    pub part: usize,
    /// The volume of its solids, mm^3; `None` when it has none.
    pub volume: Option<f64>,
    /// The area of its boundary (sheets included), mm^2.
    pub area: f64,
    /// The centroid of its solids' volume; `None` when it has none.
    pub centroid: Option<[f64; 3]>,
    /// The area of its sheets alone, the faces with no material on either side, mm^2; `None` when
    /// it has none.
    pub sheet_area: Option<f64>,
    /// The centroid of its sheets' area; `None` when it has none, or when one of its bodies has
    /// both sheets and solids (their centroids are not integrated apart).
    pub sheet_centroid: Option<[f64; 3]>,
    /// The box about all its bodies, by its least and its greatest corner; `None` when it could
    /// not be found ([`Omitted::Box`](super::Omitted::Box)).
    pub bounding_box: Option<[[f64; 3]; 2]>,
    /// The integrator's error estimate of the volume.
    pub volume_error: f64,
    /// The integrator's error estimate of the area.
    pub area_error: f64,
    /// As [`scx_mass::Mass::owed`]: [`Owed::ScxRetry`] where a face was integrated by scx's own
    /// retry (PF1222). The writer has no result body to note it on, so it is reported here.
    pub owed: Option<Owed>,
}

/// Whether `f` has no material on either side: a sheet's face.
fn bare(f: Face<'_>) -> bool {
    FaceSide::BOTH
        .iter()
        .all(|&side| !f.shell(side).region().is_solid())
}

/// The sums of a part's bodies.
pub(crate) fn totals(
    part: usize,
    bodies: &[&Brep],
    accuracy: RelAccuracy,
    scratch: &mut Scratch,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Validation, MassError> {
    let spec = MassSpec::new(accuracy).with_about(Point3::new(0.0, 0.0, 0.0));
    let (mut volume, mut area, mut first) = (0.0, 0.0, [0.0; 3]);
    let (mut volume_error, mut area_error, mut owed) = (0.0, 0.0, None);
    // The sheets' area, its moment (`None`: not known), and whether there is any.
    let (mut sheets, mut sheet_first, mut any_sheet) = (0.0, Some([0.0; 3]), false);
    for b in bodies.iter().filter(|b| b.faces().len() > 0) {
        let m = mass(b, &spec, scratch, budget, stop)?;
        volume += m.volume;
        area += m.area;
        first = [
            first[0] + m.first.x,
            first[1] + m.first.y,
            first[2] + m.first.z,
        ];
        volume_error += m.error.volume;
        area_error += m.error.area;
        owed = owed.or(m.owed);
        if b.faces().all(bare) {
            any_sheet = true;
            sheets += m.area;
            sheet_first = sheet_first
                .map(|[x, y, z]| [x + m.area_first.x, y + m.area_first.y, z + m.area_first.z]);
        } else {
            for f in b.faces().filter(|&f| bare(f)) {
                any_sheet = true;
                sheets += face_area(f, accuracy, scratch, budget, stop)?.value;
                sheet_first = None;
            }
        }
    }
    let solid = volume > 0.0;
    Ok(Validation {
        part,
        volume: solid.then_some(volume),
        area,
        centroid: solid.then(|| first.map(|x| x / volume)),
        sheet_area: any_sheet.then_some(sheets),
        sheet_centroid: sheet_first
            .filter(|_| any_sheet && sheets > 0.0)
            .map(|first| first.map(|x| x / sheets)),
        bounding_box: None,
        volume_error,
        area_error,
        owed,
    })
}

/// How far the largest value a search reached may be from the certified one to be the box's, in
/// millimetres. The certified box is grown by the body's zone and accuracy, and a file that
/// states it has a point past the part. A value farther from it may be short of a bulge that the
/// search could not prove to be in the face, and the certified one is stated.
const REACHED: f64 = 1e-3;

/// The box about a part's bodies; `None` when they have no face.
pub(crate) fn bounds(
    bodies: &[&Brep],
    cx: &mut Cx<'_>,
) -> Result<Option<[[f64; 3]; 2]>, BodyqError> {
    let corners = |b: Extent3d| {
        (
            [b.x_min(), b.y_min(), b.z_min()],
            [b.x_max(), b.y_max(), b.z_max()],
        )
    };
    let side = |reached: f64, certified: f64| {
        if (reached - certified).abs() <= REACHED {
            reached
        } else {
            certified
        }
    };
    let mut all: Option<[[f64; 3]; 2]> = None;
    for b in bodies.iter().filter(|b| b.faces().len() > 0) {
        let one = tight_body_boxes(b, cx)?;
        let (inner, outer) = (corners(one.inner), corners(one.outer));
        let low = by_axis(inner.0, outer.0, side);
        let high = by_axis(inner.1, outer.1, side);
        all = Some(all.map_or([low, high], |[l, h]| {
            [by_axis(l, low, f64::min), by_axis(h, high, f64::max)]
        }));
    }
    Ok(all)
}

/// `f` of `a` and `b` on each axis.
fn by_axis([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3], f: fn(f64, f64) -> f64) -> [f64; 3] {
    [f(ax, bx), f(ay, by), f(az, bz)]
}

/// Whether the estimate is within `accuracy` of the value: what "proved" means for a number the
/// integrator estimates.
pub(crate) fn within(v: &Validation, accuracy: RelAccuracy) -> bool {
    let a = accuracy.get();
    v.volume.is_none_or(|x| v.volume_error <= a * x.abs()) && v.area_error <= a * v.area.abs()
}

fn s(text: &str) -> Param {
    Param::Str(text.to_owned())
}

fn r(id: u64) -> Param {
    Param::Ref(id)
}

/// The millimetre to the power `exponent`, as the `kind` (`VOLUME_UNIT`, `AREA_UNIT`) it is,
/// shared.
pub(crate) fn derived(w: &mut Writer, kind: &str, exponent: f64) -> Result<u64, P21Error> {
    let mm = super::millimetre(w)?;
    let element = w.add(Instance::simple(
        "DERIVED_UNIT_ELEMENT",
        vec![r(mm), Param::Real(exponent)],
    ))?;
    let mut records = vec![
        Record::new("DERIVED_UNIT", vec![Param::List(vec![r(element)])]),
        Record::new(kind, vec![]),
    ];
    records.sort_by(|a, b| a.name.cmp(&b.name));
    w.add(Instance::complex(records))
}

/// A property to write.
struct Property<'a> {
    /// The name of the property's family ([`GEOMETRIC`]).
    family: &'a str,
    /// What it is of: a shape, or an assembly's definition (entity id).
    of: u64,
    /// The property's description.
    description: &'a str,
    /// Its representation's name.
    name: &'a str,
    /// The items that state it (entity ids).
    items: &'a [u64],
    /// The context of its units (entity id).
    ctx: u64,
}

/// Writes `p` and its representation.
fn property(w: &mut Writer, p: &Property<'_>) -> Result<(), P21Error> {
    let rep = w.add_distinct(Instance::simple(
        "REPRESENTATION",
        vec![
            s(p.name),
            Param::List(p.items.iter().map(|i| r(*i)).collect()),
            r(p.ctx),
        ],
    ))?;
    let pd = w.add_distinct(Instance::simple(
        "PROPERTY_DEFINITION",
        vec![s(p.family), s(p.description), r(p.of)],
    ))?;
    w.add_distinct(Instance::simple(
        "PROPERTY_DEFINITION_REPRESENTATION",
        vec![r(pd), r(rep)],
    ))
    .map(|_| ())
}

/// The point named `name` at `c`.
fn point(w: &mut Writer, name: &str, c: [f64; 3]) -> Result<u64, P21Error> {
    w.add_distinct(Instance::simple(
        "CARTESIAN_POINT",
        vec![
            s(name),
            Param::List(c.iter().map(|x| Param::Real(*x)).collect()),
        ],
    ))
}

/// Writes the geometric property `description` of `of`, whose representation `name` has `item`.
fn value_of(
    w: &mut Writer,
    of: u64,
    description: &str,
    name: &str,
    item: u64,
    ctx: u64,
) -> Result<(), P21Error> {
    let p = Property {
        family: GEOMETRIC,
        of,
        description,
        name,
        items: &[item],
        ctx,
    };
    property(w, &p)
}

/// The item that states an area (mm²), of sheets or of solids.
fn area_item(w: &mut Writer, sheets: bool, area: f64) -> Result<u64, P21Error> {
    let name = if sheets {
        "independent surface area measure"
    } else {
        "surface area measure"
    };
    measure_item(w, name, area)
}

/// The item named `name` that states an area (mm²).
fn measure_item(w: &mut Writer, name: &str, area: f64) -> Result<u64, P21Error> {
    let unit = derived(w, "AREA_UNIT", 2.0)?;
    w.add_distinct(Instance::simple(
        "MEASURE_REPRESENTATION_ITEM",
        vec![
            s(name),
            Param::typed("AREA_MEASURE", Param::Real(area)),
            r(unit),
        ],
    ))
}

/// Writes `v` of the part `name` on its `PRODUCT_DEFINITION_SHAPE` `pds`, in the context `ctx`.
pub(crate) fn write(
    w: &mut Writer,
    v: &Validation,
    name: &str,
    pds: u64,
    ctx: u64,
) -> Result<(), P21Error> {
    state(w, v, name, pds, ctx)?;
    if let Some([low, high]) = v.bounding_box {
        let low = point(w, BOX_CORNER, low)?;
        let high = point(w, BOX_CORNER, high)?;
        let p = Property {
            family: GEOMETRIC,
            of: pds,
            description: &format!("bounding box of {name}"),
            name: "bounding box",
            items: &[low, high],
            ctx,
        };
        property(w, &p)?;
    }
    Ok(())
}

/// Writes the totals of `v` on `of`, the shape of a part or some of it, `name` in words.
fn state(w: &mut Writer, v: &Validation, name: &str, of: u64, ctx: u64) -> Result<(), P21Error> {
    let state = |w: &mut Writer, what: &str, rep_name: &str, item: u64| {
        value_of(w, of, &format!("{what} of {name}"), rep_name, item, ctx)
    };
    if let Some(volume) = v.volume {
        let unit = derived(w, "VOLUME_UNIT", 3.0)?;
        let item = w.add_distinct(Instance::simple(
            "MEASURE_REPRESENTATION_ITEM",
            vec![
                s("volume measure"),
                Param::typed("VOLUME_MEASURE", Param::Real(volume)),
                r(unit),
            ],
        ))?;
        state(w, "volume", "volume", item)?;
    }
    if v.volume.is_some() || v.sheet_area.is_none() {
        let solids = v.area - v.sheet_area.unwrap_or(0.0);
        let item = area_item(w, false, solids)?;
        state(w, "area", "surface area", item)?;
    }
    if let Some(c) = v.centroid {
        let item = point(w, "centre point", c)?;
        state(w, "centroid", "centroid", item)?;
    }
    if let Some(sheets) = v.sheet_area {
        let item = area_item(w, true, sheets)?;
        state(w, "sheet area", "independent surface area", item)?;
    }
    if let Some(c) = v.sheet_centroid {
        let item = point(w, "surface centre point", c)?;
        state(w, "sheet centroid", SHEET_CENTROID, item)?;
    }
    Ok(())
}

/// The name of each corner of a bounding box.
const BOX_CORNER: &str = "bounding box corner point";

/// The name of the representation of a sheet's centroid.
const SHEET_CENTROID: &str = "independent surface centroid";

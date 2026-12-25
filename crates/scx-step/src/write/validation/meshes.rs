// Written for solidcorex. Apache-2.0.
//! The validation properties of a part's meshes (the CAx-IF practice for 3D tessellated geometry
//! 1.1, section 8): how many triangles they have, the area and its centre, and the box about
//! them, on the part's `PRODUCT_DEFINITION_SHAPE`. Section 8.4 wants them there of every file
//! that has any. Those of each mesh by itself are on a `SHAPE_ASPECT` that names it, where the
//! caller asks for them ([`ItemValidation::meshes`](super::items::ItemValidation::meshes)).
//! [`crate::validation::compare`] reads them back.

use scx_p21::exchange::{Instance, Param};
use scx_p21::{P21Error, Writer};

use super::items::aspect;
use super::{BOX_CORNER, Property, measure_item, point, property, s};
use crate::validation::{Kind, Sizes, TESSELLATED, corners};
use crate::write::mesh::Mesh;

/// The validation properties a part's meshes have together, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MeshValidation {
    /// The part (its index in the list written).
    pub part: usize,
    /// How many triangles they have, those with no area among them.
    pub facets: u64,
    /// The area of the triangles, mm^2.
    pub area: f64,
    /// The centroid of that area; `None` when there is none.
    pub centroid: Option<[f64; 3]>,
    /// The box about the triangles, by its least and its greatest corner.
    pub bounding_box: Option<[[f64; 3]; 2]>,
}

impl MeshValidation {
    fn of(part: usize, sizes: &Sizes) -> Self {
        Self {
            part,
            facets: sizes.facets,
            area: sizes.area,
            centroid: sizes.centre(),
            bounding_box: sizes.shown().map(corners),
        }
    }
}

/// The meshes of a part as they were written.
pub(crate) struct Meshes<'a> {
    pub part: usize,
    /// The part's name.
    pub name: &'a str,
    /// Those of the whole file.
    pub all: &'a [Mesh],
    /// The solid or shell of each of the part's, by its index in `all`.
    pub items: &'a [(usize, u64)],
    /// The representation that lists them.
    pub rep: Option<u64>,
    /// Whether each has properties of its own.
    pub each: bool,
    /// The part's `PRODUCT_DEFINITION_SHAPE`.
    pub pds: u64,
    /// The context of its units.
    pub ctx: u64,
}

impl Meshes<'_> {
    /// Writes their properties; `None` for a part with no mesh.
    pub(crate) fn write(&self, w: &mut Writer) -> Result<Option<MeshValidation>, P21Error> {
        let mut sum = Sizes::NONE;
        for &(k, item) in self.items {
            let Some(m) = self.all.get(k) else {
                continue;
            };
            let triangles = m.faces.iter().flat_map(|f| &f.triangles);
            let one = Sizes::of_triangles(&m.positions, triangles);
            sum = sum.and(&one);
            if self.each {
                let of = format!("mesh #{item}");
                let aspect = aspect(w, &of, self.pds, self.rep, &[item])?;
                self.state(w, &MeshValidation::of(self.part, &one), &of, aspect)?;
            }
        }
        if self.items.is_empty() {
            return Ok(None);
        }
        let v = MeshValidation::of(self.part, &sum);
        self.state(w, &v, self.name, self.pds)?;
        // The box is of the part alone (section 8.4's table 1 has none of an item).
        if let Some([low, high]) = v.bounding_box {
            let low = point(w, BOX_CORNER, low)?;
            let high = point(w, BOX_CORNER, high)?;
            let what = format!("bounding box of {}", self.name);
            self.property(w, self.pds, &what, "bounding box", &[low, high])?;
        }
        Ok(Some(v))
    }

    /// Writes the number, the area and the centre of `v` on `of`, `name` in words.
    fn state(
        &self,
        w: &mut Writer,
        v: &MeshValidation,
        name: &str,
        of: u64,
    ) -> Result<(), P21Error> {
        let facets = Kind::Facets.item();
        #[allow(clippy::cast_precision_loss)] // far fewer than 2^53: the writer's limit
        let count = Param::Real(v.facets as f64);
        // An integer item's value is a real number in the file (section 8.4.1.1).
        let item = w.add_distinct(Instance::simple(
            "INTEGER_REPRESENTATION_ITEM",
            vec![s(facets), count],
        ))?;
        self.property(w, of, &format!("{facets} of {name}"), facets, &[item])?;
        let area = Kind::MeshArea.item();
        let item = measure_item(w, area, v.area)?;
        self.property(w, of, &format!("{area} of {name}"), "surface area", &[item])?;
        if let Some(c) = v.centroid {
            let item = point(w, Kind::MeshCentre.item(), c)?;
            self.property(w, of, &format!("centroid of {name}"), "centroid", &[item])?;
        }
        Ok(())
    }

    /// Writes one property of `of`, whose representation `name` has `items`.
    fn property(
        &self,
        w: &mut Writer,
        of: u64,
        description: &str,
        name: &str,
        items: &[u64],
    ) -> Result<(), P21Error> {
        let p = Property {
            family: TESSELLATED,
            of,
            description,
            name,
            items,
            ctx: self.ctx,
        };
        property(w, &p)
    }
}

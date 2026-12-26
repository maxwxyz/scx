// Written for solidcorex (scx#561). Apache-2.0.
//! The records that the import used, as the items the caller knows ([`Anchor`]).

use std::collections::BTreeMap;

use scx_p21::{Exchange, Instance, Param};

use super::{Anchor, PartRecord, UseRecord};
use crate::pmi::{self, FileItem};
use crate::read::Whole;

/// The kinds that only list others and that the import reads itself: the styled items, a layer,
/// what is hidden, and the representation of a drawing's models. A net has none of them, or all
/// they list would be one net.
const LISTS: [&str; 5] = [
    "INVISIBILITY",
    "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
    "MECHANICAL_DESIGN_PRESENTATION_REPRESENTATION_WITH_DRAUGHTING",
    "MECHANICAL_DESIGN_SHADED_PRESENTATION_REPRESENTATION",
    "PRESENTATION_LAYER_ASSIGNMENT",
];

/// The item of a body that the record `#id` of it is, where the caller knows it by that id.
pub(super) fn item(e: &Instance, id: u64) -> Option<FileItem> {
    Some(if e.has("ADVANCED_FACE") || e.has("FACE_SURFACE") {
        FileItem::Face(id)
    } else if e.has("EDGE_CURVE") {
        FileItem::Edge(id)
    } else if e.has("VERTEX_POINT") {
        FileItem::Vertex(id)
    } else {
        return None;
    })
}

/// The records of `ex` that the caller knows an item by, but for the faces, edges and vertices of
/// the bodies ([`item`]).
pub(super) fn of(ex: &Exchange, whole: &Whole) -> BTreeMap<u64, Anchor> {
    let mut out = BTreeMap::new();
    let mut put = |id: u64, anchor: Anchor| {
        out.entry(id).or_insert(anchor);
    };
    let read = &whole.read;
    for body in read.bodies.iter().chain(&read.layers) {
        put(body.entity, Anchor::Body(body.entity));
    }
    for mesh in &read.meshes {
        put(mesh.entity, Anchor::Mesh(mesh.entity));
    }
    for part in &read.products.parts {
        for file in &part.external_files {
            put(file.document, Anchor::File(file.document));
        }
    }
    let ps = &whole.structure;
    let representation = |r: &usize| ps.representations.get(*r).map(|r| r.entity);
    for d in &ps.definitions {
        let definition = d.entity;
        let mut put = |id: Option<u64>, record: PartRecord| {
            if let Some(id) = id {
                put(id, Anchor::Part { definition, record });
            }
        };
        let product = d.product.and_then(|p| ps.products.get(p));
        put(Some(definition), PartRecord::Definition);
        put(d.formation, PartRecord::Version);
        put(product.map(|p| p.entity), PartRecord::Product);
        for shape in &d.shapes {
            put(representation(shape), PartRecord::Representation);
        }
    }
    for shape in &read.products.shapes {
        if let Some(part) = read.products.parts.get(shape.part) {
            let (definition, record) = (part.definition, PartRecord::Representation);
            put(shape.representation, Anchor::Part { definition, record });
        }
    }
    for o in &ps.occurrences {
        let usage = o.entity;
        let mut put = |id, record| put(id, Anchor::Occurrence { usage, record });
        put(usage, UseRecord::Usage);
        for link in o.placements.iter().filter_map(|l| ps.links.get(*l)) {
            put(link.entity, UseRecord::Placement);
        }
    }
    for (id, e) in ex.instances() {
        let shape_of = e.record("PRODUCT_DEFINITION_SHAPE").and_then(|p| p.get(2));
        let shape_of = shape_of.and_then(Param::as_ref_id);
        match shape_of.and_then(|of| out.get(&of)) {
            Some(&Anchor::Part { definition, .. }) => {
                let record = PartRecord::Shape;
                out.entry(id).or_insert(Anchor::Part { definition, record });
            }
            Some(&Anchor::Occurrence { usage, .. }) => {
                let record = UseRecord::Shape;
                out.entry(id)
                    .or_insert(Anchor::Occurrence { usage, record });
            }
            _ if LISTS.iter().any(|k| e.has(k)) => {
                out.entry(id).or_insert(Anchor::List);
            }
            _ => {}
        }
    }
    for part in pmi::read(ex).parts {
        let shape = part.shape;
        for (id, (record, entity)) in part.ids.entities() {
            let anchor = Anchor::Pmi {
                shape,
                record,
                entity,
            };
            out.entry(id).or_insert(anchor);
        }
    }
    out
}

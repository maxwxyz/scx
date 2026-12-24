// Written for solidcorex. Apache-2.0.
//! The tessellated items a file's representations list, found before any geometry is read
//! ([`ListedMesh`]), and each read with its name, look and layers ([`ImportedMesh`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_brep::Document;
use scx_num::budget::Stop;
use scx_p21::product::representation_params;
use scx_p21::units::UnitsFault;
use scx_p21::{Exchange, Instance, Param};

use super::facets::Reader;
use super::soup::TessellatedMesh;
use super::{MAX_TRIANGLES, TessellatedError, is_item, kind_name, length};
use crate::ReadOptions;
use crate::presentation::{Presentation, Style, presentation};

/// What kind of tessellated item a mesh is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeshKind {
    /// `TESSELLATED_SOLID`.
    Solid,
    /// `TESSELLATED_SHELL`.
    Shell,
    /// `TRIANGULATED_FACE` or `COMPLEX_TRIANGULATED_FACE`, listed on its own.
    Face,
    /// `TRIANGULATED_SURFACE_SET`.
    SurfaceSet,
    /// A tessellated item this crate does not read: its entity type.
    Other(String),
}

impl MeshKind {
    /// The kind of instance `e`, a tessellated item.
    pub(super) fn of(e: &Instance) -> Self {
        let is = |name| e.record(name).is_some();
        if is("TESSELLATED_SOLID") {
            Self::Solid
        } else if is("TESSELLATED_SHELL") {
            Self::Shell
        } else if is("TRIANGULATED_FACE") || is("COMPLEX_TRIANGULATED_FACE") {
            Self::Face
        } else if is("TRIANGULATED_SURFACE_SET") {
            Self::SurfaceSet
        } else {
            Self::Other(kind_name(e))
        }
    }
}

/// A tessellated item a representation lists, not read yet
/// ([`Imported::meshes`](crate::Imported::meshes)).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ListedMesh {
    /// The item.
    pub entity: u64,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: MeshKind,
    /// The first representation (entity id, in id order) that lists it.
    pub representation: u64,
    /// That representation's context (entity id), if it gives one.
    pub context: Option<u64>,
    /// Millimetres per length unit of that context, as [`ReadOptions::assume_units`] where it
    /// names none. A mesh has no angles, so the angle unit is not asked for.
    pub mm: Result<f64, UnitsFault>,
}

/// A mesh of the file, read ([`Import::meshes`](crate::Import::meshes)).
///
/// A mesh is not a [`Brep`](scx_brep::Brep) and is not among the bodies: where the file gives
/// a part's shape both exactly and as a mesh, the one is in
/// [`Import::built`](crate::Import::built) and the other here, and
/// [`ImportedMesh::link`] ties them. The product tree places it
/// ([`ProductTree::meshes`](crate::ProductTree::meshes)).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImportedMesh {
    /// The tessellated item.
    pub entity: u64,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: MeshKind,
    /// The representation it is read in ([`ListedMesh::representation`]).
    pub representation: u64,
    /// The exact body, shell, face or surface it stands for (a solid's or face's
    /// `geometric_link`, a shell's `topological_link`), where the file gives one.
    pub link: Option<u64>,
    /// Its look, or that of what it stands for. A face with a look of its own
    /// ([`TessellatedFace::style`](super::TessellatedFace::style)) goes before it.
    pub style: Option<Arc<Style>>,
    /// The names of the layers it is assigned to, in the order of the layers' entity ids.
    pub layers: Vec<Arc<str>>,
    /// Whether the file marks it invisible.
    pub invisible: bool,
    /// Its triangles, or why it has none.
    pub mesh: Result<TessellatedMesh, TessellatedError>,
}

/// The name of an instance that is a representation item.
pub(super) fn name_of(e: &Instance) -> &str {
    let params = if e.is_complex() {
        e.record("REPRESENTATION_ITEM").unwrap_or_default()
    } else {
        e.params()
    };
    params.first().and_then(Param::as_str).unwrap_or_default()
}

/// The exact geometry an item stands for.
fn link_of(e: &Instance, kind: &MeshKind) -> Option<u64> {
    let at = match kind {
        MeshKind::Solid | MeshKind::Shell => 2,
        MeshKind::Face => 4,
        MeshKind::SurfaceSet | MeshKind::Other(_) => return None,
    };
    if e.is_complex() {
        return None;
    }
    e.params().get(at)?.as_ref_id()
}

/// The items and context of an instance that is a representation of a shape: any but a
/// `DRAUGHTING_MODEL`, whose items are drawn annotations.
fn shape_representation(e: &Instance) -> Option<(&[Param], Option<u64>)> {
    let p = representation_params(e)?;
    if e.record("DRAUGHTING_MODEL").is_some() {
        return None;
    }
    Some((p.get(1)?.as_list()?, p.get(2).and_then(Param::as_ref_id)))
}

/// What a shell or solid lists; nothing of any other item.
fn faces_of(e: &Instance) -> &[Param] {
    let holds = matches!(MeshKind::of(e), MeshKind::Solid | MeshKind::Shell) && !e.is_complex();
    let listed = holds.then(|| e.params().get(1)?.as_list()).flatten();
    listed.unwrap_or_default()
}

/// A representation of a shape.
struct Representation<'a> {
    id: u64,
    context: Option<u64>,
    /// The tessellated items it lists.
    items: Vec<(u64, &'a Instance)>,
}

/// The file's representations of shapes, in id order.
fn representations(ex: &Exchange) -> Vec<Representation<'_>> {
    let all = ex.in_id_order();
    let read = |(id, e)| {
        let (listed, context) = shape_representation(e)?;
        let ids = listed.iter().filter_map(Param::as_ref_id);
        let items = ids.filter_map(|item| Some((item, ex.get(item).filter(|e| is_item(e))?)));
        Some(Representation {
            id,
            context,
            items: items.collect(),
        })
    };
    all.iter().filter_map(read).collect()
}

/// Every tessellated item the file's representations of shapes list: item -> the first
/// representation (by id) that lists it, and its context.
pub(super) fn items(ex: &Exchange) -> BTreeMap<u64, (u64, Option<u64>)> {
    let mut all = BTreeMap::new();
    for r in representations(ex) {
        for (item, _) in r.items {
            all.entry(item).or_insert((r.id, r.context));
        }
    }
    all
}

/// The meshes of the file, by entity id: every tessellated item a representation lists but
/// the drawn annotations, and the faces that a shell or solid beside them has already. A face
/// another representation lists alone is a mesh of its own, in each that lists it.
pub(crate) fn listed(ex: &Exchange, opts: &ReadOptions) -> Vec<ListedMesh> {
    let representations = representations(ex);
    let items: BTreeMap<u64, &Instance> = representations
        .iter()
        .flat_map(|r| r.items.iter().copied())
        .collect();
    // The solids and shells that have a listed face, each looked into once.
    let mut holders: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (&holder, e) in &items {
        for face in faces_of(e).iter().filter_map(Param::as_ref_id) {
            if face != holder && items.contains_key(&face) {
                let of = holders.entry(face).or_default();
                if of.last() != Some(&holder) {
                    of.push(holder);
                }
            }
        }
    }
    let mut all = BTreeMap::new();
    // Many solids can have one face and many representations list it, so looking for the ones
    // beside it has a limit. Past it, a face beside any solid or shell counts as had by it.
    let mut left = MAX_TRIANGLES;
    for r in representations {
        let beside: BTreeSet<u64> = r
            .items
            .iter()
            .filter(|(_, e)| !faces_of(e).is_empty())
            .map(|(item, _)| *item)
            .collect();
        for (item, _) in r.items {
            let of = holders.get(&item).filter(|_| !beside.is_empty());
            let had = of.is_some_and(|of| {
                if of.len() > left {
                    return true;
                }
                left -= of.len();
                of.iter().any(|holder| beside.contains(holder))
            });
            if !had {
                all.entry(item).or_insert((r.id, r.context));
            }
        }
    }
    all.into_iter()
        .filter_map(|(entity, (representation, context))| {
            let e = ex.get(entity)?;
            let drawn = e.records().iter().any(|r| {
                matches!(
                    r.name.as_str(),
                    "TESSELLATED_ANNOTATION_OCCURRENCE" | "STYLED_TESSELLATED_ITEM_WITH_COLOURS"
                )
            });
            (!drawn).then(|| ListedMesh {
                entity,
                name: name_of(e).to_owned(),
                kind: MeshKind::of(e),
                representation,
                context,
                mm: length(ex, context, opts),
            })
        })
        .collect()
}

/// Reads each of `listed` ([`Imported::meshes`](crate::Imported::meshes)) in millimetres
/// within `doc`, with its look and layers, in the same order. The limits of a read
/// ([`MAX_VERTICES`](super::MAX_VERTICES), [`MAX_TRIANGLES`]) are for all
/// of them together. One that does not read says why and the rest are read, until `stop` is
/// set: every one after that is [`TessellatedError::Cancelled`].
#[must_use]
pub fn read(
    ex: &Exchange,
    listed: &[ListedMesh],
    doc: &Document,
    stop: &Stop,
) -> Vec<ImportedMesh> {
    if listed.is_empty() {
        return Vec::new();
    }
    let Presentation {
        styles,
        layers,
        invisible,
    } = presentation(ex);
    let mut on: BTreeMap<u64, Vec<Arc<str>>> =
        listed.iter().map(|m| (m.entity, Vec::new())).collect();
    for layer in layers {
        let name: Arc<str> = layer.name.into();
        for item in layer.items {
            if let Some(names) = on.get_mut(&item)
                && names.last().is_none_or(|last| !Arc::ptr_eq(last, &name))
            {
                names.push(Arc::clone(&name));
            }
        }
    }
    let styles = styles.into_iter().map(|(id, s)| (id, Arc::new(s)));
    let mut reader = Reader::new(ex, styles.collect());
    listed
        .iter()
        .map(|m| {
            let link = ex.get(m.entity).and_then(|e| link_of(e, &m.kind));
            let mesh = if stop.is_set() {
                Err(TessellatedError::Cancelled { entity: m.entity })
            } else {
                m.mm.map_err(|fault| TessellatedError::Units {
                    representation: m.representation,
                    fault,
                })
                .and_then(|mm| reader.read(m.entity, mm))
                .map(|mesh| mesh.found_closed(*doc))
            };
            ImportedMesh {
                entity: m.entity,
                name: m.name.clone(),
                kind: m.kind.clone(),
                representation: m.representation,
                link,
                style: reader.style(&[Some(m.entity), link]),
                layers: on.remove(&m.entity).unwrap_or_default(),
                invisible: invisible.contains(&m.entity),
                mesh,
            }
        })
        .collect()
}

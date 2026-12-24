// Written for solidcorex. Apache-2.0.
//! The read of the saved views: one pass that gathers the models, then each model's cameras.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::exchange::{Exchange, Instance, Param};
use scx_p21::part42::read::Reader as P42;
use scx_p21::product::representation_params;

use super::camera::camera;
use super::section::{MAX_SECTION_PARTS, section};
use super::{Model, Override, Skip, Skipped, View, Views};
use crate::ReadOptions;
use crate::callouts::{self, Readers, name, refs};

/// The saved views of `ex` with the callouts `drawn` ([`crate::callouts::read`] of the same
/// file); `opts` gives the units a representation leaves out. What is not read is listed in
/// [`Views::skipped`].
#[must_use]
pub fn read(ex: &Exchange, opts: &ReadOptions, drawn: &callouts::Read) -> Views {
    let g = Graph::new(ex);
    let mut out = Views::default();
    if g.models.is_empty() {
        return out;
    }
    let invisible = crate::presentation::presentation(ex).invisible;
    let mut callouts: BTreeMap<u64, Vec<&callouts::Callout>> = BTreeMap::new();
    for c in &drawn.callouts {
        for m in &c.models {
            callouts.entry(*m).or_default().push(c);
        }
    }
    let mut readers = Readers::new(ex, opts);
    let mut left = MAX_SECTION_PARTS;
    for &model in &g.models {
        let p = ex
            .get(model)
            .and_then(representation_params)
            .unwrap_or_default();
        let context = p.get(2).and_then(Param::as_ref_id);
        let shown = callouts.remove(&model).unwrap_or_default();
        let mut representations = BTreeSet::new();
        let mut overrides = Vec::new();
        let mut cameras = Vec::new();
        let mut seen = BTreeSet::new();
        for item in refs(p.get(1)).filter(|i| seen.insert(*i)) {
            let Some(e) = ex.get(item) else { continue };
            if e.records()
                .iter()
                .any(|r| r.name.starts_with("CAMERA_MODEL"))
            {
                cameras.push((item, e));
            } else if e.name() == "CONTEXT_DEPENDENT_OVER_RIDING_STYLED_ITEM" {
                overrides.extend(over_ride(ex, item, e, &invisible));
            } else if let Some(rep) = mapped(ex, e) {
                representations.insert(rep);
            }
        }
        let shape = representations
            .iter()
            .find_map(|r| g.shape_of(*r))
            .or_else(|| shown.iter().find_map(|c| c.shape))
            .or_else(|| g.only_shape(context?));
        out.models.push(Model {
            entity: model,
            name: p.first().and_then(Param::as_str).unwrap_or("").to_owned(),
            shape,
            global: cameras.is_empty() && g.collects.contains(&model),
            callouts: shown.iter().map(|c| c.entity).collect(),
            representations: representations.into_iter().collect(),
            overrides,
        });
        if cameras.is_empty() {
            continue;
        }
        let p42 = match readers.get(context) {
            Ok(p42) => p42,
            Err(fault) => {
                out.skipped.push(Skipped {
                    entity: model,
                    why: Skip::Units(fault),
                });
                continue;
            }
        };
        for (id, e) in cameras {
            match view(ex, p42, id, e, &mut left, &mut out.skipped) {
                Ok((at, section)) => {
                    let named = g.named.get(&(id, model));
                    let own = named.map_or("", |n| n.name.as_str());
                    out.views.push(View {
                        entity: named.map(|n| n.entity),
                        camera: id,
                        model,
                        name: if own.is_empty() {
                            name(e)
                        } else {
                            own.to_owned()
                        },
                        default: named.is_some_and(|n| n.default),
                        at,
                        section,
                    });
                }
                Err(why) => out.skipped.push(Skipped { entity: id, why }),
            }
        }
    }
    out
}

/// The camera `id` and its section.
fn view(
    ex: &Exchange,
    p42: &P42<'_>,
    id: u64,
    e: &Instance,
    left: &mut usize,
    skipped: &mut Vec<Skipped>,
) -> Result<(super::Camera, Option<super::Section>), Skip> {
    // Name, view reference system, view volume, then what a subtype adds.
    if e.is_complex() || !e.name().starts_with("CAMERA_MODEL_D3") {
        return Err(Skip::Kind(e.name().to_owned()));
    }
    let p = e.params();
    let at = |k: usize| p.get(k).and_then(Param::as_ref_id).ok_or(Skip::Camera);
    let camera = camera(ex, p42, at(1)?, at(2)?)?;
    let cut = if e.name() == "CAMERA_MODEL_D3_MULTI_CLIPPING" {
        section(ex, p42, p.get(3), left)
            .map_err(|why| skipped.push(Skipped { entity: id, why }))
            .ok()
    } else {
        None
    };
    Ok((camera, cut))
}

/// The representation a `MAPPED_ITEM`, or the styled item of one, shows.
fn mapped(ex: &Exchange, e: &Instance) -> Option<u64> {
    let e = match e.name() {
        "STYLED_ITEM" | "OVER_RIDING_STYLED_ITEM" => ex.get(e.params().get(2)?.as_ref_id()?)?,
        _ => e,
    };
    if e.name() != "MAPPED_ITEM" {
        return None;
    }
    let map = ex.get(e.params().get(1)?.as_ref_id()?)?;
    (map.name() == "REPRESENTATION_MAP")
        .then(|| map.params().get(1)?.as_ref_id())
        .flatten()
}

fn over_ride(ex: &Exchange, id: u64, e: &Instance, invisible: &BTreeSet<u64>) -> Option<Override> {
    // Name, styles, item, the style it overrides, and the context.
    let p = e.params();
    Some(Override {
        entity: id,
        item: p.get(2)?.as_ref_id()?,
        path: refs(p.get(4)).collect(),
        hidden: invisible.contains(&id) || no_style(ex, p.get(1)),
    })
}

/// Whether every style of a style list is a `NULL_STYLE`, and there is one.
fn no_style(ex: &Exchange, styles: Option<&Param>) -> bool {
    let mut each = refs(styles)
        .filter_map(|s| ex.get(s))
        .flat_map(|s| s.params().first().and_then(Param::as_list).unwrap_or(&[]))
        .peekable();
    each.peek().is_some()
        && each.all(|s| matches!(s, Param::Typed { name, .. } if name == "NULL_STYLE"))
}

/// A `MODEL_GEOMETRIC_VIEW`.
struct Named {
    entity: u64,
    name: String,
    default: bool,
}

/// What refers to what, gathered in one pass.
#[derive(Default)]
struct Graph {
    models: Vec<u64>,
    /// The `MODEL_GEOMETRIC_VIEW` of each camera and model.
    named: BTreeMap<(u64, u64), Named>,
    /// The models a view's model is related to, or an association names.
    collects: BTreeSet<u64>,
    /// The part each representation is the shape of.
    parts: BTreeMap<u64, u64>,
    /// The parts of each context.
    contexts: BTreeMap<u64, BTreeSet<u64>>,
    /// The representations plainly related to each.
    related: BTreeMap<u64, Vec<u64>>,
}

impl Graph {
    fn new(ex: &Exchange) -> Self {
        let mut g = Self::default();
        for (id, e) in ex.instances() {
            let p = e.params();
            let at = |k: usize| p.get(k).and_then(Param::as_ref_id);
            if e.has("DRAUGHTING_MODEL") {
                g.models.push(id);
                continue;
            }
            match e.name() {
                "MODEL_GEOMETRIC_VIEW" | "DEFAULT_MODEL_GEOMETRIC_VIEW" => {
                    if let (Some(camera), Some(model)) = (at(2), at(3)) {
                        g.named.entry((camera, model)).or_insert_with(|| Named {
                            entity: id,
                            name: p.first().and_then(Param::as_str).unwrap_or("").to_owned(),
                            default: e.name().starts_with("DEFAULT"),
                        });
                    }
                }
                "MECHANICAL_DESIGN_AND_DRAUGHTING_RELATIONSHIP" => g.collects.extend(at(3)),
                "DRAUGHTING_MODEL_ITEM_ASSOCIATION"
                | "DRAUGHTING_MODEL_ITEM_ASSOCIATION_WITH_PLACEHOLDER" => {
                    g.collects.extend(at(3));
                }
                "SHAPE_REPRESENTATION_RELATIONSHIP" => {
                    if let (Some(a), Some(b)) = (at(2), at(3)) {
                        g.related.entry(a).or_default().push(b);
                        g.related.entry(b).or_default().push(a);
                    }
                }
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    let part = at(0).filter(|s| callouts::is_part(ex, *s));
                    let (Some(part), Some(rep)) = (part, at(1)) else {
                        continue;
                    };
                    g.parts.entry(rep).or_insert(part);
                    let context = ex
                        .get(rep)
                        .and_then(representation_params)
                        .and_then(|r| r.get(2))
                        .and_then(Param::as_ref_id);
                    if let Some(context) = context {
                        g.contexts.entry(context).or_default().insert(part);
                    }
                }
                _ => {}
            }
        }
        g
    }

    /// The part `rep` is the shape of, itself or through a plain relationship.
    fn shape_of(&self, rep: u64) -> Option<u64> {
        self.parts.get(&rep).copied().or_else(|| {
            self.related
                .get(&rep)?
                .iter()
                .find_map(|r| self.parts.get(r).copied())
        })
    }

    fn only_shape(&self, context: u64) -> Option<u64> {
        let parts = self.contexts.get(&context)?;
        parts.first().copied().filter(|_| parts.len() == 1)
    }
}

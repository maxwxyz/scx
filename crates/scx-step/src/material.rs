// Written for solidcorex (row PF4945). Ports the pin's `solidcore_step::material` (#25702).
//! The physical materials a STEP file states for its parts (the CAx-IF recommended practices for
//! material identification and density, "material as property", their section 4): a material's
//! name and its density, which the writing system adds so that a reader can weigh what it built.
//! [`read`] takes them from the parsed [`Exchange`], the density in grams per cubic centimetre;
//! [`crate::write`] writes them ([`crate::write::Material`]).
//!
//! A material is stated by `PROPERTY_DEFINITION`s named `material property`, each with a
//! `PROPERTY_DEFINITION_REPRESENTATION` that gives a representation of its values:
//! - a `DESCRIPTIVE_REPRESENTATION_ITEM`, whose description is the material's name and whose name
//!   is its id (the name is the id when the description is empty);
//! - a `MEASURE_REPRESENTATION_ITEM` whose unit is a `DERIVED_UNIT` of a mass unit to the power 1
//!   and length units to the powers -3 in all: the density, in that unit.
//!
//! The name and the density usually come in two properties of the same definition. A property is
//! of a part: its `PRODUCT_DEFINITION` or that definition's `PRODUCT_DEFINITION_SHAPE`; or of some
//! of its solids: a `SHAPE_ASPECT` whose own shape (a `PROPERTY_DEFINITION` of the aspect) a
//! `SHAPE_DEFINITION_REPRESENTATION` gives as a representation of those solids. One of an
//! occurrence, its `NEXT_ASSEMBLY_USAGE_OCCURRENCE` or that one's `PRODUCT_DEFINITION_SHAPE`, says
//! nothing of the part, so [`read`] leaves it out and [`occurrences`] gives it.
//!
//! A material may also be a product of its own ([`products`]), which the part is made from: a
//! `MAKE_FROM_USAGE_OPTION` from the part's `PRODUCT_DEFINITION` to the material's (the PDM schema
//! usage guide 4.3, section 4.5.3; the CAx-IF recommended practices for composite materials 4.4,
//! section 3.1.3). It is given as the part's material, under the name its own properties state or
//! else the product's; what a property states of the part itself goes before it.
//!
//! A density in a unit whose size is not stated is not read. Nothing here fails: what is not a
//! material the reader can read is not one.

use std::collections::{BTreeMap, BTreeSet};

use scx_num::fmath;
use scx_p21::exchange::{Exchange, InIdOrder, Instance, Param};
use scx_p21::product::representation_params;
use scx_p21::units;

/// The name every material property carries.
pub(crate) const NAME: &str = "material property";

/// The most elements of a unit [`is_given`] takes for a density's: a density has a mass and one
/// to three lengths.
const MAX_ELEMENTS: usize = 8;

/// The categories of a product that is a material: the PDM schema usage guide's, and the stock
/// materials of the composite materials practice (its section 3.1.3.1), with a space for `_`.
const CATEGORIES: [&str; 8] = [
    "raw material",
    "isotropic material",
    "anisotropic material",
    "filament assembly",
    "discontinuous fiber assembly",
    "braided assembly",
    "woven assembly",
    "stock core",
];

/// What a material property is about.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// A part: its `PRODUCT_DEFINITION` (entity id), every body of it.
    Definition(u64),
    /// Some of a part's solids: the `PRODUCT_DEFINITION` whose shape the `SHAPE_ASPECT` is of
    /// (`None` when it is not of a part's shape), and the items (entity ids) the aspect's
    /// representations list. The material is theirs where that part holds them, not where
    /// another part shares them.
    Items {
        /// The part whose shape the aspect is of.
        definition: Option<u64>,
        /// The items the aspect's shape lists.
        items: Vec<u64>,
    },
}

/// A material a file states, by what it is about.
#[derive(Clone, Debug, PartialEq)]
pub struct Stated {
    /// What it is about.
    pub target: Target,
    /// The material's name; `None` when the file gives only a density.
    pub name: Option<String>,
    /// Its density in grams per cubic centimetre; `None` when the file gives only a name.
    pub density: Option<f64>,
}

/// A material one occurrence of a part has, and no other.
#[derive(Clone, Debug, PartialEq)]
pub struct OnOccurrence {
    /// Its `NEXT_ASSEMBLY_USAGE_OCCURRENCE` (entity id), as [`Use::entity`](crate::Use::entity).
    pub occurrence: u64,
    /// The material's name; `None` when the file gives only a density.
    pub name: Option<String>,
    /// Its density in grams per cubic centimetre; `None` when the file gives only a name.
    pub density: Option<f64>,
}

/// Every material the file states, one per target, in the order of the first
/// `PROPERTY_DEFINITION_REPRESENTATION` of each; a target's name and density come from its first
/// property that gives each. First means lowest id, over all DATA sections as one
/// ([`Exchange::in_id_order`], the pin's one map): where the file is split, a section's place
/// does not change which statement wins. The parts whose material is a product alone come last, in
/// id order. A material of one occurrence is not among these ([`occurrences`]).
#[must_use]
pub fn read(ex: &Exchange) -> Vec<Stated> {
    let all = ex.in_id_order();
    let mut stated = properties(ex, &all);
    let made_from = MadeFrom::new(ex, &all, &stated);
    let of_parts: BTreeMap<u64, usize> = stated
        .iter()
        .enumerate()
        .filter_map(|(at, s)| match s.target {
            Target::Definition(id) => Some((id, at)),
            Target::Items { .. } => None,
        })
        .collect();
    for (&part, &material) in &made_from.parts {
        let own = of_parts.get(&material).and_then(|&at| stated.get(at));
        let name = own
            .and_then(|s| s.name.clone())
            .or_else(|| product_name(ex, material));
        let density = own.and_then(|s| s.density);
        match of_parts.get(&part).and_then(|&at| stated.get_mut(at)) {
            // Another material's density is not the part's.
            Some(s) if s.name.is_none() || s.name == name => {
                s.name = s.name.take().or(name);
                s.density = s.density.or(density);
            }
            Some(_) => {}
            None if name.is_none() && density.is_none() => {}
            None => stated.push(Stated {
                target: Target::Definition(part),
                name,
                density,
            }),
        }
    }
    stated
}

/// The products of the file that are materials and no parts, each its `PRODUCT_DEFINITION`, in id
/// order. An import has each among its parts all the same, without a body.
///
/// A material is in a category that says so (`raw material`, or one of the composite materials
/// practice such as `isotropic_material`), or a part is made from it, it states a material
/// property and it has no shape. A casting that a part is made from is none of these.
#[must_use]
pub fn products(ex: &Exchange) -> Vec<u64> {
    let all = ex.in_id_order();
    let stated = properties(ex, &all);
    MadeFrom::new(ex, &all, &stated)
        .materials
        .into_iter()
        .collect()
}

/// The materials the file states of one occurrence each, in the order [`read`] gives those of
/// parts. There such a material goes before the part's own.
#[must_use]
pub fn occurrences(ex: &Exchange) -> Vec<OnOccurrence> {
    stated_of(ex, &ex.in_id_order(), |of| occurrence(ex, of))
        .into_iter()
        .map(|(occurrence, name, density)| OnOccurrence {
            occurrence,
            name,
            density,
        })
        .collect()
}

/// The materials that are products, and the parts made from them.
struct MadeFrom {
    /// The `PRODUCT_DEFINITION`s that are materials.
    materials: BTreeSet<u64>,
    /// Each part made from one: its `PRODUCT_DEFINITION` with the material's.
    parts: BTreeMap<u64, u64>,
}

impl MadeFrom {
    fn new(ex: &Exchange, all: &InIdOrder<'_>, stated: &[Stated]) -> Self {
        let reference = |p: &[Param], at: usize| p.get(at).and_then(Param::as_ref_id);
        let mut categorised = BTreeSet::new();
        let mut shaped = BTreeSet::new();
        // Of each usage in id order: the part, its ranking, what it is made from.
        let mut usages = Vec::new();
        for (_, e) in all.iter() {
            if let Some(p) = e.record("PRODUCT_RELATED_PRODUCT_CATEGORY") {
                let name = p.first().and_then(Param::as_str).unwrap_or("");
                if is_material(name) {
                    let products = p.get(2).and_then(Param::as_list).unwrap_or(&[]);
                    categorised.extend(products.iter().filter_map(Param::as_ref_id));
                }
            } else if let Some(p) = e.record("SHAPE_DEFINITION_REPRESENTATION") {
                shaped.extend(reference(p, 0).and_then(|shape| part(ex, shape)));
            } else if let Some(p) = e.record("MAKE_FROM_USAGE_OPTION")
                && let (Some(made), Some(from)) = (reference(p, 3), reference(p, 4))
            {
                let ranking = p.get(5).and_then(Param::as_i64).unwrap_or(i64::MAX);
                usages.push((made, ranking, from));
            }
        }
        let mut materials = BTreeSet::new();
        for (id, _) in all.iter() {
            if part(ex, id) == Some(id) && product(ex, id).is_some_and(|p| categorised.contains(&p))
            {
                materials.insert(id);
            }
        }
        let with_property: BTreeSet<u64> = stated
            .iter()
            .filter_map(|s| match s.target {
                Target::Definition(id) => Some(id),
                Target::Items { .. } => None,
            })
            .collect();
        let bare = |id: &u64| with_property.contains(id) && !shaped.contains(id);
        materials.extend(usages.iter().map(|u| u.2).filter(bare));
        // The most preferred of a part's, a lower ranking; of equal ones the first.
        usages.retain(|(made, _, from)| {
            materials.contains(from) && !materials.contains(made) && part(ex, *made) == Some(*made)
        });
        usages.sort_by_key(|(made, ranking, _)| (*made, *ranking));
        usages.dedup_by_key(|u| u.0);
        Self {
            materials,
            parts: usages.into_iter().map(|(made, _, of)| (made, of)).collect(),
        }
    }
}

/// Whether a product category named `name` is one of a material ([`CATEGORIES`]).
fn is_material(name: &str) -> bool {
    let same = |a: &str| {
        let bytes = name.trim().bytes().map(|b| match b {
            b'_' => b' ',
            b => b.to_ascii_lowercase(),
        });
        bytes.eq(a.bytes())
    };
    CATEGORIES.into_iter().any(same)
}

/// The `PRODUCT` of `PRODUCT_DEFINITION` `#definition`.
fn product(ex: &Exchange, definition: u64) -> Option<u64> {
    let next = |id: u64| ex.get(id)?.params().get(2)?.as_ref_id();
    next(next(definition)?)
}

/// The name of the product of `PRODUCT_DEFINITION` `#definition`, or its id where it has none.
fn product_name(ex: &Exchange, definition: u64) -> Option<String> {
    let p = ex.get(product(ex, definition)?)?.record("PRODUCT")?;
    let text = |at: usize| p.get(at).and_then(Param::as_str).map(str::trim);
    let named = |at| text(at).filter(|t| !t.is_empty());
    named(1).or_else(|| named(0)).map(str::to_owned)
}

/// The materials that properties state of parts and their solids, as [`read`] gives them.
fn properties(ex: &Exchange, all: &InIdOrder<'_>) -> Vec<Stated> {
    let aspects = aspect_items(ex, all);
    let target = |of: u64| {
        if let Some(definition) = part(ex, of) {
            return Some(Target::Definition(definition));
        }
        let items = aspects.get(&of).filter(|items| !items.is_empty())?;
        let definition = ex
            .get(of)
            .and_then(|e| e.record("SHAPE_ASPECT"))
            .and_then(|a| a.get(2))
            .and_then(Param::as_ref_id);
        Some(Target::Items {
            definition: definition.and_then(|d| part(ex, d)),
            items: items.clone(),
        })
    };
    stated_of(ex, all, target)
        .into_iter()
        .map(|(target, name, density)| Stated {
            target,
            name,
            density,
        })
        .collect()
}

/// The materials that properties state of what `target` finds for a property's definition: each
/// target once, with the first name and the first density given of it.
fn stated_of<T: Clone + Ord>(
    ex: &Exchange,
    all: &InIdOrder<'_>,
    target: impl Fn(u64) -> Option<T>,
) -> Vec<(T, Option<String>, Option<f64>)> {
    let mut stated: Vec<(T, Option<String>, Option<f64>)> = Vec::new();
    let mut places: BTreeMap<T, usize> = BTreeMap::new();
    for (_, e) in all.iter() {
        let Some(link) = e.record("PROPERTY_DEFINITION_REPRESENTATION") else {
            continue;
        };
        let (Some(property), Some(rep)) = (
            link.first().and_then(Param::as_ref_id),
            link.get(1).and_then(Param::as_ref_id),
        ) else {
            continue;
        };
        let Some(p) = ex
            .get(property)
            .and_then(|e| e.record("PROPERTY_DEFINITION"))
        else {
            continue;
        };
        if !p
            .first()
            .and_then(Param::as_str)
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(NAME))
        {
            continue;
        }
        let Some(of) = p.get(2).and_then(Param::as_ref_id) else {
            continue;
        };
        let Some(target) = target(of) else {
            continue;
        };
        let Some(items) = ex.get(rep).and_then(representation_items) else {
            continue;
        };
        let (mut name, mut density) = (None, None);
        for item in items {
            name = name.or_else(|| material_name(ex, item));
            density = density.or_else(|| density_of(ex, item));
        }
        if name.is_none() && density.is_none() {
            continue;
        }
        let known = places.get(&target).and_then(|&at| stated.get_mut(at));
        if let Some((_, first_name, first_density)) = known {
            *first_name = first_name.take().or(name);
            *first_density = first_density.or(density);
        } else {
            places.insert(target.clone(), stated.len());
            stated.push((target, name, density));
        }
    }
    stated
}

/// Whether item `#id` gives a material's name or its density as [`read`] takes them.
pub(crate) fn is_given(ex: &Exchange, id: u64) -> bool {
    let short = |unit| {
        ex.get(unit)
            .and_then(|e| e.record("DERIVED_UNIT")?.first()?.as_list())
            .is_some_and(|elements| elements.len() <= MAX_ELEMENTS)
    };
    material_name(ex, id).is_some()
        || measure(ex, id).is_some_and(|(_, unit)| short(unit)) && density_of(ex, id).is_some()
}

/// The items (entity ids) representation `e` lists; `None` when it is not a representation.
fn representation_items(e: &Instance) -> Option<Vec<u64>> {
    let p = representation_params(e)?;
    Some(
        p.get(1)?
            .as_list()?
            .iter()
            .filter_map(Param::as_ref_id)
            .collect(),
    )
}

/// The product definition `#id` is, or whose shape it is: a `PRODUCT_DEFINITION` itself, or a
/// `PRODUCT_DEFINITION_SHAPE` of one (not of an occurrence). `None` for anything else.
fn part(ex: &Exchange, id: u64) -> Option<u64> {
    let is_definition = |id: u64| {
        ex.get(id).is_some_and(|d| {
            d.has("PRODUCT_DEFINITION") || d.has("PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS")
        })
    };
    if is_definition(id) {
        return Some(id);
    }
    let definition = ex
        .get(id)?
        .record("PRODUCT_DEFINITION_SHAPE")?
        .get(2)?
        .as_ref_id()?;
    is_definition(definition).then_some(definition)
}

/// The occurrence `#id` is, or whose shape it is.
fn occurrence(ex: &Exchange, id: u64) -> Option<u64> {
    let is_occurrence = |id: &u64| {
        ex.get(*id)
            .is_some_and(|e| e.has("NEXT_ASSEMBLY_USAGE_OCCURRENCE"))
    };
    let of = |e: &Instance| e.record("PRODUCT_DEFINITION_SHAPE")?.get(2)?.as_ref_id();
    Some(id)
        .filter(is_occurrence)
        .or_else(|| of(ex.get(id)?).filter(is_occurrence))
}

/// Each `SHAPE_ASPECT` with the items its shape's representations list: the representations a
/// `SHAPE_DEFINITION_REPRESENTATION` gives for a `PROPERTY_DEFINITION` of the aspect, in id
/// order (`all`, as [`read`] walks it), each item once.
fn aspect_items(ex: &Exchange, all: &InIdOrder<'_>) -> BTreeMap<u64, Vec<u64>> {
    let mut out: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (_, e) in all.iter() {
        let Some(link) = e.record("SHAPE_DEFINITION_REPRESENTATION") else {
            continue;
        };
        let (Some(shape), Some(rep)) = (
            link.first().and_then(Param::as_ref_id),
            link.get(1).and_then(Param::as_ref_id),
        ) else {
            continue;
        };
        let Some(aspect) = ex
            .get(shape)
            .and_then(|e| e.record("PROPERTY_DEFINITION"))
            .and_then(|p| p.get(2))
            .and_then(Param::as_ref_id)
        else {
            continue;
        };
        if !ex.get(aspect).is_some_and(|e| e.has("SHAPE_ASPECT")) {
            continue;
        }
        let Some(items) = ex.get(rep).and_then(representation_items) else {
            continue;
        };
        let list = out.entry(aspect).or_default();
        for item in items {
            if !list.contains(&item) {
                list.push(item);
            }
        }
    }
    out
}

/// The material name item `#id` gives: a `DESCRIPTIVE_REPRESENTATION_ITEM`'s description, else
/// its name (the id), trimmed; `None` for anything else or a blank name.
fn material_name(ex: &Exchange, id: u64) -> Option<String> {
    let p = ex.get(id)?.record("DESCRIPTIVE_REPRESENTATION_ITEM")?;
    let text = |i: usize| {
        p.get(i)
            .and_then(Param::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    text(1).or_else(|| text(0)).map(str::to_string)
}

/// The density item `#id` gives, in grams per cubic centimetre: a `MEASURE_REPRESENTATION_ITEM`
/// whose unit is a density ([`grams_per_cm3`]) and whose value is a finite number above 0.
fn density_of(ex: &Exchange, id: u64) -> Option<f64> {
    let (value, unit) = measure(ex, id)?;
    let (above, below) = grams_per_cm3(ex, unit)?;
    let v = value.as_f64()? * above / below;
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The value and the unit of `MEASURE_REPRESENTATION_ITEM` `#id`.
fn measure(ex: &Exchange, id: u64) -> Option<(&Param, u64)> {
    let e = ex.get(id)?;
    let item = e.record("MEASURE_REPRESENTATION_ITEM")?;
    // A simple item is (name, value, unit); a complex one keeps its value and unit in
    // MEASURE_WITH_UNIT.
    let (value, unit) = if e.is_complex() {
        let measure = e.record("MEASURE_WITH_UNIT")?;
        (measure.first(), measure.get(1))
    } else {
        (item.get(1), item.get(2))
    };
    Some((value?, unit?.as_ref_id()?))
}

/// Grams per cubic centimetre in unit `#id`, as a quotient (above, below): a `DERIVED_UNIT` of one
/// mass unit to the power 1 and length units whose whole-number powers add up to -3. `None` for
/// any other unit, or one with a length whose size is not stated ([`units::length_mm`]).
///
/// The caller multiplies by `above` and then divides by `below`, so that a unit of whole
/// multiples (kilograms per cubic metre: 1000 g over 100³ cm³) scales a density without the
/// rounding of a power of a tenth: 7850 kg/m³ reads as the number 7.85 is.
fn grams_per_cm3(ex: &Exchange, id: u64) -> Option<(f64, f64)> {
    let elements = ex.get(id)?.record("DERIVED_UNIT")?.first()?.as_list()?;
    let (mut above, mut below, mut length, mut masses) = (1.0, 1.0, 0, 0);
    for element in elements {
        let p = ex
            .get(element.as_ref_id()?)?
            .record("DERIVED_UNIT_ELEMENT")?;
        let unit = p.first()?.as_ref_id()?;
        let exponent = p.get(1)?.as_i64().filter(|x| (-3..=3).contains(x))?;
        if let Some(grams) = units::grams(ex, unit) {
            if exponent != 1 {
                return None;
            }
            masses += 1;
            above *= grams;
        } else {
            let mm = units::length_mm(ex, unit)?;
            length += exponent;
            // The unit in centimetres (10 mm), to the power's size.
            let power = fmath::powi(mm / 10.0, i32::try_from(exponent.abs()).ok()?);
            if exponent < 0 {
                below *= power;
            } else {
                above *= power;
            }
        }
    }
    let fine = |x: f64| x.is_finite() && x > 0.0;
    (masses == 1 && length == -3 && fine(above) && fine(below)).then_some((above, below))
}

#[cfg(test)]
#[path = "material_tests.rs"]
mod tests;

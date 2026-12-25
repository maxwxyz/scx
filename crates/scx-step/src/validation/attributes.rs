// Written for solidcorex. Apache-2.0.
//! The numbers of user attributes a file states, against those read from it (the CAx-IF
//! recommended practices for user defined attributes 1.8, section 8).
//!
//! - **By element and by type.** An `attribute validation property` on a part's
//!   `PRODUCT_DEFINITION` with the number of attribute values on the part, on its geometry, on its
//!   PMI and on the occurrences it holds, and the number of each type of value. A measure is
//!   counted as a real number too.
//! - **Groups.** How many groups of attribute values the part has, there too, and how many
//!   attributes each has, on the `PROPERTY_DEFINITION` that defines the group.
//!
//! What counts is what [`crate::attributes::read`] gives, so an attribute it leaves out shows as
//! a number that is short.

use std::collections::{BTreeMap, BTreeSet};

use scx_p21::Exchange;
use scx_p21::exchange::{Instance, Param};

use super::outcome::Kind;
use super::outcome::{On, Why};
use super::{Judged, Unread, count, counted, is_definition, is_occurrence, item_name, shape_of};
use crate::attributes::{Attribute, Item, On as Place, Read, Reason, Value};

/// The name every attribute validation property carries.
pub(super) const NAME: &str = "attribute validation property";

/// Which user attributes a number is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum AttributeCount {
    /// Those on the part itself.
    Part,
    /// Those on the occurrences the part holds.
    Instance,
    /// Those on its bodies: solids, and shells.
    Solid,
    /// Those on its faces and on other surfaces.
    Face,
    /// Those on its edges and on other curves.
    Edge,
    /// Those on its vertices and on other points.
    Vertex,
    /// Those on its PMI.
    Pmi,
    /// Whole numbers.
    Integer,
    /// Real numbers, measures among them.
    Real,
    /// Texts.
    Text,
    /// Yes or no.
    Boolean,
    /// Numbers with a unit.
    Measure,
    /// The part's groups of attributes.
    Groups,
    /// The attributes of one group ([`On::Group`]).
    InGroup,
}

impl AttributeCount {
    const ALL: [Self; 14] = [
        Self::Part,
        Self::Instance,
        Self::Solid,
        Self::Face,
        Self::Edge,
        Self::Vertex,
        Self::Pmi,
        Self::Integer,
        Self::Real,
        Self::Text,
        Self::Boolean,
        Self::Measure,
        Self::Groups,
        Self::InGroup,
    ];

    /// The name of the item that states it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Part => "part user attributes",
            Self::Instance => "instance user attributes",
            Self::Solid => "solid user attributes",
            Self::Face => "face user attributes",
            Self::Edge => "edge user attributes",
            Self::Vertex => "vertex user attributes",
            Self::Pmi => "pmi user attributes",
            Self::Integer => "integer user attributes",
            Self::Real => "real user attributes",
            Self::Text => "text user attributes",
            Self::Boolean => "boolean user attributes",
            Self::Measure => "measure value user attributes",
            Self::Groups => "user attribute groups",
            Self::InGroup => "group user attributes",
        }
    }

    /// How a message names it.
    pub(super) const fn words(self) -> &'static str {
        match self {
            Self::Part => "number of attributes of its own",
            Self::Instance => "number of attributes on occurrences",
            Self::Solid => "number of attributes on bodies",
            Self::Face => "number of attributes on faces",
            Self::Edge => "number of attributes on edges",
            Self::Vertex => "number of attributes on vertices",
            Self::Pmi => "number of attributes on PMI",
            Self::Integer => "number of integer attributes",
            Self::Real => "number of real attributes",
            Self::Text => "number of text attributes",
            Self::Boolean => "number of yes or no attributes",
            Self::Measure => "number of attributes with a unit",
            Self::Groups => "number of attribute groups",
            Self::InGroup => "number of attributes",
        }
    }

    /// The one an item named `name` states, whatever its case and the spaces around it.
    pub(super) fn of(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|c| name.eq_ignore_ascii_case(c.name()))
    }

    /// Whether it is of the values of one type.
    const fn is_of_type(self) -> bool {
        matches!(
            self,
            Self::Integer | Self::Real | Self::Text | Self::Boolean | Self::Measure
        )
    }

    /// The numbers a value of the type of `value` is in.
    const fn of_value(value: &Value) -> &'static [Self] {
        match value {
            Value::Text(_) => &[Self::Text],
            Value::Integer(_) => &[Self::Integer],
            Value::Real(_) => &[Self::Real],
            Value::Boolean(_) => &[Self::Boolean],
            Value::Measure(_) => &[Self::Real, Self::Measure],
        }
    }

    /// The number an attribute on the geometry `e` is in, that of points, curves or surfaces:
    /// the practice counts them with the vertices, edges and faces.
    fn of_geometry(e: &Instance) -> Option<Self> {
        let of = |name: &str| match name {
            "PLANE" => Some(Self::Face),
            "LINE" | "CIRCLE" | "ELLIPSE" | "HYPERBOLA" | "PARABOLA" | "POLYLINE" => {
                Some(Self::Edge)
            }
            _ if name.ends_with("_POINT") || name.starts_with("POINT_ON_") => Some(Self::Vertex),
            _ if name.ends_with("SURFACE") => Some(Self::Face),
            _ if name.contains("CURVE") => Some(Self::Edge),
            _ if name.contains("SURFACE") => Some(Self::Face),
            _ => None,
        };
        e.records().iter().find_map(|r| of(&r.name))
    }
}

/// The one number that all of `each` is in; `None` where there is none, or several.
fn only(mut each: impl Iterator<Item = Option<AttributeCount>>) -> Option<AttributeCount> {
    let first = each.next()??;
    each.all(|other| other == Some(first)).then_some(first)
}

/// Values that belong to a number this crate cannot tell.
#[derive(Clone, Copy, Default)]
struct Loose {
    values: u64,
    /// The first one's attribute.
    first: Option<u64>,
}

impl Loose {
    fn add(&mut self, entity: u64, values: u64) {
        self.values = self.values.saturating_add(values);
        self.first.get_or_insert(entity);
    }
}

/// What was gone through while counting.
#[derive(Default)]
struct Seen {
    /// The attributes and groups counted: an attribute can have several values, and a group
    /// several members.
    counted: BTreeSet<u64>,
    /// The number an attribute on each aspect is in, and one on each item that is no face, edge,
    /// vertex or body: many can share one with many items.
    elements: BTreeMap<u64, Option<AttributeCount>>,
}

impl Seen {
    /// The number an attribute on `items` of aspect `#aspect` is in; `None` where they are of no
    /// one kind the practice has a number for.
    fn element(&mut self, ex: &Exchange, aspect: u64, items: &[Item]) -> Option<AttributeCount> {
        if let Some(known) = self.elements.get(&aspect) {
            return *known;
        }
        let element = only(items.iter().map(|item| match *item {
            Item::Face(_) => Some(AttributeCount::Face),
            Item::Edge(_) => Some(AttributeCount::Edge),
            Item::Vertex(_) => Some(AttributeCount::Vertex),
            Item::Body(_) => Some(AttributeCount::Solid),
            Item::Other(id) => *self.elements.entry(id).or_insert_with(|| other(ex, id)),
        }));
        self.elements.insert(aspect, element);
        element
    }
}

/// The number an attribute on item `#id`, some geometry or a set of it, is in.
fn other(ex: &Exchange, id: u64) -> Option<AttributeCount> {
    let e = ex.get(id)?;
    let sets = ["GEOMETRIC_CURVE_SET", "GEOMETRIC_SET"];
    if !sets.iter().any(|n| e.has(n)) {
        return AttributeCount::of_geometry(e);
    }
    // Of a complex one the GEOMETRIC_SET has the list alone.
    let at = usize::from(!e.is_complex());
    let list = sets.iter().find_map(|n| e.record(n)?.get(at)?.as_list())?;
    let of = |x: &Param| AttributeCount::of_geometry(ex.get(x.as_ref_id()?)?);
    only(list.iter().map(of))
}

/// The groups of a file: the group each `PROPERTY_DEFINITION` is in, by a `decomposition`.
fn groups(ex: &Exchange) -> BTreeMap<u64, u64> {
    let mut out = BTreeMap::new();
    for (_, e) in ex.instances() {
        let Some(p) = e.record("PROPERTY_DEFINITION_RELATIONSHIP") else {
            continue;
        };
        let decomposes = p
            .first()
            .and_then(Param::as_str)
            .is_some_and(|n| n.trim().eq_ignore_ascii_case("decomposition"));
        let at = |k: usize| p.get(k).and_then(Param::as_ref_id);
        if let (true, Some(group), Some(member)) = (decomposes, at(2), at(3)) {
            out.entry(member).or_insert(group);
        }
    }
    out
}

/// The attributes read, counted as the practice counts them.
pub(super) struct Attributes {
    /// The numbers of each part (its `PRODUCT_DEFINITION`) and of each group.
    counts: BTreeMap<(u64, AttributeCount), u64>,
    /// Those on elements of no one kind, by part.
    unsorted: BTreeMap<u64, Loose>,
    /// Those read as real numbers that the file may count as whole ones, by part.
    whole: BTreeMap<u64, Loose>,
    /// Those of parts the file does not say, and what is written as an attribute and has a place
    /// of its own: a material, the text of a note.
    unsure: Loose,
    /// Those on geometric sets a program keeps for itself, which are counted by type.
    sets: Loose,
    /// The definitions of the file's groups.
    heads: BTreeSet<u64>,
}

impl Attributes {
    /// Without `read` only the groups are known.
    pub(super) fn new(ex: &Exchange, read: Option<&Read>) -> Self {
        let groups = groups(ex);
        let mut out = Self {
            counts: BTreeMap::new(),
            unsorted: BTreeMap::new(),
            whole: BTreeMap::new(),
            unsure: Loose::default(),
            sets: Loose::default(),
            heads: groups.values().copied().collect(),
        };
        let Some(read) = read else { return out };
        for left in &read.left_out {
            let values = u64::try_from(left.values).unwrap_or(u64::MAX);
            match left.reason {
                Reason::GeometricSet => out.sets.add(left.entity, values),
                Reason::Material | Reason::Note => out.unsure.add(left.entity, values),
                _ => {}
            }
        }
        let mut seen = Seen::default();
        for a in &read.attributes {
            out.add(ex, a, &groups, &mut seen);
        }
        out
    }

    fn add(&mut self, ex: &Exchange, a: &Attribute, groups: &BTreeMap<u64, u64>, seen: &mut Seen) {
        // The practice counts attributes in its own form (section 5.1), which a property that
        // stands alone does not have.
        let Some(link) = ex
            .get(a.entity)
            .and_then(|e| e.record("GENERAL_PROPERTY_ASSOCIATION"))
        else {
            return;
        };
        let (part, element) = match &a.on {
            Place::Part(id) => (Some(*id), Some(AttributeCount::Part)),
            // At the part in which the occurrence is one, whichever level it is of.
            Place::Occurrence(id) => (holder(ex, *id), Some(AttributeCount::Instance)),
            Place::Shape {
                definition,
                aspect,
                items,
            } => (*definition, seen.element(ex, *aspect, items)),
            Place::Pmi { definition, .. } => (*definition, Some(AttributeCount::Pmi)),
        };
        let Some(part) = part else {
            self.unsure.add(a.entity, 1);
            return;
        };
        let mut one = |of, count| {
            let n: &mut u64 = self.counts.entry((of, count)).or_default();
            *n = n.saturating_add(1);
        };
        for &count in AttributeCount::of_value(&a.value) {
            one(part, count);
        }
        if may_be_whole(ex, a) {
            self.whole.entry(part).or_default().add(a.entity, 1);
        }
        match element {
            Some(count) => one(part, count),
            None => self.unsorted.entry(part).or_default().add(a.entity, 1),
        }
        if !seen.counted.insert(a.entity) {
            return;
        }
        // The group it is in, and the groups that one is in.
        let mut member = link.get(3).and_then(Param::as_ref_id);
        let mut direct = true;
        while let Some(&group) = member.and_then(|m| groups.get(&m)) {
            if direct {
                one(group, AttributeCount::InGroup);
            }
            direct = false;
            if !seen.counted.insert(group) {
                break;
            }
            one(part, AttributeCount::Groups);
            member = Some(group);
        }
    }

    /// The groups' definitions.
    pub(super) const fn heads(&self) -> &BTreeSet<u64> {
        &self.heads
    }

    /// The outcome for `stated` attributes of `count`, of part or group `#of`.
    pub(super) fn judged(&self, of: u64, count: AttributeCount, stated: u64) -> Judged {
        let found = self.counts.get(&(of, count)).copied().unwrap_or(0);
        // Attributes that were read and may be the ones missing.
        let mut loose = vec![self.unsure];
        if count.is_of_type() {
            loose.push(self.sets);
        } else if !matches!(count, AttributeCount::Groups | AttributeCount::InGroup) {
            loose.extend(self.unsorted.get(&of));
        }
        let whole = self.whole.get(&of).copied().unwrap_or_default();
        if count == AttributeCount::Integer {
            loose.push(whole);
        }
        let more = loose.iter().fold(0_u64, |n, l| n.saturating_add(l.values));
        let first = loose.iter().find_map(|l| l.first);
        match (first, whole.first) {
            (Some(entity), _) if found < stated && stated - found <= more => {
                Judged::Skipped(Why::Attribute { entity })
            }
            (_, Some(entity))
                if count == AttributeCount::Real
                    && stated < found
                    && found - stated <= whole.values =>
            {
                Judged::Skipped(Why::Attribute { entity })
            }
            _ => counted(stated, found),
        }
    }

    /// The numbers of each part that are not 0, but for its groups, which not every system has.
    pub(super) fn of_parts(&self) -> impl Iterator<Item = (u64, AttributeCount)> {
        self.counts
            .keys()
            .copied()
            .filter(|(_, count)| !matches!(count, AttributeCount::Groups | AttributeCount::InGroup))
    }
}

/// Whether `a`, read as a real number, may be a whole one to the file: older schemas have no items
/// for either, and some write both as a `NUMERIC_MEASURE`.
fn may_be_whole(ex: &Exchange, a: &Attribute) -> bool {
    let Value::Real(x) = a.value else {
        return false;
    };
    let value = ex
        .get(a.item)
        .and_then(|e| e.record("VALUE_REPRESENTATION_ITEM"))
        .and_then(|p| p.last());
    let measure =
        matches!(value, Some(Param::Typed { name, .. }) if name.as_str() == "NUMERIC_MEASURE");
    measure && x.fract() == 0.0
}

/// The part in which `#id`, a use of a part on this level or on one below it, is one.
fn holder(ex: &Exchange, id: u64) -> Option<u64> {
    let e = ex.get(id)?;
    let usage = e
        .record("PRODUCT_DEFINITION_RELATIONSHIP")
        .unwrap_or_else(|| e.params());
    usage
        .get(3)
        .and_then(Param::as_ref_id)
        .filter(|&of| is_definition(ex, of))
}

/// The number of attributes item `#id` states.
pub(super) fn stated(ex: &Exchange, id: u64) -> Result<(AttributeCount, u64), Unread<'_>> {
    let e = ex.get(id).ok_or(Unread::Value(Kind::Other))?;
    let name = item_name(e);
    let of = AttributeCount::of(name).ok_or(Unread::Name(name))?;
    let n = count(e).ok_or(Unread::Value(Kind::Attributes(of)))?;
    Ok((of, n))
}

/// The name of group `#id`.
pub(super) fn group_name(ex: &Exchange, id: u64) -> Option<&str> {
    ex.get(id)?.record("PROPERTY_DEFINITION")?.first()?.as_str()
}

/// What an attribute validation property of `#id` is of: a part, by its definition or its shape,
/// or the group `#id` defines.
pub(super) fn on(ex: &Exchange, id: u64) -> Option<On> {
    if is_definition(ex, id) {
        Some(On::Part(id))
    } else if is_occurrence(ex, id) {
        Some(On::Occurrence(id))
    } else if ex.get(id).is_some_and(|e| e.has("PROPERTY_DEFINITION")) {
        Some(On::Group(id))
    } else {
        shape_of(ex, id)
    }
}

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
use crate::attributes::{Attribute, Item, LeftOut, On as Place, Read, Reason, Value, filled};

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

    /// Those of the values of one type.
    const TYPES: [Self; 5] = [
        Self::Integer,
        Self::Real,
        Self::Text,
        Self::Boolean,
        Self::Measure,
    ];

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

/// Values that a file may count, or may not.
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

/// The numbers one attribute may be in by what it is on: one where that is certain.
type Kinds = BTreeSet<AttributeCount>;

/// The numbers of attributes on geometry.
const GEOMETRY: [AttributeCount; 4] = [
    AttributeCount::Solid,
    AttributeCount::Face,
    AttributeCount::Edge,
    AttributeCount::Vertex,
];

/// What was gone through while counting.
#[derive(Default)]
struct Seen {
    /// The values counted, by property and item: two associations can name one property.
    values: BTreeSet<(u64, u64)>,
    /// The attributes whose groups were gone through: one can have several values.
    grouped: BTreeSet<u64>,
    /// The first group each of their properties is in.
    properties: BTreeMap<u64, Option<u64>>,
    /// The groups counted, which can have several members: by the definition, or by the general
    /// property and the part.
    groups: BTreeSet<(u64, Option<u64>)>,
    /// How many of them have been come to.
    steps: usize,
    /// The numbers an attribute on each aspect may be in, and one on each item that is no face,
    /// edge, vertex or body: many can share one with many items.
    elements: BTreeMap<u64, Kinds>,
}

impl Seen {
    /// The numbers an attribute on `items` of aspect `#aspect` may be in: the one of all of them, or
    /// each of theirs. Of an aspect that names none it may be any but the one of occurrences.
    fn element(&mut self, ex: &Exchange, aspect: u64, items: &[Item]) -> Kinds {
        if let Some(known) = self.elements.get(&aspect) {
            return known.clone();
        }
        let mut kinds = Kinds::new();
        for item in items {
            match *item {
                Item::Face(_) => kinds.extend([AttributeCount::Face]),
                Item::Edge(_) => kinds.extend([AttributeCount::Edge]),
                Item::Vertex(_) => kinds.extend([AttributeCount::Vertex]),
                Item::Body(_) => kinds.extend([AttributeCount::Solid]),
                Item::Other(id) => {
                    kinds.extend(
                        self.elements
                            .entry(id)
                            .or_insert_with(|| other(ex, id))
                            .iter(),
                    );
                }
            }
        }
        if items.is_empty() {
            kinds.extend(GEOMETRY);
            kinds.extend([AttributeCount::Part, AttributeCount::Pmi]);
        }
        self.elements.insert(aspect, kinds.clone());
        kinds
    }
}

/// The numbers an attribute on item `#id`, some geometry or a set of it, may be in.
fn other(ex: &Exchange, id: u64) -> Kinds {
    let known = || {
        let e = ex.get(id)?;
        let sets = ["GEOMETRIC_CURVE_SET", "GEOMETRIC_SET"];
        if !sets.iter().any(|n| e.has(n)) {
            return Some(Kinds::from([AttributeCount::of_geometry(e)?]));
        }
        // Of a complex one the GEOMETRIC_SET has the list alone.
        let at = usize::from(!e.is_complex());
        let list = sets.iter().find_map(|n| e.record(n)?.get(at)?.as_list())?;
        let of = |x: &Param| AttributeCount::of_geometry(ex.get(x.as_ref_id()?)?);
        list.iter().map(of).collect::<Option<Kinds>>()
    };
    known()
        .filter(|kinds| !kinds.is_empty())
        .unwrap_or_else(|| Kinds::from(GEOMETRY))
}

/// The groups of a file, by the `decomposition`s of its properties (section 5.2.2) or of their
/// general ones (section 5.2.1), as [`crate::attributes::read`] has them: of several that decompose
/// into one property the first by id.
///
/// Both forms give the same groups: one is known by the `PROPERTY_DEFINITION` that defines it, where
/// the file has its own number of attributes. A general property can be the group of many parts and
/// have such a definition on each. One without any is a group of each part all the same.
#[derive(Default)]
struct Groups {
    /// Each property, general or of an element, to the groups that decompose into it.
    above: BTreeMap<u64, Vec<u64>>,
    /// Each `PROPERTY_DEFINITION` to its `GENERAL_PROPERTY`, by the first association.
    general: BTreeMap<u64, u64>,
    /// The first `PROPERTY_DEFINITION` of a group's general property on each element.
    on_element: BTreeMap<(u64, u64), u64>,
    /// And on each part, by its definition or its shape.
    on_part: BTreeMap<(u64, u64), u64>,
    /// The definitions of the groups.
    heads: BTreeSet<u64>,
}

impl Groups {
    fn new(ex: &Exchange) -> Self {
        let mut out = Self::default();
        let at = |p: &[Param], k: usize| p.get(k).and_then(Param::as_ref_id);
        for (_, e) in ex.in_id_order().iter() {
            if let Some(p) = e.record("GENERAL_PROPERTY_ASSOCIATION") {
                if let (Some(general), Some(own)) = (at(p, 2), at(p, 3)) {
                    out.general.entry(own).or_insert(general);
                }
            } else if let Some(p) = e
                .record("GENERAL_PROPERTY_RELATIONSHIP")
                .or_else(|| e.record("PROPERTY_DEFINITION_RELATIONSHIP"))
                && p.first()
                    .and_then(Param::as_str)
                    .is_some_and(|n| n.trim().eq_ignore_ascii_case("decomposition"))
                && let (Some(group), Some(member)) = (at(p, 2), at(p, 3))
            {
                out.above.entry(member).or_default().push(group);
            }
        }
        let groups: BTreeSet<u64> = out.above.values().flatten().copied().collect();
        for (&own, &general) in &out.general {
            if !groups.contains(&general) {
                continue;
            }
            out.heads.insert(own);
            if let Some(element) = element_of(ex, own) {
                out.on_element.entry((general, element)).or_insert(own);
                if let Some(On::Part(part)) = on(ex, element) {
                    out.on_part.entry((general, part)).or_insert(own);
                }
            }
        }
        out.heads.extend(groups);
        out
    }

    /// The groups that name property `#own`, or its general property `general`; that of the
    /// property itself, which decides, comes first.
    fn all(&self, own: u64, general: Option<u64>) -> impl Iterator<Item = u64> {
        let of = |id| self.above.get(&id).into_iter().flatten().copied();
        of(own).chain(general.into_iter().flat_map(of))
    }

    /// What group `#group` of property `#own` is at part `#part`: its definition, or its general
    /// property where the file has no definition of it there.
    fn at(&self, ex: &Exchange, group: u64, own: u64, part: Option<u64>) -> u64 {
        let there = || self.on_element.get(&(group, element_of(ex, own)?));
        there()
            .or_else(|| self.on_part.get(&(group, part?)))
            .copied()
            .unwrap_or(group)
    }
}

/// What property `#id` is of.
fn element_of(ex: &Exchange, id: u64) -> Option<u64> {
    let records = ["PROPERTY_DEFINITION", "PRODUCT_DEFINITION_SHAPE"];
    filled(ex.get(id)?, records)?.get(2)?.as_ref_id()
}

/// The part that `#element`, what a property is of, belongs to: itself, the one its shape or its
/// aspect is of, or the assembly in which it is an occurrence.
fn part_of(ex: &Exchange, element: u64) -> Option<u64> {
    match on(ex, element) {
        Some(On::Part(part)) => Some(part),
        Some(On::Occurrence(id)) => holder(ex, id),
        Some(_) => None,
        None => {
            let e = ex.get(element)?;
            let aspect = e.record("SHAPE_ASPECT").unwrap_or_else(|| e.params());
            match shape_of(ex, aspect.get(2)?.as_ref_id()?)? {
                On::Part(part) => Some(part),
                _ => None,
            }
        }
    }
}

/// An attribute, its property and that one's general one.
type Association = (u64, u64, Option<u64>);

/// How sure it is that a file counts an attribute.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Counted {
    /// It was read.
    Read,
    /// It was read, or is known, as something else, and the file may count it.
    Perhaps,
    /// The reader lost it.
    Lost,
}

/// The attributes read, counted as the practice counts them.
pub(super) struct Attributes {
    /// The numbers of each part (its `PRODUCT_DEFINITION`) and of each group.
    counts: BTreeMap<(u64, AttributeCount), u64>,
    /// What the file may count in each of them besides.
    more: BTreeMap<(u64, AttributeCount), Loose>,
    /// And in those of any part: attributes of parts the file does not say.
    anywhere: BTreeMap<AttributeCount, Loose>,
    /// Those read as real numbers that the file may count as whole ones, by part.
    whole: BTreeMap<u64, Loose>,
    /// The numbers from which the reader lost an attribute for certain.
    lost: BTreeSet<(u64, AttributeCount)>,
    /// The groups, and the parts with groups, for which the file names two groups for one
    /// attribute; and the attribute.
    tangled: BTreeMap<u64, u64>,
    /// Whether not all groups were counted: general properties in each other can make many groups
    /// of each of many parts.
    cut: bool,
    /// Whether not all of `tangled` were found.
    cut_tangled: bool,
    /// The definitions of the file's groups.
    heads: BTreeSet<u64>,
}

impl Attributes {
    /// Without `read` only the groups are known.
    pub(super) fn new(ex: &Exchange, read: Option<&Read>) -> Self {
        let mut groups = Groups::new(ex);
        let mut out = Self {
            counts: BTreeMap::new(),
            more: BTreeMap::new(),
            anywhere: BTreeMap::new(),
            whole: BTreeMap::new(),
            lost: BTreeSet::new(),
            tangled: BTreeMap::new(),
            cut: false,
            cut_tangled: false,
            heads: core::mem::take(&mut groups.heads),
        };
        let Some(read) = read else { return out };
        let mut seen = Seen::default();
        // Those of parts the file does not say last: a group of theirs can be known by another.
        let mut unsure = Vec::new();
        for a in &read.attributes {
            unsure.extend(out.add(ex, a, &groups, &mut seen));
        }
        for of in unsure {
            out.group(ex, of, None, Counted::Perhaps, &groups, &mut seen);
        }
        for left in &read.left_out {
            out.leave(ex, left, &groups, &mut seen);
        }
        out
    }

    /// Adds `values` values that the file may count in number `count` of `of` (`None`: of any
    /// part).
    fn loosen(&mut self, of: Option<u64>, count: AttributeCount, entity: u64, values: u64) {
        let loose = match of {
            Some(of) => self.more.entry((of, count)).or_default(),
            None => self.anywhere.entry(count).or_default(),
        };
        loose.add(entity, values);
    }

    fn one(&mut self, of: u64, count: AttributeCount) {
        let n = self.counts.entry((of, count)).or_default();
        *n = n.saturating_add(1);
    }

    /// Counts a value read. Gives what [`Self::group`] needs where the file does not say its part.
    fn add(
        &mut self,
        ex: &Exchange,
        a: &Attribute,
        groups: &Groups,
        seen: &mut Seen,
    ) -> Option<Association> {
        // The practice counts attributes in its own form (section 5.1), which a property that
        // stands alone does not have.
        let (own, general) = associated(ex, a.entity)?;
        let (part, kinds) = place(ex, &a.on, seen);
        // A second association of the same property gives its values again. The file may count them
        // twice or once.
        let first = seen.values.insert((own, a.item));
        let whole = may_be_whole(ex, a);
        for &count in AttributeCount::of_value(&a.value) {
            match part {
                Some(part) if first => self.one(part, count),
                _ => self.loosen(part, count, a.entity, 1),
            }
        }
        if whole {
            self.loosen(part, AttributeCount::Integer, a.entity, 1);
            if let (Some(part), true) = (part, first) {
                self.whole.entry(part).or_default().add(a.entity, 1);
            }
        }
        let mut each = kinds.iter().copied();
        match (part, each.next(), each.next()) {
            (Some(part), Some(count), None) if first => self.one(part, count),
            _ => {
                for &count in &kinds {
                    self.loosen(part, count, a.entity, 1);
                }
            }
        }
        if !seen.grouped.insert(a.entity) {
            return None;
        }
        let of = (a.entity, own, general);
        if part.is_none() {
            return Some(of);
        }
        self.group(ex, of, part, Counted::Read, groups, seen);
        None
    }

    /// Takes in values the reader left out: of a material, a note's text or a geometric set, which
    /// the file may count as attributes, or of an attribute that is lost.
    fn leave(&mut self, ex: &Exchange, left: &LeftOut, groups: &Groups, seen: &mut Seen) {
        let Some((own, general)) = associated(ex, left.entity) else {
            return;
        };
        let values = u64::try_from(left.values).unwrap_or(u64::MAX);
        let (types, sure): (&[AttributeCount], _) = match left.reason {
            Reason::Note => (&[AttributeCount::Text], Counted::Perhaps),
            Reason::Material => (
                &[
                    AttributeCount::Text,
                    AttributeCount::Real,
                    AttributeCount::Measure,
                ],
                Counted::Perhaps,
            ),
            Reason::GeometricSet => (&AttributeCount::TYPES, Counted::Perhaps),
            // No attribute, or one the file need not count.
            Reason::Group | Reason::Validation | Reason::NoValue => return,
            _ => (&[], Counted::Lost),
        };
        let (part, kinds) = if let Some(on) = &left.on {
            place(ex, on, seen)
        } else {
            let part = element_of(ex, own).and_then(|id| part_of(ex, id));
            (part, Kinds::new())
        };
        for &count in types {
            self.loosen(part, count, left.entity, values);
        }
        if sure == Counted::Perhaps {
            for &count in &kinds {
                self.loosen(part, count, left.entity, values);
            }
        } else if let (Some(part), 1) = (part, kinds.len()) {
            self.lost.extend(kinds.iter().map(|&count| (part, count)));
        }
        if seen.grouped.insert(left.entity) {
            self.group(ex, (left.entity, own, general), part, sure, groups, seen);
        }
    }

    /// Counts the attribute `entity` in its group, by its property `own` and that one's general
    /// one, and that group and those it is in among the groups of `part`.
    fn group(
        &mut self,
        ex: &Exchange,
        (entity, own, general): Association,
        part: Option<u64>,
        sure: Counted,
        groups: &Groups,
        seen: &mut Seen,
    ) {
        let mut above = self.above(ex, (entity, own, general), part, groups, seen, true);
        // Of two associations of one property the file may count one.
        let before = seen.properties.get(&own).copied();
        let again = before.is_some();
        seen.properties.entry(own).or_insert(above);
        if again && before != Some(above) {
            for of in [before.flatten(), above, part].into_iter().flatten() {
                self.tangled.entry(of).or_insert(entity);
            }
        }
        if let Some(group) = above {
            match sure {
                Counted::Read if !again => self.one(group, AttributeCount::InGroup),
                Counted::Lost => {
                    self.lost.insert((group, AttributeCount::InGroup));
                }
                _ => self.loosen(Some(group), AttributeCount::InGroup, entity, 1),
            }
        }
        while let Some(group) = above {
            if seen.steps >= ex.len() {
                self.cut = true;
                return;
            }
            seen.steps += 1;
            let defined = element_of(ex, group).is_some();
            if !seen.groups.insert((group, part.filter(|_| !defined))) {
                return;
            }
            match (part, sure) {
                (Some(part), Counted::Read) => self.one(part, AttributeCount::Groups),
                (Some(part), Counted::Lost) => {
                    self.lost.insert((part, AttributeCount::Groups));
                }
                (None, Counted::Lost) => {}
                _ => self.loosen(part, AttributeCount::Groups, entity, 1),
            }
            let general = groups.general.get(&group).copied();
            above = self.above(ex, (entity, group, general), part, groups, seen, false);
        }
    }

    /// The group that property `own` is in at `part`. Where the file names several, the first, and
    /// which of them has it is not certain: neither for the groups, if it is the attribute itself
    /// (`direct`), nor for how many the part has.
    fn above(
        &mut self,
        ex: &Exchange,
        (entity, own, general): Association,
        part: Option<u64>,
        groups: &Groups,
        seen: &mut Seen,
        direct: bool,
    ) -> Option<u64> {
        let mut all = groups
            .all(own, general)
            .map(|group| groups.at(ex, group, own, part));
        let first = all.next()?;
        for other in all {
            if seen.steps >= ex.len() {
                (self.cut, self.cut_tangled) = (true, true);
                break;
            }
            seen.steps += 1;
            if other != first {
                let two = [first, other].into_iter().filter(|_| direct);
                for of in two.chain(part) {
                    self.tangled.entry(of).or_insert(entity);
                }
            }
        }
        Some(first)
    }

    /// The groups' definitions.
    pub(super) const fn heads(&self) -> &BTreeSet<u64> {
        &self.heads
    }

    /// The outcome for `stated` attributes of `count`, of part or group `#of`. A number that is not
    /// the one found is no difference where attributes the file may count another way make up for
    /// it, unless the reader lost one of just that number.
    pub(super) fn judged(&self, of: u64, count: AttributeCount, stated: u64) -> Judged {
        let grouped = matches!(count, AttributeCount::Groups | AttributeCount::InGroup);
        if count == AttributeCount::Groups && self.cut {
            return Judged::Skipped(Why::TooMany);
        }
        let found = self.counts.get(&(of, count)).copied().unwrap_or(0);
        let differs = counted(stated, found);
        if stated == found {
            return differs;
        }
        if count == AttributeCount::InGroup && self.cut_tangled {
            return Judged::Skipped(Why::TooMany);
        }
        if let (true, Some(&entity)) = (grouped, self.tangled.get(&of)) {
            return Judged::Skipped(Why::Attribute { entity });
        }
        let loose = if stated < found {
            let whole = self.whole.get(&of);
            whole
                .filter(|_| count == AttributeCount::Real)
                .copied()
                .unwrap_or_default()
        } else if self.lost.contains(&(of, count)) {
            Loose::default()
        } else {
            let anywhere = self.anywhere.get(&count);
            let anywhere = anywhere.filter(|_| count != AttributeCount::InGroup);
            let mut loose = self.more.get(&(of, count)).copied().unwrap_or_default();
            if let Some(&Loose {
                values,
                first: Some(first),
            }) = anywhere
            {
                loose.add(first, values);
            }
            loose
        };
        match loose.first {
            Some(entity) if stated.abs_diff(found) <= loose.values => {
                Judged::Skipped(Why::Attribute { entity })
            }
            _ => differs,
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

/// The property that association `#id` gives a general one, and that one; `None`: it is no
/// association.
fn associated(ex: &Exchange, id: u64) -> Option<(u64, Option<u64>)> {
    let link = ex.get(id)?.record("GENERAL_PROPERTY_ASSOCIATION")?;
    let at = |k: usize| link.get(k).and_then(Param::as_ref_id);
    Some((at(3)?, at(2)))
}

/// The part in whose numbers an attribute on `on` is, if the file says it, and the numbers it may
/// be in by what it is on.
fn place(ex: &Exchange, on: &Place, seen: &mut Seen) -> (Option<u64>, Kinds) {
    match on {
        Place::Part(id) => (Some(*id), Kinds::from([AttributeCount::Part])),
        // At the part in which the occurrence is one, whichever level it is of.
        Place::Occurrence(id) => (holder(ex, *id), Kinds::from([AttributeCount::Instance])),
        Place::Shape {
            definition,
            aspect,
            items,
        } => (*definition, seen.element(ex, *aspect, items)),
        Place::Pmi { definition, .. } => (*definition, Kinds::from([AttributeCount::Pmi])),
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
        return Some(On::Part(id));
    }
    if is_occurrence(ex, id) {
        return Some(On::Occurrence(id));
    }
    // A shape is a PROPERTY_DEFINITION too, and says so where it is a complex instance.
    shape_of(ex, id).or_else(|| {
        let e = ex.get(id)?;
        let group = e.has("PROPERTY_DEFINITION") && !e.has("PRODUCT_DEFINITION_SHAPE");
        group.then_some(On::Group(id))
    })
}

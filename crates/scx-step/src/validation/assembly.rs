// Written for solidcorex. Apache-2.0.
//! What a file states of its assemblies and of the parts placed in them, against the placements
//! the reader made of it (the CAx-IF practice for geometric and assembly validation properties
//! 4.6, sections 5 and 7).
//!
//! - **Number of children.** An `assembly validation property` on the assembly's
//!   `PRODUCT_DEFINITION` with an `INTEGER_REPRESENTATION_ITEM` (written as a real number, `4.`)
//!   or a `VALUE_REPRESENTATION_ITEM` of a `COUNT_MEASURE`: the `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s
//!   that place something in it.
//! - **Notional solids centroid.** An `assembly validation property` on the assembly's
//!   `PRODUCT_DEFINITION_SHAPE` with a `CARTESIAN_POINT`: the mean, over the same occurrences, of
//!   the point (10, 10, 10) of what each places, in the assembly's frame. It needs no geometry,
//!   and a part placed wrong or turned wrong moves it.
//! - **Centroid of an instance.** A `geometric validation property` on the shape of an
//!   occurrence: the centre of all it places, in the frame of the assembly it is placed in.
//!
//! Each is of all that is placed, and compared only where all of it is in the tree: not where a
//! use of a part was left out of it ([`ProductTree::lacking_uses`]).

use std::collections::BTreeMap;

use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::Exchange;

use super::outcome::{Kind, Value, Why};
use super::sums::Moment;
use super::{
    Judged, Limits, Property, Sum, Totals, Unread, apart, count, counted, is_occurrence, item_name,
    point,
};
use crate::products::{LackingUses, LeftOutUse, ProductTree};

/// The name every assembly validation property carries.
pub(crate) const NAME: &str = "assembly validation property";

/// The coordinate, on each axis of what is placed, of its notional solid's centre.
const CENTRE: f64 = 10.0;

/// How far from square, or from one length, the images of a placement's axes may be, relatively,
/// for it to scale every area alike.
const SIMILAR: f64 = 1e-9;

/// What a file states of an assembly.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stated {
    /// Its number of children.
    Children(u64),
    /// Its notional solids centroid (mm), and the millimetres in the file's length unit there.
    Notional([f64; 3], f64),
}

/// The value item `#id` of `property`, an assembly validation property, states. An item with no
/// name of its own is what the representation is named.
pub(super) fn stated<'e>(
    ex: &'e Exchange,
    id: u64,
    property: &Property<'e>,
) -> Result<Stated, Unread<'e>> {
    let e = ex.get(id).ok_or(Unread::Value(Kind::Other))?;
    let name = match item_name(e) {
        name if name.trim().is_empty() => property.name,
        name => name,
    };
    let is = |wanted: Kind| name.trim().eq_ignore_ascii_case(wanted.item());
    if is(Kind::Children) {
        count(e)
            .map(Stated::Children)
            .ok_or(Unread::Value(Kind::Children))
    } else if is(Kind::NotionalCentre) || name.trim().eq_ignore_ascii_case(NOTIONAL_NAME) {
        // The representation's name, for a point with none of its own.
        let kind = Kind::NotionalCentre;
        let at = point(e, kind, property.length)?;
        let unit = property.length.ok_or(Unread::Unit(kind, None))?;
        Ok(Stated::Notional(at, unit))
    } else {
        Err(Unread::Name(name))
    }
}

/// The name of the representation of a notional solids centroid.
pub(crate) const NOTIONAL_NAME: &str = "notional solids centroid";

impl Stated {
    /// Which value it is.
    pub(super) const fn kind(self) -> Kind {
        match self {
            Self::Children(_) => Kind::Children,
            Self::Notional(..) => Kind::NotionalCentre,
        }
    }
}

/// The product tree a caller read, by what a file states values of.
pub(super) struct Placed<'a> {
    tree: &'a ProductTree,
    /// The instance each definition is looked at in: its first that has a place, else its first.
    parts: BTreeMap<u64, usize>,
    /// The same for each occurrence.
    occurrences: BTreeMap<u64, usize>,
    /// The instances placed in each instance, in order.
    children: Vec<Vec<usize>>,
    /// What is placed in each definition that is an assembly.
    assemblies: BTreeMap<u64, Assembly>,
    /// The uses left out of each instance.
    lacking: BTreeMap<usize, &'a LackingUses>,
}

/// What occurrences of the kind the practice counts place in an assembly.
struct Assembly {
    /// How many there are; `Err`: more than are in the tree.
    children: Result<u64, Why>,
    /// Their notional solids; `Err`: one has no place, or is not in the tree.
    notional: Result<Notional, Why>,
}

impl<'a> Placed<'a> {
    pub(super) fn new(ex: &Exchange, tree: &'a ProductTree) -> Self {
        let n = tree.instances.len();
        let mut out = Self {
            tree,
            parts: BTreeMap::new(),
            occurrences: BTreeMap::new(),
            children: vec![Vec::new(); n],
            assemblies: BTreeMap::new(),
            lacking: tree.lacking_uses.iter().map(|l| (l.instance, l)).collect(),
        };
        // The first with a place whose children are all in the tree, for what they are.
        let mut whole: BTreeMap<u64, usize> = BTreeMap::new();
        // Those with a place first, so that they are the ones kept.
        for placed in [true, false] {
            for (i, instance) in tree.instances.iter().enumerate() {
                if instance.world.placed().is_some() != placed {
                    continue;
                }
                if let Some(part) = tree.parts.get(instance.part) {
                    out.parts.entry(part.definition).or_insert(i);
                    if placed && out.lacking(i).and_then(|l| l.counted).is_none() {
                        whole.entry(part.definition).or_insert(i);
                    }
                }
                if let Some(by) = &instance.by {
                    out.occurrences.entry(by.entity).or_insert(i);
                }
            }
        }
        for (i, instance) in tree.instances.iter().enumerate() {
            // An instance stands after the one it is placed in; a tree made by hand that has it
            // otherwise could go round in circles.
            if let Some(list) = instance
                .parent
                .filter(|&p| p < i)
                .and_then(|p| out.children.get_mut(p))
            {
                list.push(i);
            }
        }
        out.assemblies = out
            .parts
            .iter()
            .filter_map(|(definition, i)| {
                let i = whole.get(definition).unwrap_or(i);
                Some((*definition, out.assembly(ex, *i)?))
            })
            .collect();
        out
    }

    /// The name of definition or occurrence `#id`.
    pub(super) fn name(&self, id: u64) -> Option<&'a str> {
        if let Some(i) = self.occurrences.get(&id) {
            let by = self.tree.instances.get(*i)?.by.as_ref()?;
            return Some(if by.name.trim().is_empty() {
                &by.id
            } else {
                &by.name
            });
        }
        let i = self.parts.get(&id)?;
        let part = self.tree.instances.get(*i)?.part;
        Some(&self.tree.parts.get(part)?.name)
    }

    /// The product tree.
    pub(super) const fn tree(&self) -> &'a ProductTree {
        self.tree
    }

    /// The definitions, in entity order, each with the instance it is looked at in.
    pub(super) fn parts(&self) -> impl Iterator<Item = (u64, usize)> {
        self.parts.iter().map(|(&definition, &i)| (definition, i))
    }

    /// The instance definition `#definition` is looked at in, and whether it is an assembly;
    /// `None` where it was not read.
    pub(super) fn part(&self, definition: u64) -> Option<(usize, bool)> {
        let i = *self.parts.get(&definition)?;
        Some((i, self.assemblies.contains_key(&definition)))
    }

    /// What was left out of the uses in instance `i`; `None` for nothing.
    fn lacking(&self, i: usize) -> Option<&'a LackingUses> {
        self.lacking.get(&i).copied()
    }

    /// The definitions that are assemblies, in entity order.
    pub(super) fn assemblies(&self) -> impl Iterator<Item = u64> {
        self.assemblies.keys().copied()
    }

    /// Instance `i` as an assembly; `None` when nothing the practice counts is placed in it.
    fn assembly(&self, ex: &Exchange, i: usize) -> Option<Assembly> {
        let lacks = self.lacking(i).and_then(|l| l.counted).map(Why::from);
        let (mut children, mut fault) = (0_u64, lacks);
        let (mut origins, mut diagonals) = (Moment::default(), Moment::default());
        for &c in self.children.get(i)? {
            let by = self.tree.instances.get(c).and_then(|i| i.by.as_ref());
            if !by.is_some_and(|by| is_occurrence(ex, by.entity)) {
                continue;
            }
            children += 1;
            match self.local(c) {
                Ok((local, error)) => {
                    let diagonal = local.apply_vec(Vec3::splat(1.0));
                    origins.point(local.translation_part().to_point(), error);
                    // Eight last places: more than the turn undone and the product take.
                    let error = 8.0 * f64::EPSILON * diagonal.length();
                    diagonals.point(diagonal.to_point(), error);
                }
                Err(why) => fault = fault.or(Some(why)),
            }
        }
        let mean = |sum: Moment| sum.centroid(Point3::ORIGIN);
        let notional = match (fault, mean(origins), mean(diagonals)) {
            (None, Some(origins), Some(diagonals)) => Ok(Notional { origins, diagonals }),
            (fault, ..) => Err(fault.unwrap_or(Why::NoChildren)),
        };
        (children > 0 || lacks.is_some()).then_some(Assembly {
            children: lacks.map_or(Ok(children), Err),
            notional,
        })
    }

    /// The map from the frame of what instance `i` places to that of the instance it is placed
    /// in, and how far its translation may be off, mm; `Err`: its occurrence (or that of an
    /// assembly above it) gives no place.
    ///
    /// The tree has places in the world alone. They are taken about the origin of the assembly
    /// before its turn is undone: far from the world's, the turn's rounding would count times that
    /// distance. What the place in the world was rounded by is lost, and is in the error.
    fn local(&self, i: usize) -> Result<(Affine, f64), Why> {
        let instance = self.tree.instances.get(i).ok_or(Why::NotRead)?;
        let by = instance.by.as_ref().ok_or(Why::NotRead)?.entity;
        let unplaced = Why::Unplaced { occurrence: by };
        let world = instance.world.placed().ok_or(unplaced)?;
        let parent = (instance.parent)
            .and_then(|p| self.tree.instances.get(p)?.world.placed())
            .ok_or(unplaced)?;
        let ([parent, moved], _) = Affine::recentred_pair(parent, world).map_err(|_| unplaced)?;
        let back = parent.inverse().ok_or(unplaced)?;
        let size = |m: &Affine| {
            let [x, y, z] = m.axis_lengths();
            Vec3::new(x, y, z).length()
        };
        // One last place of where it is in the world, and some of where it is from the assembly:
        // of its turn, of the subtraction, and of the turn undone.
        let from = moved.translation_part().length();
        let turned = 4.0 * size(&back) * size(&parent) * from;
        let error = f64::EPSILON * size(&back) * (world.translation_part().length() + turned);
        Ok((back * moved, error))
    }

    /// What the file states of definition `#definition` against what the reader placed in it.
    pub(super) fn judged(&self, definition: u64, stated: Stated, limits: &Limits) -> Judged {
        if !self.parts.contains_key(&definition) {
            return Judged::Skipped(Why::NotRead);
        }
        let assembly = self.assemblies.get(&definition);
        match stated {
            Stated::Children(stated) => match assembly.map_or(Ok(0), |a| a.children) {
                Ok(found) => counted(stated, found),
                Err(why) => Judged::Skipped(why),
            },
            Stated::Notional(stated, unit) => match assembly.map(|a| &a.notional) {
                Some(Ok(found)) => judged_notional(stated, unit, found, limits),
                Some(Err(why)) => Judged::Skipped(*why),
                None => Judged::Skipped(Why::NoChildren),
            },
        }
    }

    /// What the solids, or `sheets`, in and below each instance add up to, in its frame, when `own`
    /// has those of a definition's own bodies in its frame.
    pub(super) fn sums(&self, sheets: bool, mut own: impl FnMut(u64) -> Totals) -> Vec<Totals> {
        let instances = &self.tree.instances;
        let mut out = vec![Totals::Known(Sum::NONE); instances.len()];
        // What an instance places stands after it, so it has its sum when the instance needs it.
        for (i, instance) in instances.iter().enumerate().rev() {
            let part = self.tree.parts.get(instance.part);
            let mut total = part.map_or(Totals::Unknown(Why::NotRead), |p| own(p.definition));
            for &c in self.children.get(i).map_or(&[][..], Vec::as_slice) {
                let Totals::Known(sum) = total else { break };
                total = match self.moved(c, &out) {
                    Totals::Known(more) => Totals::Known(sum.and(&more)),
                    unknown @ Totals::Unknown(_) => unknown,
                };
            }
            let lacks = self.lacking(i);
            let lacks = lacks.and_then(|l| if sheets { l.sheets } else { l.solids });
            if let (Totals::Known(_), Some(lacks)) = (total, lacks) {
                total = Totals::Unknown(lacks.into());
            }
            if let Some(slot) = out.get_mut(i) {
                *slot = total;
            }
        }
        out
    }

    /// What occurrence `#occurrence` places adds up to in the frame of the assembly it is in
    /// (`sums`: [`Self::sums`]).
    pub(super) fn of_occurrence(&self, occurrence: u64, sums: &[Totals]) -> Totals {
        match self.occurrences.get(&occurrence) {
            Some(&i) => self.moved(i, sums),
            None => Totals::Unknown(Why::NotRead),
        }
    }

    /// The sum of instance `i` in the frame it is placed in.
    fn moved(&self, i: usize, sums: &[Totals]) -> Totals {
        let Some(&Totals::Known(sum)) = sums.get(i) else {
            return sums
                .get(i)
                .copied()
                .unwrap_or(Totals::Unknown(Why::NotRead));
        };
        // Nothing there: where it is does not matter.
        if !sum.any {
            return Totals::Known(sum);
        }
        let local = match self.local(i) {
            Ok((local, _)) => local,
            Err(why) => return Totals::Unknown(why),
        };
        let by = self.tree.instances.get(i).and_then(|i| i.by.as_ref());
        match (sum.moved(&local), by) {
            (Some(sum), _) => Totals::Known(sum),
            (None, Some(by)) => Totals::Unknown(Why::Stretched {
                occurrence: by.entity,
            }),
            (None, None) => Totals::Unknown(Why::NotRead),
        }
    }

    /// The definitions with an instance at or below one that an occurrence in `occurrences`
    /// places.
    pub(super) fn below(&self, occurrences: &[u64]) -> Vec<u64> {
        let mut wanted = vec![false; self.tree.instances.len()];
        for o in occurrences {
            if let Some(w) = self.occurrences.get(o).and_then(|&i| wanted.get_mut(i)) {
                *w = true;
            }
        }
        let mut out = Vec::new();
        for i in 0..wanted.len() {
            if wanted.get(i) != Some(&true) {
                continue;
            }
            let part = self.tree.instances.get(i).map(|i| i.part);
            if let Some(part) = part.and_then(|p| self.tree.parts.get(p)) {
                out.push(part.definition);
            }
            for &c in self.children.get(i).map_or(&[][..], Vec::as_slice) {
                if let Some(w) = wanted.get_mut(c) {
                    *w = true;
                }
            }
        }
        out
    }
}

impl From<LeftOutUse> for Why {
    fn from(left_out: LeftOutUse) -> Self {
        let LeftOutUse { occurrence, why } = left_out;
        Self::UseLeftOut { occurrence, why }
    }
}

impl Sum {
    /// These bodies moved by `map`; `None` for a map that does not scale every direction alike,
    /// which gives no area from the area alone.
    fn moved(&self, map: &Affine) -> Option<Self> {
        let [x, y, z] = map.axis_lengths();
        let scale = (x + y + z) / 3.0;
        let even = |l: f64| (l - scale).abs() <= SIMILAR * scale;
        let square = |a: Vec3, b: Vec3| a.dot(b).abs() <= SIMILAR * scale * scale;
        let (ax, ay, az) = (map.x_axis(), map.y_axis(), map.z_axis());
        if !(map.is_finite() && scale > 0.0 && even(x) && even(y) && even(z))
            || !(square(ax, ay) && square(ay, az) && square(az, ax))
        {
            return None;
        }
        let (by_area, by_volume) = (scale * scale, scale * scale * scale);
        let centre = |sum: [f64; 3], w: f64, by: f64| {
            let [x, y, z] = sum;
            let moved = map.apply_vec(Vec3::new(x, y, z)) + map.translation_part() * w;
            [moved.x * by, moved.y * by, moved.z * by]
        };
        Some(Self {
            volume: self.volume * by_volume,
            area: self.area * by_area,
            by_volume: centre(self.by_volume, self.volume, by_volume),
            by_area: centre(self.by_area, self.area, by_area),
            ..*self
        })
    }
}

/// The means over an assembly's children, in its frame (mm), of the origin of what each places
/// and of the vector (1, 1, 1) of its axes, each with how far it may be off: a notional solid's
/// centre is some way along it.
struct Notional {
    origins: ([f64; 3], f64),
    diagonals: ([f64; 3], f64),
}

/// A notional solids centroid against the children's. The practice gives the notional solid no
/// unit: a file in inches may mean ten of them, or 10 mm, and the centroid is right when it is
/// so for either: each has the limit for its own distance from the origin. The nearer of the two
/// is said where neither holds. How far the children's may be off by rounding is allowed beside
/// the limit.
fn judged_notional(stated: [f64; 3], unit: f64, found: &Notional, limits: &Limits) -> Judged {
    let ((origin, off), (diagonal, turned)) = (found.origins, found.diagonals);
    let at = |centre: f64| {
        let (o, d) = (Vec3::from(origin), Vec3::from(diagonal) * centre);
        let rounding = f64::EPSILON * (o.length() + d.length());
        let c = (o + d).to_array();
        // No number, or one past all: no allowance, and not one for everything.
        let error = Some(off + turned * centre + rounding).filter(|e| e.is_finite());
        (apart(stated, c) - error.unwrap_or(0.0), c)
    };
    let (mm, own) = (at(CENTRE), at(CENTRE * unit));
    let holds = |(distance, found)| limits.notional.holds(distance, apart(found, [0.0; 3]));
    if holds(mm) || holds(own) {
        return Judged::Matches;
    }
    let (_, found) = if own.0 < mm.0 { own } else { mm };
    Judged::Off {
        stated: Value::Point(stated),
        found: Value::Point(found),
    }
}

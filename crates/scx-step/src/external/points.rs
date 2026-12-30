// Written for solidcorex. Apache-2.0.
//! Part 21 deliveries whose REFERENCE entries supply Cartesian points, directions or placements
//! (issue 931).
//!
//! Neither a point nor a direction has references of its own. Point coordinates take their
//! units from the representation using them. Direction ratios are dimensionless. An
//! `AXIS2_PLACEMENT_3D` or `AXIS1_PLACEMENT` names a point and directions by the numbers of its
//! own file. They are looked up there and copied with it, under numbers the root has nowhere.
//! Copying an arbitrary entity could bind its references to unrelated local records.
//!
//! ```
//! use std::collections::BTreeMap;
//! use scx_num::budget::{Budget, Stop};
//! use scx_p21::Exchange;
//! use scx_step::external::points::{Delivery, Unbound};
//! use scx_step::{ReadOptions, read};
//!
//! fn read_pair(root: &Exchange, points: &Exchange, stop: &Stop) -> Result<(), Unbound> {
//!     let files = BTreeMap::from([("root.stp", root), ("part.stp", points)]);
//!     if let Some(delivery) = Delivery::new("root.stp", files) {
//!         let bound = delivery.bind_points(&mut Budget::new(1 << 24), stop)?;
//!         // Keep the findings even if reading the model itself fails.
//!         let _model = read(&bound.exchange, &ReadOptions::default());
//!     }
//!     Ok(())
//! }
//! ```
//!
//! # Work
//!
//! The caller chooses the files, and with them their number: the size of each is bounded as it is
//! parsed ([`scx_p21::Limits`]).
//!
//! - **Indexing**, once: [`Delivery::new`] goes through the two link sections of each file, sorts
//!   the ids of a file put together from several DATA sections, and finds the root's key, as
//!   [`links::Resolver`] says. It has no budget and no stop.
//! - **Binding**: each call pays before it reads. A unit is for a local name or one that a
//!   placement gives (at most [`links::MAX_HOPS`] links, which compare numbers alone), a section or
//!   a record looked at,
//!   or 32 parts of what is copied: a parameter at any depth, or up to 64 bytes of a text or a
//!   keyword, the header, the anchors and the names of the targets included. The stop is asked for
//!   at each payment. Memory is taken only for what is paid.

use core::fmt;
use std::collections::BTreeMap;

use scx_num::budget::{Budget, Exhausted, Stop, Stopped};
use scx_num::error::ErrorKind;
use scx_p21::exchange::Record;
use scx_p21::{DataSection, Exchange, Instance, Param, links};

/// One member to read and the caller's index of supplied exchanges.
pub struct Delivery<'a> {
    exchange: &'a Exchange,
    root: links::Root<'a>,
}

/// A working copy for [`crate::read()`] or [`crate::import()`], with the findings for this member.
#[derive(Debug)]
#[must_use]
pub struct Bound<'a> {
    /// Local DATA with the supplied definitions at their local REFERENCE numbers.
    /// No source signature or REFERENCE section is carried into this copy.
    pub exchange: Exchange,
    /// One per failed local name, in id order.
    pub findings: Vec<Finding<'a>>,
}

/// Where a reference failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding<'a> {
    /// REFERENCE id in the root.
    pub source: u64,
    /// Document at the failed step.
    pub document: &'a str,
    /// Id there: of a placement's point or direction, where that is what failed.
    pub id: u64,
    /// Why the target was left out.
    pub problem: Problem<'a>,
}

impl<'a> Finding<'a> {
    /// What is wrong with `target`.
    const fn of(source: u64, target: &links::Target<'a>, problem: Problem<'a>) -> Self {
        Self {
            source,
            document: target.document,
            id: target.id,
            problem,
        }
    }

    /// The lookup `f` failed.
    const fn unlinked(source: u64, f: links::Finding<'a>) -> Self {
        Self {
            source,
            document: f.document,
            id: f.id,
            problem: Problem::Link(f.problem),
        }
    }
}

/// Why a target could not be supplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem<'a> {
    /// The Part 21 lookup failed.
    Link(links::Problem<'a>),
    /// The target is of this type, which the chosen binding does not accept.
    WrongType(&'a str),
    /// Something other than a name and one to three finite coordinates.
    InvalidPoint,
    /// The direction lacks a name or one to three finite ratios, or every ratio is zero.
    InvalidDirection,
    /// The placement has something other than a name, the number of its point and, each may be
    /// left out, those of its directions.
    InvalidPlacement,
    /// Copying the name would pass [`super::MAX_EXTERNAL_TEXT`] bytes of target names.
    NameLimit,
    /// The root's numbers go so high that none is left for what a placement names.
    NumberLimit,
}

/// Why binding ended without a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unbound {
    /// The budget ran out.
    Exhausted(Exhausted),
    /// The caller stopped it.
    Stopped(Stopped),
}

impl Unbound {
    /// The class of the cause (01 §5).
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::Exhausted(e) => e.kind(),
            Self::Stopped(e) => e.kind(),
        }
    }

    /// The stable name of the cause.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Exhausted(e) => e.name(),
            Self::Stopped(e) => e.name(),
        }
    }
}

impl fmt::Display for Unbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exhausted(e) => e.fmt(f),
            Self::Stopped(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Unbound {}

impl From<Exhausted> for Unbound {
    fn from(e: Exhausted) -> Self {
        Self::Exhausted(e)
    }
}

impl From<Stopped> for Unbound {
    fn from(e: Stopped) -> Self {
        Self::Stopped(e)
    }
}

/// The parts of what is copied that one unit of the budget pays for.
const PARTS_PER_UNIT: u64 = 32;

/// The bytes of a text that are one part.
const BYTES_PER_PART: usize = 64;

/// What is about to be read (the tests count them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Source,
    Record,
    Param,
    /// So many bytes, to be copied.
    Text(usize),
}

/// Pays for what is read and copied, before it is.
struct Meter<'b, F> {
    budget: &'b mut Budget,
    stop: &'b Stop,
    /// Parts paid for and not yet read.
    paid: u64,
    /// The highest number that a parameter read so far names.
    named: u64,
    seen: F,
}

impl<F: FnMut(Seen)> Meter<'_, F> {
    fn pay(&mut self, units: u64) -> Result<(), Unbound> {
        self.stop.check()?;
        Ok(self.budget.charge(units)?)
    }

    fn parts(&mut self, parts: u64) -> Result<(), Unbound> {
        if let Some(more) = parts.checked_sub(self.paid).filter(|more| *more > 0) {
            let units = more.div_ceil(PARTS_PER_UNIT);
            self.pay(units)?;
            self.paid += units * PARTS_PER_UNIT;
        }
        self.paid -= parts;
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), Unbound> {
        self.parts(text.len().div_ceil(BYTES_PER_PART) as u64)?;
        (self.seen)(Seen::Text(text.len()));
        Ok(())
    }

    fn params(&mut self, params: &[Param]) -> Result<(), Unbound> {
        for p in params {
            self.parts(1)?;
            (self.seen)(Seen::Param);
            match p {
                Param::List(list) => self.params(list)?,
                Param::Typed { name, value } => {
                    self.text(name)?;
                    self.params(core::slice::from_ref(value))?;
                }
                Param::Str(text) | Param::Enum(text) | Param::Binary(text) => self.text(text)?,
                Param::Ref(id) => self.named = self.named.max(*id),
                _ => {}
            }
        }
        Ok(())
    }

    fn records(&mut self, records: &[Record]) -> Result<(), Unbound> {
        for r in records {
            self.pay(1)?;
            (self.seen)(Seen::Record);
            self.text(&r.name)?;
            self.params(&r.params)?;
        }
        Ok(())
    }
}

/// Only points are moved by the writer's `into_point_files`.
pub(crate) fn point_name(instance: &Instance) -> Option<&str> {
    Targets::Points.name(instance).ok()
}

#[derive(Clone, Copy)]
enum Targets {
    Points,
    /// What a placement names as an axis.
    Directions,
    PointsAndDirections,
    /// Points, directions, and placements with those they name.
    Placements,
}

impl Targets {
    // Check the whole record, including that it has no foreign ids. Do not copy
    // arbitrary extra parameters or typed wrappers once per use of the same anchor.
    fn name(self, instance: &Instance) -> Result<&str, Problem<'_>> {
        let invalid = match instance.name() {
            "CARTESIAN_POINT" if !matches!(self, Self::Directions) => Problem::InvalidPoint,
            "DIRECTION" if !matches!(self, Self::Points) => Problem::InvalidDirection,
            other => return Err(Problem::WrongType(other)),
        };
        let [Param::Str(name), Param::List(values)] = instance.params() else {
            return Err(invalid);
        };
        if instance.is_complex() || !(1..=3).contains(&values.len()) {
            return Err(invalid);
        }
        let mut nonzero = false;
        for value in values {
            if !matches!(value, Param::Int(_) | Param::Real(_)) {
                return Err(invalid);
            }
            nonzero |= value.as_f64().ok_or(invalid)? != 0.0;
        }
        if instance.name() == "DIRECTION" && !nonzero {
            return Err(Problem::InvalidDirection);
        }
        Ok(name)
    }
}

/// A placement and what it names, checked and paid for, still under the numbers of its file.
struct Placed<'a> {
    /// The local name it goes under.
    source: u64,
    target: links::Target<'a>,
    /// Its point and the directions it gives, in the order of its parameters.
    parts: Vec<&'a Instance>,
}

impl Placed<'_> {
    /// Its copy and those of its parts, which take the numbers after `last`; none if there are
    /// not enough.
    fn copies(&self, last: &mut u64) -> Option<Vec<(u64, Instance)>> {
        let mut next = *last;
        let mut copies = Vec::with_capacity(self.parts.len() + 1);
        let mut params = self.target.instance.params().to_vec();
        let refs = params.iter_mut().filter(|p| matches!(p, Param::Ref(_)));
        for (p, part) in refs.zip(&self.parts) {
            next = next.checked_add(1)?;
            *p = Param::Ref(next);
            copies.push((next, (*part).clone()));
        }
        let own = Instance::simple(self.target.instance.name(), params);
        copies.push((self.source, own));
        *last = next;
        Some(copies)
    }
}

/// Whether `instance` is one of the placements that are copied with what they name.
fn is_placement(instance: &Instance) -> bool {
    matches!(instance.name(), "AXIS2_PLACEMENT_3D" | "AXIS1_PLACEMENT")
}

/// The name of a placement and the numbers of its point and of the directions it gives.
fn placement(instance: &Instance) -> Result<(&str, Vec<u64>), Problem<'_>> {
    let axes = if instance.name() == "AXIS1_PLACEMENT" {
        1
    } else {
        2
    };
    let [Param::Str(name), Param::Ref(point), directions @ ..] = instance.params() else {
        return Err(Problem::InvalidPlacement);
    };
    if instance.is_complex() || directions.len() != axes {
        return Err(Problem::InvalidPlacement);
    }
    let mut ids = vec![*point];
    for direction in directions {
        match direction {
            Param::Ref(id) => ids.push(*id),
            Param::Unset => {}
            _ => return Err(Problem::InvalidPlacement),
        }
    }
    Ok((name, ids))
}

impl<'a> Delivery<'a> {
    /// Index the supplied files once. None if the caller did not supply the root.
    /// Names match exactly, also in case, so `Part.stp` and `part.stp` are two files. Nothing is
    /// opened and no path is interpreted. The map holds one exchange for a name: a caller with
    /// two files of one name decides which is meant before it hands them in.
    pub fn new(name: &'a str, files: BTreeMap<&'a str, &'a Exchange>) -> Option<Self> {
        let exchange = *files.get(name)?;
        let root = links::Resolver::new(files).into_root(name)?;
        Some(Self { exchange, root })
    }

    /// Take each entity reference of the root as a point. Use only for deliveries
    /// with this convention, such as [`crate::write::Written::into_point_files`].
    /// The original exchanges retain the links and any signatures.
    ///
    /// One [`links::Resolver::resolve`] per distinct local name. Only the root and the
    /// points are copied (the [module](self)'s Work).
    ///
    /// # Errors
    ///
    /// [`Unbound`]: `budget` ran out or `stop` was set. What fails for one reference alone is a
    /// [`Finding`].
    pub fn bind_points(&self, budget: &mut Budget, stop: &Stop) -> Result<Bound<'_>, Unbound> {
        self.bind(Targets::Points, budget, stop, |_| ())
    }

    /// Like [`Self::bind_points`], also accepting simple `DIRECTION` records. Ratios are
    /// copied as written. The reader checks the type at each use, so a direction in
    /// place of a point still fails there. For point-only deliveries use [`Self::bind_points`]
    /// to report such a target as a [`Finding`] before reading the model.
    ///
    /// # Errors
    ///
    /// [`Unbound`] if the budget runs out or the caller asks to stop.
    pub fn bind_points_and_directions(
        &self,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Result<Bound<'_>, Unbound> {
        self.bind(Targets::PointsAndDirections, budget, stop, |_| ())
    }

    /// Like [`Self::bind_points_and_directions`], also accepting simple `AXIS2_PLACEMENT_3D` and
    /// `AXIS1_PLACEMENT` records with the point and the directions they name.
    ///
    /// Those are looked up in the file that holds the placement, on through its own REFERENCE
    /// section where that gives them, and copied under numbers above all that the root has or
    /// names. A number of the other file is never looked up in the root. Each reference has its own
    /// copy, which the budget pays for. If one of them is missing or wrong, the placement is left
    /// out whole, with one [`Finding`] for the first that is.
    ///
    /// # Errors
    ///
    /// [`Unbound`] if the budget runs out or the caller asks to stop.
    pub fn bind_placements(&self, budget: &mut Budget, stop: &Stop) -> Result<Bound<'_>, Unbound> {
        self.bind(Targets::Placements, budget, stop, |_| ())
    }

    /// The placement `target`, given under `source`, with the point and the directions it names:
    /// looked up from its own file at `site`, checked and paid for, all their names within `left`.
    /// What fails first otherwise.
    fn placed<F: FnMut(Seen)>(
        &self,
        source: u64,
        (target, site): (links::Target<'a>, links::Site),
        left: &mut usize,
        meter: &mut Meter<'_, F>,
    ) -> Result<Result<Placed<'a>, Finding<'_>>, Unbound> {
        let instance = target.instance;
        let mut after = *left;
        let mut take = |name: &str| {
            after = after.checked_sub(name.len()).ok_or(Problem::NameLimit)?;
            Ok(())
        };
        let ids = match placement(instance).and_then(|(name, ids)| take(name).map(|()| ids)) {
            Ok(ids) => ids,
            Err(problem) => return Ok(Err(Finding::of(source, &target, problem))),
        };
        let mut parts = Vec::with_capacity(ids.len());
        for (k, id) in ids.into_iter().enumerate() {
            meter.pay(1)?;
            (meter.seen)(Seen::Source);
            let part = match self.root.resolve_at(site, id) {
                Ok(part) => part,
                Err(f) => return Ok(Err(Finding::unlinked(source, f))),
            };
            let kind = match k {
                0 => Targets::Points,
                _ => Targets::Directions,
            };
            if let Err(problem) = kind.name(part.instance).and_then(&mut take) {
                return Ok(Err(Finding::of(source, &part, problem)));
            }
            meter.records(part.instance.records())?;
            parts.push(part.instance);
        }
        meter.records(instance.records())?;
        *left = after;
        Ok(Ok(Placed {
            source,
            target,
            parts,
        }))
    }

    /// Bind the chosen targets, telling `seen` what is about to be read.
    fn bind(
        &self,
        targets: Targets,
        budget: &mut Budget,
        stop: &Stop,
        seen: impl FnMut(Seen),
    ) -> Result<Bound<'_>, Unbound> {
        stop.check()?;
        let mut meter = Meter {
            budget,
            stop,
            paid: 0,
            named: 0,
            seen,
        };
        let mut findings = Vec::new();
        let mut supplied = Vec::new();
        let mut placed = Vec::new();
        let mut left = super::MAX_EXTERNAL_TEXT;
        for source in self.root.ids() {
            meter.pay(1)?;
            (meter.seen)(Seen::Source);
            let (target, site) = match self.root.find(source) {
                Ok(found) => found,
                Err(f) => {
                    findings.push(Finding::unlinked(source, f));
                    continue;
                }
            };
            let instance = target.instance;
            if matches!(targets, Targets::Placements) && is_placement(instance) {
                match self.placed(source, (target, site), &mut left, &mut meter)? {
                    Ok(p) => placed.push(p),
                    Err(finding) => findings.push(finding),
                }
                continue;
            }
            let problem = match targets.name(instance) {
                Ok(name) if name.len() <= left => {
                    left -= name.len();
                    meter.records(instance.records())?;
                    supplied.push((source, instance.clone()));
                    continue;
                }
                Ok(_) => Problem::NameLimit,
                Err(problem) => problem,
            };
            findings.push(Finding::of(source, &target, problem));
        }

        // A name given by both DATA and REFERENCE is ambiguous. Keep neither
        // definition, or the ordinary import would silently use the local one.
        let mut sections = Vec::new();
        let mut last = self.root.ids().last().unwrap_or(0);
        for section in &self.exchange.sections {
            meter.pay(1)?;
            meter.params(section.params.as_deref().unwrap_or_default())?;
            let mut local = Vec::new();
            for (id, instance) in section.instances() {
                // Looking whether it stays.
                meter.pay(1)?;
                last = last.max(*id);
                if !self.root.gives(*id) {
                    meter.records(instance.records())?;
                    local.push((*id, instance.clone()));
                }
            }
            sections.push(DataSection::new(section.params.clone(), local).0);
        }
        meter.records(&self.exchange.header.records)?;
        meter.text(self.exchange.anchor.as_deref().unwrap_or_default())?;
        if !placed.is_empty() {
            // A record or an anchor may name a number that nothing has. It must not come to name
            // a copy.
            let anchors = links::anchors(self.exchange).filter_map(|a| a.id);
            last = anchors.fold(last.max(meter.named), u64::max);
        }
        for p in &placed {
            match p.copies(&mut last) {
                Some(copies) => supplied.extend(copies),
                None => findings.push(Finding::of(p.source, &p.target, Problem::NumberLimit)),
            }
        }
        if !supplied.is_empty() {
            sections.push(DataSection::new(None, supplied).0);
        }
        // Those of the numbers came last.
        findings.sort_by_key(|f| f.source);
        let exchange = Exchange {
            sections: sections.into(),
            header: self.exchange.header.clone(),
            anchor: self.exchange.anchor.clone(),
            ends_early: self.exchange.ends_early,
            ..Exchange::default()
        };
        Ok(Bound { exchange, findings })
    }
}

#[cfg(test)]
mod tests;

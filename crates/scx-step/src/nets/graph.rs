// Written for solidcorex (scx#561). Apache-2.0.
//! The unused records of a file, and what each holds.
//!
//! A record holds what it refers to, and the links that say something about it
//! ([`Links`]). The anchors are in no net, so nothing goes through them. A net is
//! what its root holds, and a root is what nothing holds.
//!
//! The records are numbered in the order of their ids; a number is a place in [`Graph::records`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use scx_num::hash::FixedState;
use scx_p21::protocol::Ap242Edition;
use scx_p21::{Exchange, Instance, Param};

use super::about::Links;
use super::anchors::item;
use super::{Anchor, Limit, Limits, Net, editions};
use crate::read::Whole;
use crate::unused::{Group, Kinds, refs};

/// How the import reports a record.
#[derive(Clone, Copy)]
struct Reported<'a> {
    group: Group<'a>,
    /// Whether the report counts it, and not as part of another.
    counted: bool,
}

pub(super) struct Graph<'a> {
    kinds: &'a Kinds<'a>,
    records: Vec<(u64, &'a Instance)>,
    /// The unused records, by number.
    reported: HashMap<u32, Reported<'a>, FixedState>,
    /// The name of each group among them, which all its nets share.
    names: BTreeMap<Group<'a>, Arc<str>>,
    /// The anchors by entity id, without the items of the bodies.
    anchors: BTreeMap<u64, Anchor>,
    /// What the bodies of the read are made of, by entity id: their items among them.
    bodies: HashSet<u64, FixedState>,
    /// What the import took, or what that is made of, by number: it holds no net.
    taken: HashSet<u32, FixedState>,
    /// The links about each record, by number.
    links: HashMap<u32, Vec<u32>, FixedState>,
}

impl<'a> Graph<'a> {
    pub(super) fn new(
        ex: &'a Exchange,
        kinds: &'a Kinds<'a>,
        whole: &Whole,
        unused: Vec<(u64, Group<'a>)>,
        used: &HashSet<u64, FixedState>,
        mut anchors: BTreeMap<u64, Anchor>,
    ) -> Self {
        let held = kinds.held(&unused, used);
        let read = &whole.read;
        let bodies = read.bodies.iter().chain(&read.layers).map(|b| b.entity);
        let mut graph = Self {
            kinds,
            records: ex.in_id_order().iter().collect(),
            reported: HashMap::with_hasher(FixedState),
            names: BTreeMap::new(),
            anchors: BTreeMap::new(),
            bodies: kinds.made_of(bodies),
            taken: HashSet::with_hasher(FixedState),
            links: HashMap::with_hasher(FixedState),
        };
        for (id, group) in unused {
            anchors.remove(&id);
            graph.bodies.remove(&id);
            let name = || group.name().into();
            graph.names.entry(group).or_insert_with(name);
            if let Some(at) = graph.number(id) {
                let counted = !held.contains_key(&id);
                graph.reported.insert(at, Reported { group, counted });
            }
        }
        graph.anchors = anchors;
        let taken = &whole.taken;
        let ids = taken.bodies.iter().chain(&taken.meshes);
        let ids = ids.chain(&taken.layers).chain(&taken.files).chain(used);
        let numbers: Vec<u32> = ids.filter_map(|id| graph.number(*id)).collect();
        graph.taken.extend(numbers);
        graph.link();
        graph
    }

    /// Fills [`Self::links`]. A link that is itself unused goes only with a record that is in a net
    /// without it: else what two of them are about, a shape aspect say, would make them one net.
    fn link(&mut self) {
        let kinds = Links::new();
        let mut links: HashMap<u32, Vec<u32>, FixedState> = HashMap::with_hasher(FixedState);
        let mut unused = Vec::new();
        for (link, (id, e)) in (0..).zip(&self.records) {
            if self.anchor_of(*id, e).is_some() {
                continue;
            }
            for to in kinds.about(e).flat_map(refs) {
                if let To::Record(at) = self.to(to) {
                    if !self.reported.contains_key(&link) {
                        links.entry(at).or_default().push(link);
                    } else if at != link {
                        unused.push((at, link));
                    }
                }
            }
        }
        self.links = links;
        if unused.is_empty() {
            return;
        }
        let (parts, state) = self.components();
        for (at, link) in unused {
            if let Some(State::In(part)) = state.get(at as usize)
                && parts.get(*part as usize).is_some_and(|p| p.reaches)
            {
                self.links.entry(at).or_default().push(link);
            }
        }
    }

    fn number(&self, id: u64) -> Option<u32> {
        let at = self.records.binary_search_by_key(&id, |(id, _)| *id).ok()?;
        u32::try_from(at).ok()
    }

    fn record(&self, at: u32) -> Option<(u64, &'a Instance)> {
        self.records.get(at as usize).copied()
    }

    /// The entity id of the record `at`.
    pub(super) fn id(&self, at: u32) -> u64 {
        self.record(at).map_or(0, |(id, _)| id)
    }

    /// The anchor `#id`, if it is one.
    pub(super) fn anchor(&self, id: u64) -> Option<Anchor> {
        let (_, e) = self.record(self.number(id)?)?;
        self.anchor_of(id, e)
    }

    fn anchor_of(&self, id: u64, e: &Instance) -> Option<Anchor> {
        let known = self.anchors.get(&id).copied();
        known.or_else(|| self.bodies.contains(&id).then(|| item(e, id)).flatten())
    }

    /// What a reference to `#id` leads to.
    fn to(&self, id: u64) -> To {
        let at = self.number(id);
        match at.and_then(|at| Some((at, self.record(at)?.1))) {
            None => To::Missing(id),
            Some((_, e)) if self.anchor_of(id, e).is_some() => To::Anchor(id),
            Some((at, _)) => To::Record(at),
        }
    }

    /// What the record `at` holds: all it refers to, and the links about it.
    fn holds(&self, at: u32) -> impl Iterator<Item = To> {
        let records = self.record(at).map_or(&[][..], |(_, e)| e.records());
        let refers = records.iter().flat_map(|r| &r.params).flat_map(refs);
        let links = self.links.get(&at).into_iter().flatten();
        refers
            .map(|id| self.to(id))
            .chain(links.map(|link| To::Record(*link)))
    }

    /// The roots, by number, ascending: one for each group of records that hold one another and
    /// that nothing else holds, where it holds an unused record.
    pub(super) fn roots(&self) -> Vec<u32> {
        let (parts, _) = self.components();
        let roots = parts.iter().filter(|p| p.reaches && !p.held);
        let mut roots: Vec<u32> = roots.map(|p| p.first).collect();
        roots.sort_unstable();
        roots
    }

    /// The groups of records that hold one another, and which each record is in: those that a net
    /// can start at, and what they hold.
    ///
    /// Tarjan's search for the strongly connected components: a component is closed after all it
    /// leads to, so whether it holds an unused record is known then.
    fn components(&self) -> (Vec<Component>, Vec<State>) {
        let mut parts: Vec<Component> = Vec::new();
        let mut state = vec![State::Unmet; self.records.len()];
        let mut met = 0;
        // The records met and not in a component yet, and those that are being gone through.
        let mut loose: Vec<u32> = Vec::new();
        let mut open: Vec<Step> = Vec::new();
        for start in (0..).take(self.records.len()) {
            let reported = self.reported.contains_key(&start);
            let known = matches!(state.get(start as usize), Some(State::Unmet));
            let holds = || !self.taken.contains(&start) && self.anchor(self.id(start)).is_none();
            if !known || !(reported || holds()) {
                continue;
            }
            let mut next = Some(start);
            loop {
                if let Some(at) = next.take() {
                    if let Some(s) = state.get_mut(at as usize) {
                        *s = State::Loose(met);
                    }
                    loose.push(at);
                    let to = self.holds(at).filter_map(|to| match to {
                        To::Record(at) => Some(at),
                        _ => None,
                    });
                    let to: Vec<u32> = to.collect();
                    open.push(Step {
                        at,
                        met,
                        low: met,
                        reaches: self.reported.contains_key(&at),
                        to: to.into_iter(),
                    });
                    met += 1;
                }
                let Some(step) = open.last_mut() else { break };
                match step.to.next() {
                    Some(to) => match state.get(to as usize) {
                        Some(State::Unmet) => next = Some(to),
                        Some(State::Loose(other)) => step.low = step.low.min(*other),
                        Some(State::In(part)) => {
                            if let Some(part) = parts.get_mut(*part as usize) {
                                part.held = true;
                                step.reaches |= part.reaches;
                            }
                        }
                        None => {}
                    },
                    None => {
                        let (at, low, reaches) = (step.at, step.low, step.reaches);
                        let closed = low == step.met;
                        open.pop();
                        if closed {
                            let part = u32::try_from(parts.len()).unwrap_or(u32::MAX);
                            let from = loose.iter().rposition(|l| *l == at).unwrap_or(0);
                            let mut first = (true, at);
                            for member in loose.drain(from..) {
                                if let Some(s) = state.get_mut(member as usize) {
                                    *s = State::In(part);
                                }
                                let counted = self.reported.get(&member).is_some_and(|r| r.counted);
                                first = first.min((!counted, member));
                            }
                            parts.push(Component {
                                first: first.1,
                                held: !open.is_empty(),
                                reaches,
                            });
                        }
                        if let Some(up) = open.last_mut() {
                            up.reaches |= reaches;
                            if !closed {
                                up.low = up.low.min(low);
                            }
                        }
                    }
                }
            }
        }
        (parts, state)
    }

    /// The net of the record `root`, where `room` has room for it.
    pub(super) fn net(&self, root: u32, room: &mut Room) -> Result<Net, Limit> {
        if room.nets == 0 {
            return Err(Limit::Nets);
        }
        let mut records = BTreeSet::from([root]);
        let mut anchors = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut new = Vec::new();
        let mut bytes = 0;
        let mut open = vec![root];
        while let Some(at) = open.pop() {
            if records.len() > room.records {
                return Err(Limit::Records);
            }
            if !room.given.contains(&at) {
                bytes += self.record(at).map_or(0, |(_, e)| size(e));
                if bytes > room.bytes {
                    return Err(Limit::Bytes);
                }
                new.push(at);
            }
            for to in self.holds(at) {
                if room.references == 0 {
                    return Err(Limit::Records);
                }
                room.references -= 1;
                match to {
                    To::Record(to) => {
                        if records.insert(to) {
                            open.push(to);
                        }
                    }
                    To::Anchor(id) => {
                        anchors.insert(id);
                    }
                    To::Missing(id) => {
                        missing.insert(id);
                    }
                }
            }
        }
        room.nets -= 1;
        room.records -= records.len();
        room.bytes -= bytes;
        room.given.extend(new);
        Ok(Net {
            root: self.id(root),
            what: self.what(root, &records),
            edition: self.edition(&records),
            records: records.into_iter().map(|at| self.id(at)).collect(),
            anchors: anchors.into_iter().collect(),
            missing: missing.into_iter().collect(),
        })
    }

    /// The names of the groups that the report counts `records` in, that of `root` first.
    fn what(&self, root: u32, records: &BTreeSet<u32>) -> Vec<Arc<str>> {
        let group = |at: &u32| {
            let reported = self.reported.get(at)?;
            reported.counted.then_some(reported.group)
        };
        let first = group(&root);
        let groups: BTreeSet<Group<'_>> = records.iter().filter_map(group).collect();
        let others = groups.into_iter().filter(|g| Some(*g) != first);
        let all = first.into_iter().chain(others);
        all.filter_map(|g| self.names.get(&g).cloned()).collect()
    }

    fn edition(&self, records: &BTreeSet<u32>) -> Option<Ap242Edition> {
        let mut lowest = Ap242Edition::First;
        let mut highest = Ap242Edition::Fourth;
        let records = records.iter().filter_map(|at| self.record(*at));
        let mut seen: HashSet<&str, FixedState> = HashSet::with_hasher(FixedState);
        for r in records.flat_map(|(_, e)| e.records()) {
            if !seen.insert(&r.name) {
                continue;
            }
            if !self.kinds.is_of_ap242(&r.name) {
                return None;
            }
            let (first, last) = editions::of(&r.name);
            lowest = lowest.max(first);
            highest = highest.min(last);
        }
        (lowest <= highest).then_some(lowest)
    }

    /// The records of the nets given.
    pub(super) fn given(&self, room: &Room) -> Vec<(u64, Instance)> {
        let mut given: Vec<u32> = room.given.iter().copied().collect();
        given.sort_unstable();
        let records = given.iter().filter_map(|at| self.record(*at));
        records.map(|(id, e)| (id, e.clone())).collect()
    }

    /// By the records of the nets given, the anchors that name them: not the bodies and meshes,
    /// and not for a context, which every representation has.
    pub(super) fn named(&self, room: &Room) -> BTreeMap<u64, Vec<u64>> {
        let mut named: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (anchor, kind) in &self.anchors {
            if matches!(kind, Anchor::Body(_) | Anchor::Mesh(_)) {
                continue;
            }
            let e = self.number(*anchor).and_then(|at| self.record(at));
            let records = e.map_or(&[][..], |(_, e)| e.records());
            for id in records.iter().flat_map(|r| &r.params).flat_map(refs) {
                let given = self.number(id).filter(|at| room.given.contains(at));
                let Some((_, e)) = given.and_then(|at| self.record(at)) else {
                    continue;
                };
                if e.records().iter().any(|r| r.name.ends_with("_CONTEXT")) {
                    continue;
                }
                let by = named.entry(id).or_default();
                if by.last() != Some(anchor) {
                    by.push(*anchor);
                }
            }
        }
        named
    }
}

/// Where a reference leads.
enum To {
    /// To a record that a net can have, by number.
    Record(u32),
    /// To an anchor, by entity id.
    Anchor(u64),
    /// Nowhere: the file has no record of this id.
    Missing(u64),
}

/// How far [`Graph::roots`] is with a record.
#[derive(Clone, Copy)]
enum State {
    Unmet,
    /// Met as this one, in no component yet.
    Loose(u32),
    /// In this component.
    In(u32),
}

/// A record that [`Graph::roots`] goes through.
struct Step {
    at: u32,
    met: u32,
    /// The first met of the loose records it leads to.
    low: u32,
    reaches: bool,
    /// The records it holds that are still to be gone to.
    to: std::vec::IntoIter<u32>,
}

/// Records that hold one another.
struct Component {
    /// The first of them, of those the report counts where there are some.
    first: u32,
    /// Whether another component holds it.
    held: bool,
    /// Whether it holds an unused record.
    reaches: bool,
}

/// What is left of the [`Limits`], and what was given.
pub(super) struct Room {
    nets: usize,
    records: usize,
    bytes: usize,
    /// The references that may still be followed, for nets that fit or not.
    references: usize,
    /// The records of the nets given, by number.
    given: HashSet<u32, FixedState>,
}

impl Room {
    pub(super) fn new(limits: &Limits) -> Self {
        Self {
            nets: limits.nets,
            records: limits.records,
            bytes: limits.bytes,
            references: limits.records.saturating_mul(8),
            given: HashSet::with_hasher(FixedState),
        }
    }
}

/// The bytes of a record, as [`Limits::bytes`] counts them.
fn size(e: &Instance) -> usize {
    let mut bytes = 0;
    let mut open = Vec::new();
    for r in e.records() {
        bytes += r.name.len();
        open.extend(&r.params);
        while let Some(p) = open.pop() {
            bytes += match p {
                Param::Str(s) | Param::Enum(s) | Param::Binary(s) => s.len(),
                Param::List(l) => {
                    open.extend(l);
                    8
                }
                Param::Typed { name, value } => {
                    open.push(value);
                    name.len()
                }
                _ => 8,
            };
        }
    }
    bytes
}

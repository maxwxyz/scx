// Written for solidcorex. Apache-2.0.
//! The branch and bound behind [`Chain::range`] and [`Chain::verdict`]: two hunts over the box of
//! inputs, one for the highest result and one for the lowest, that divide a part each in turn.
//!
//! A hunt keeps the parts that may still hold a farther result than the best one read. It always
//! divides the part with the farthest bound; of two with one bound the one whose middle reaches
//! farther, then the older, so the order is the same on every platform.

use std::collections::BinaryHeap;

use scx_num::budget::{Budget, Stop};
use scx_num::interval::{Ivl, cmax, cmin};

use super::{Chain, ChainError, Extreme, Question, Range, Reached, Reading, Verdict, numbered};

/// The most parts of the input box one hunt keeps: with the most inputs a chain has this bounds the
/// memory of both to about 32 MB. A hunt that has this many stops, as if its budget had run out.
const MAX_PARTS: usize = 16_384;

/// How many times the width of the best result's own enclosure is as close as a bound is asked to
/// come. Dividing on makes only the rounding smaller, and that does not get smaller.
const ROUNDINGS: f64 = 4.0;

/// A question about a chain's range.
pub(super) struct Ask<'a> {
    pub(super) chain: &'a Chain,
    pub(super) question: Question,
    pub(super) limits: Option<Ivl>,
    pub(super) gap: f64,
}

/// What the two hunts came back with.
pub(super) struct Found<'a> {
    highest: Hunt<'a>,
    lowest: Hunt<'a>,
}

/// Why a hunt ends before it is done.
enum Halt {
    Spent,
    Stopped,
}

/// The budget and the stop flag, asked together at every reading.
struct Work<'a> {
    budget: &'a mut Budget,
    stop: &'a Stop,
}

impl Work<'_> {
    fn read(&mut self, ask: &Ask<'_>, inputs: &[Ivl]) -> Result<Reading, Halt> {
        self.budget
            .charge(ask.chain.cost())
            .map_err(|_| Halt::Spent)?;
        self.stop.check().map_err(|_| Halt::Stopped)?;
        Ok(ask.chain.read(&ask.question, inputs))
    }
}

/// Which end of the range a hunt is after. It looks for the highest of the result's `signed`.
#[derive(Clone, Copy)]
enum End {
    Lowest,
    Highest,
}

impl End {
    fn signed(self, x: Ivl) -> Ivl {
        match self {
            Self::Highest => x,
            Self::Lowest => -x,
        }
    }
}

/// A part of the input box still to be divided.
struct Part {
    /// No result on the part is past this (signed, as all numbers of a hunt).
    bound: f64,
    /// The result at the part's middle reaches this far.
    middle: f64,
    /// How many parts the hunt made before it.
    made: u64,
    inputs: Vec<Ivl>,
    /// The input to halve next, the one its bound is loosest in; none when no input can be halved.
    split: Option<usize>,
}

impl PartialEq for Part {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Part {}

impl PartialOrd for Part {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Part {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.bound
            .total_cmp(&other.bound)
            .then_with(|| self.middle.total_cmp(&other.middle))
            .then_with(|| other.made.cmp(&self.made))
    }
}

impl Part {
    /// Its two halves; none when no input can be halved.
    fn halves(&self) -> Option<[Vec<Ivl>; 2]> {
        let split = self.split?;
        let range = self.inputs.get(split).copied()?;
        let m = middle(range);
        Some([Ivl::new(range.lo, m), Ivl::new(m, range.hi)].map(|half| {
            let mut inputs = self.inputs.clone();
            if let Some(range) = inputs.get_mut(split) {
                *range = half;
            }
            inputs
        }))
    }
}

/// The middle of `x`, inside it. The halves are added, as the ends may overflow together.
fn middle(x: Ivl) -> f64 {
    (x.lo * 0.5 + x.hi * 0.5).max(x.lo).min(x.hi)
}

/// The search for one end of the range.
struct Hunt<'a> {
    ask: &'a Ask<'a>,
    end: End,
    /// The limit on this end, signed.
    limit: Option<f64>,
    parts: BinaryHeap<Part>,
    /// The farthest bound of the parts no longer divided. Infinite until the whole box is read.
    settled: f64,
    /// How far the best inputs read take the result, and those inputs.
    best: Option<(f64, Reached)>,
    made: u64,
}

impl<'a> Hunt<'a> {
    fn new(ask: &'a Ask<'a>, end: End) -> Self {
        Self {
            ask,
            end,
            limit: ask.limits.map(|limits| end.signed(limits).hi),
            parts: BinaryHeap::new(),
            settled: f64::INFINITY,
            best: None,
            made: 0,
        }
    }

    fn reached(&self) -> f64 {
        self.best
            .as_ref()
            .map_or(f64::NEG_INFINITY, |(far, _)| *far)
    }

    /// No result over the whole box is past this. A part left out because its bound was no farther
    /// than the best result is held by that result.
    fn bound(&self) -> f64 {
        let open = self.parts.peek().map_or(f64::NEG_INFINITY, |p| p.bound);
        cmax(cmax(open, self.settled), self.reached())
    }

    fn is_broken(&self) -> bool {
        self.limit.is_some_and(|limit| self.reached() > limit)
    }

    fn is_kept(&self) -> bool {
        self.limit.is_some_and(|limit| self.bound() <= limit)
    }

    /// Whether dividing on would change nothing that is asked for, or is not allowed.
    fn is_done(&self) -> bool {
        let Some(next) = self.parts.peek() else {
            return true;
        };
        let rounding = self
            .best
            .as_ref()
            .map_or(0.0, |(_, best)| best.value.hi - best.value.lo);
        let gap = cmax(self.ask.gap, ROUNDINGS * rounding);
        self.is_kept()
            || self.is_broken()
            || self.bound() - self.reached() <= gap
            || next.bound <= self.settled
            || self.parts.len() + 2 > MAX_PARTS
    }

    /// Bounds the whole box.
    fn start(&mut self, inputs: &[Ivl], work: &mut Work<'_>) -> Result<(), Halt> {
        let whole = self.bounded(inputs.to_vec(), f64::INFINITY, work)?;
        self.settled = f64::NEG_INFINITY;
        self.keep(whole);
        Ok(())
    }

    /// Divides the part with the farthest bound. Where the work runs out on the way the part is put
    /// back, its bound holding both its halves.
    fn divide(&mut self, work: &mut Work<'_>) -> Result<(), Halt> {
        let Some(part) = self.parts.pop() else {
            return Ok(());
        };
        let Some(halves) = part.halves() else {
            self.settled = cmax(self.settled, part.bound);
            return Ok(());
        };
        for half in halves {
            match self.bounded(half, part.bound, work) {
                Ok(half) => self.keep(half),
                Err(halt) => {
                    self.parts.push(part);
                    return Err(halt);
                }
            }
        }
        Ok(())
    }

    /// Keeps a part that may hold a farther result than the best.
    fn keep(&mut self, part: Part) {
        if part.bound > self.reached() {
            self.parts.push(part);
        }
    }

    /// Bounds the result on the box `inputs`, a part of one it is no farther than `above` on, and
    /// reads it at the box's middle.
    fn bounded(
        &mut self,
        mut inputs: Vec<Ivl>,
        above: f64,
        work: &mut Work<'_>,
    ) -> Result<Part, Halt> {
        let mut over = work.read(self.ask, &inputs)?;
        // An input whose effect keeps one sign is extreme at one end.
        let mut set = false;
        for (range, effect) in inputs.iter_mut().zip(&over.by_input) {
            let effect = self.end.signed(*effect);
            if range.lo == range.hi {
                continue;
            }
            if effect.lo >= 0.0 {
                *range = Ivl::from(range.hi);
                set = true;
            } else if effect.hi <= 0.0 {
                *range = Ivl::from(range.lo);
                set = true;
            }
        }
        if set {
            over = work.read(self.ask, &inputs)?;
        }
        let at: Vec<f64> = inputs.iter().copied().map(middle).collect();
        let point: Vec<Ivl> = at.iter().copied().map(Ivl::from).collect();
        let value = work.read(self.ask, &point)?.value;
        let there = self.end.signed(value);
        let mut mean = there;
        let mut split = None;
        let mut most = 0.0;
        for (i, ((range, m), effect)) in inputs.iter().zip(&at).zip(&over.by_input).enumerate() {
            if range.lo == range.hi {
                continue;
            }
            mean = mean + self.end.signed(*effect) * (*range - Ivl::from(*m));
            let spread = effect.mag() * (range.hi - range.lo);
            if range.lo < *m && *m < range.hi && spread > most {
                (split, most) = (Some(i), spread);
            }
        }
        if there.lo > self.reached() {
            self.best = Some((there.lo, Reached { at, value }));
        }
        self.made += 1;
        let own = cmin(self.end.signed(over.value).hi, numbered(mean).hi);
        Ok(Part {
            bound: cmin(own, above),
            middle: there.lo,
            made: self.made,
            inputs,
            split,
        })
    }

    fn extreme(self) -> Extreme {
        // The sign turns a bound over; the best result was kept as read.
        let bound = self.end.signed(Ivl::from(self.bound())).lo;
        Extreme {
            bound,
            reached: self.best.map(|(_, reached)| reached),
        }
    }
}

impl<'a> Ask<'a> {
    /// Searches both ends of the range.
    pub(super) fn run(
        &'a self,
        inputs: &[Ivl],
        budget: &mut Budget,
        stop: &Stop,
    ) -> Result<Found<'a>, ChainError> {
        let mut found = Found {
            highest: Hunt::new(self, End::Highest),
            lowest: Hunt::new(self, End::Lowest),
        };
        match found.hunt(inputs, &mut Work { budget, stop }) {
            Ok(()) | Err(Halt::Spent) => Ok(found),
            Err(Halt::Stopped) => Err(ChainError::Stopped),
        }
    }
}

impl Found<'_> {
    fn hunt(&mut self, inputs: &[Ivl], work: &mut Work<'_>) -> Result<(), Halt> {
        let mut hunts = [&mut self.highest, &mut self.lowest];
        for hunt in &mut hunts {
            hunt.start(inputs, work)?;
            if hunt.is_broken() {
                return Ok(());
            }
        }
        loop {
            let mut divided = false;
            for hunt in &mut hunts {
                if hunt.is_done() {
                    continue;
                }
                hunt.divide(work)?;
                if hunt.is_broken() {
                    return Ok(());
                }
                divided = true;
            }
            if !divided {
                return Ok(());
            }
        }
    }

    pub(super) fn range(self) -> Range {
        Range {
            lowest: self.lowest.extreme(),
            highest: self.highest.extreme(),
        }
    }

    pub(super) fn verdict(mut self) -> Verdict {
        for hunt in [&mut self.highest, &mut self.lowest] {
            if hunt.is_broken()
                && let Some((_, reached)) = hunt.best.take()
            {
                return Verdict::Outside(reached);
            }
        }
        let kept = self.highest.is_kept() && self.lowest.is_kept();
        let range = self.range();
        if kept {
            Verdict::Within(range)
        } else {
            Verdict::Undecided(range)
        }
    }
}

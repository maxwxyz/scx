// Written for solidcorex. Apache-2.0.
//! The numbers of PMI records a file states of its parts (a `pmi validation property`), against
//! the records read: [`crate::pmi::counts`] counts and compares them, and what it says becomes
//! an answer for each value.

use std::collections::BTreeMap;

use scx_p21::Exchange;

use super::outcome::{Kind, Why};
use super::{Judged, Unread, count, counted, item_name};
use crate::pmi::Read;
use crate::pmi::counts::{Count, check, stated as all_stated};

/// The name every PMI validation property carries.
pub(super) const NAME: &str = "pmi validation property";

/// The number of records item `#id` states.
pub(super) fn stated(ex: &Exchange, id: u64) -> Result<(Count, u64), Unread<'_>> {
    let e = ex.get(id).ok_or(Unread::Value(Kind::Other))?;
    let name = item_name(e);
    let of = Count::of(name).ok_or(Unread::Name(name))?;
    let n = count(e).ok_or(Unread::Value(Kind::Pmi(of)))?;
    Ok((of, n))
}

/// What was read for each number a file states.
pub(super) struct Records {
    /// By the part's shape, the count and the file's number.
    found: BTreeMap<(u64, Count, u64), u64>,
}

impl Records {
    pub(super) fn new(ex: &Exchange, read: &Read) -> Self {
        let mut found: BTreeMap<_, _> = all_stated(ex)
            .into_iter()
            .map(|s| ((s.shape, s.count, s.value), s.value))
            .collect();
        for m in check(ex, read) {
            found.insert((m.shape, m.count, m.stated), m.read);
        }
        Self { found }
    }

    /// The outcome for `n` records of `count` that the file states of the part shape `#shape`.
    pub(super) fn judged(&self, shape: u64, count: Count, n: u64) -> Judged {
        self.found
            .get(&(shape, count, n))
            .map_or(Judged::Skipped(Why::Unsupported), |&found| {
                counted(n, found)
            })
    }
}

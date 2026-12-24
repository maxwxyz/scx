// Written for solidcorex. Apache-2.0.
//! Straight edges of no length, left out of their loops (the pin's `Builder::line_of_no_length`
//! and `Builder::bound`, SolidCraft #31758).
//!
//! Some writers leave an `EDGE_CURVE` on a `LINE` that starts and ends at one point: on one
//! `VERTEX_POINT`, or on two written at the same coordinates. A line meets a point once, so the
//! edge has no length whatever its line is, and the loop is the one without it. On a circle or
//! a closed spline the same two ends are a full turn, which stays the edge it is.
//!
//! Only an edge its loops run on without is left out: in each of them the use before it ends
//! where the use after it starts. Otherwise a vertex is written wrong, not an edge too many, and
//! the edge stays for the build to refuse by its name
//! ([`BuildError::Degenerate`](crate::import::BuildError::Degenerate)). The pin leaves out only
//! an edge between two `VERTEX_POINT`s and refuses one on a single vertex.
//!
//! It comes after the faces the build leaves out as too narrow ([`super::slivers`]), and looks
//! only at what they leave: such an edge may be a side of one, and goes with it.

use std::collections::BTreeSet;

use scx_p21::{Exchange, Param};

use super::{Reading, each_edge_loop};
use crate::ImportedBody;
use crate::import::Note;

/// How many curves may wrap an edge's `LINE` (a trimmed curve in a surface curve is two): a
/// reference that leads back to itself ends here.
const MAX_WRAPS: usize = 8;

/// Whether the `EDGE_CURVE` `edge` lies on a `LINE`, bare or as the 3D curve of a surface curve
/// or the basis of a trimmed one. Read from the entities' names alone: the direction of a line
/// under an edge of no length is often none.
pub(super) fn on_line(ex: &Exchange, edge: u64) -> bool {
    let curve = |id: u64, record: &str, at: usize| -> Option<u64> {
        ex.get(id)?.record(record)?.get(at)?.as_ref_id()
    };
    let mut at = curve(edge, "EDGE_CURVE", 3);
    for _ in 0..=MAX_WRAPS {
        let Some(id) = at else { return false };
        let Some(e) = ex.get(id) else { return false };
        if e.record("LINE").is_some() {
            return true;
        }
        at = [
            "SURFACE_CURVE",
            "SEAM_CURVE",
            "INTERSECTION_CURVE",
            "BOUNDED_SURFACE_CURVE",
            "TRIMMED_CURVE",
        ]
        .into_iter()
        .filter_map(|name| e.record(name))
        // The wrapped curve is the first reference of its record, after the name where the
        // record has one (a part of a complex instance has none).
        .find_map(|p| p.iter().take(2).find_map(Param::as_ref_id));
    }
    false
}

impl Reading<'_> {
    /// Leaves out each `EDGE_CURVE` of no length on a `LINE` ([`Joins::no_length`](super::Joins))
    /// that `body` still uses and every loop using it runs on without, each noted
    /// ([`Note::EdgeCollapsed`]). A body with none left is as it was.
    pub(super) fn no_length(&mut self, body: &ImportedBody) {
        let joins = &self.joins;
        let gone = |e: &u64| joins.collapsed.contains(e) || joins.cut.contains(e);
        let none: BTreeSet<u64> = (joins.no_length.iter().copied())
            .filter(|e| !gone(e))
            .collect();
        if none.is_empty() {
            return;
        }
        let (mut used, mut stays) = (BTreeSet::new(), BTreeSet::new());
        each_edge_loop(self.ex, body, |face, lp| {
            if joins.dropped.contains(&face) || !lp.iter().any(|(e, _)| none.contains(e)) {
                return;
            }
            // The loop as the build reads it.
            let lp: Vec<(u64, bool)> = lp
                .iter()
                .map(|&(e, forward)| {
                    let (e, against) = joins.edge(e);
                    (e, forward != against)
                })
                .filter(|(e, _)| !gone(e))
                .collect();
            used.extend(lp.iter().map(|(e, _)| *e).filter(|e| none.contains(e)));
            // Each run of such edges, between the uses either side of it, round the loop's end.
            let Some(first) = lp.iter().position(|(e, _)| !none.contains(e)) else {
                // A loop of nothing else is refused by the build.
                return;
            };
            let mut before = None;
            let mut run: Vec<u64> = Vec::new();
            for &(e, forward) in lp.iter().cycle().skip(first).take(lp.len() + 1) {
                if none.contains(&e) {
                    run.push(e);
                    continue;
                }
                let [start, end] = match self.ends_of(e) {
                    Some([a, z]) if forward => [Some(a), Some(z)],
                    Some([a, z]) => [Some(z), Some(a)],
                    None => [None, None],
                };
                let met = |x: &u64| {
                    self.ends_of(*x)
                        .is_some_and(|[v, _]| before == Some(v) && start == Some(v))
                };
                stays.extend(run.drain(..).filter(|x| !met(x)));
                before = end;
            }
        });
        let left: Vec<(u64, [u64; 2])> = used
            .difference(&stays)
            .filter_map(|&e| Some((e, self.file_ends(e)?)))
            .collect();
        self.joins.collapsed.extend(left.iter().map(|(e, _)| *e));
        // One between two vertices at one point was read as closed on its one vertex.
        let collapsed = &self.joins.collapsed;
        self.joins
            .notes
            .retain(|n| !matches!(n, Note::EndsJoined { edge, .. } if collapsed.contains(edge)));
        self.joins.notes.extend(
            (left.into_iter()).map(|(edge, vertices)| Note::EdgeCollapsed { edge, vertices }),
        );
    }
}

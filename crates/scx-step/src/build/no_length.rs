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

use std::collections::BTreeSet;

use scx_p21::{Exchange, Param};

use super::Reading;
use super::slivers::file_faces;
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
    /// Leaves out each edge of `edges` (`EDGE_CURVE`s on a `LINE` whose two ends are one vertex
    /// of `body`) that every loop using it runs on without, each noted
    /// ([`Note::EdgeCollapsed`]).
    pub(super) fn no_length(&mut self, body: &ImportedBody, edges: Vec<u64>) {
        if edges.is_empty() {
            return;
        }
        let none: BTreeSet<u64> = edges.iter().copied().collect();
        let mut stays: BTreeSet<u64> = BTreeSet::new();
        for lp in file_faces(self.ex, body).iter().flat_map(|f| &f.loops) {
            if !lp.iter().any(|(e, _)| none.contains(e)) {
                continue;
            }
            // Each run of such edges, between the uses either side of it, round the loop's end.
            let Some(first) = lp.iter().position(|(e, _)| !none.contains(e)) else {
                // A loop of nothing else is refused by the build.
                continue;
            };
            let mut before = None;
            let mut run: Vec<u64> = Vec::new();
            let round = lp.iter().cycle().skip(first).take(lp.len() + 1);
            for &(e, forward) in round {
                if none.contains(&e) {
                    run.push(e);
                    continue;
                }
                let ends = self.ends_of(e);
                let [start, end] = match ends {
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
        }
        for edge in edges {
            let Some(vertices) = self.file_ends(edge) else {
                continue;
            };
            if !stays.contains(&edge) && self.joins.collapsed.insert(edge) {
                self.joins
                    .notes
                    .push(Note::EdgeCollapsed { edge, vertices });
            }
        }
    }
}

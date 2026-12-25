// Written for solidcorex. Apache-2.0.
//! Gaps that cut the edges between their neighbours: a hole drilled across the line where a flat
//! runs into a round, or across a part's edge (row `PF9349`).
//!
//! Each opening cuts one edge between two neighbours in two, and the gap's edges are part of both
//! their loops. The part before the opening was made has the edge whole and each neighbour on its
//! own surface over the opening. So each stretch of a loop on the gap gives way to the edge run
//! on across it, on its own curve, from the piece on one side to the piece on the other; the two
//! neighbours use it once each. An opening that only touches the edge has one stretch, from the
//! touched point back to it, and it gives way to nothing. An opening inside one neighbour is
//! that neighbour's loop, taken off. A through hole's openings each close so, however the others
//! do. (The pin lays a patch in each opening and stitches it to both, `offset_faces`'
//! `through_holes.rs`, #37621.)
//!
//! It is read from the topology and exact: no surface is met with another, so neighbours that
//! run into each other smoothly, whose meet is not theirs to find again, close as any do. The
//! curve must hold both pieces, within the resolution. An edge the opening takes the end of, a
//! corner in the opening, or two pieces on different curves leave the gap to the other routes.

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, EdgeId, EdgeShape, FaceId, VertexId};
use scx_num::extent3d::Extent3d;

use super::across_seam::{Ends, Met, Run, Stretch, cover, run_on};
use super::{
    Bound, DeleteUnsupported, Ins, Plan, Reach, loop_cover, nth, out_reversed, outer_loop,
    whole_loop,
};
use crate::error::LocalError;
use crate::replace::{Work, absent};

/// Plans the closure of `cycles`, each a loop of its own inside its neighbour or an opening that
/// cuts or touches edges (module docs); `None` where one is neither, or none meets an edge.
pub(super) fn close(
    work: &mut Work<'_, '_>,
    faces: &[FaceId],
    cycles: &[Vec<Bound>],
    plan: &mut Plan,
) -> Result<Option<Reach>, LocalError> {
    let body = work.body;
    // Every cycle read, and every run made, before anything is written.
    let mut read: Vec<(Vec<Met>, Vec<Run>)> = Vec::with_capacity(cycles.len());
    for c in cycles {
        if whole_loop(body, c) {
            if outer_loop(body, *nth(c, 0)?)? {
                return Ok(None);
            }
            read.push((Vec::new(), Vec::new()));
            continue;
        }
        let Some(met) = stretches(body, faces, c)? else {
            return Ok(None);
        };
        let Some(runs) = runs(work, &met)? else {
            return Ok(None);
        };
        read.push((met, runs));
    }
    if read.iter().all(|(met, _)| met.is_empty()) {
        return Ok(None);
    }
    // One box for each opening: a face that stands clear of each may lie across a box over all.
    let mut parts: Vec<Extent3d> = Vec::with_capacity(cycles.len());
    for (c, (met, runs)) in cycles.iter().zip(read) {
        let boxed = if met.is_empty() {
            let b = *nth(c, 0)?;
            let rec = body
                .face(b.face)
                .ok_or_else(|| absent(b.face.into()))?
                .record();
            if !plan.drops.entry(b.face).or_default().insert(b.lp) {
                return Err(DeleteUnsupported::Interacting {
                    face: *nth(faces, 0)?,
                }
                .into());
            }
            plan.filled.insert((b.face, b.lp));
            loop_cover(body, work.held, &rec.surface, nth(&rec.loops, b.lp)?)?
        } else {
            let mut boxed: Option<Extent3d> = None;
            for m in &met {
                let on: Vec<Bound> = c
                    .iter()
                    .copied()
                    .filter(|b| (b.face, b.lp) == (m.face, m.lp))
                    .collect();
                let b = cover(work, m, &on)?;
                boxed = Some(boxed.map_or(b, |x| x.union(b)));
            }
            write(body, &met, runs, plan)?;
            boxed.ok_or(crate::error::LocalDefect::Boundary)?
        };
        parts.push(boxed);
    }
    let mut reach = Reach::whole(*nth(&parts, 0)?);
    reach.parts = parts;
    reach.split = true;
    Ok(Some(reach))
}

/// The cycle `c` by the loops it lies on, each with its stretches between edges off the gap;
/// `None` where the gap takes a whole loop of several, or an edge beside a stretch goes with it.
fn stretches(body: &Brep, faces: &[FaceId], c: &[Bound]) -> Result<Option<Vec<Met>>, LocalError> {
    let mut on: BTreeMap<(FaceId, usize), BTreeSet<usize>> = BTreeMap::new();
    for b in c {
        on.entry((b.face, b.lp)).or_default().insert(b.pos);
    }
    let mut out = Vec::with_capacity(on.len());
    for ((face, lp), gap) in on {
        let rec = body.face(face).ok_or_else(|| absent(face.into()))?.record();
        let uses = &nth(&rec.loops, lp)?.uses;
        let n = uses.len();
        if gap.len() == n {
            return Ok(None);
        }
        let end = |u: &scx_brep::EdgeUse, sense| -> Result<VertexId, LocalError> {
            let e = body.edge(u.edge).ok_or_else(|| absent(u.edge.into()))?;
            Ok(e.geometry().end(sense))
        };
        let stays = |e: EdgeId| {
            body.edge(e).is_some_and(|e| {
                e.fins().count() == 2 && e.fins().all(|f| !faces.contains(&f.face))
            })
        };
        let mut list = Vec::new();
        for &s in gap.iter().filter(|&&s| !gap.contains(&((s + n - 1) % n))) {
            let mut at = vec![s];
            let mut k = (s + 1) % n;
            while gap.contains(&k) {
                at.push(k);
                k = (k + 1) % n;
            }
            let before = nth(uses, (s + n - 1) % n)?.clone();
            let after = nth(uses, k)?.clone();
            if before.edge == after.edge || !stays(before.edge) || !stays(after.edge) {
                return Ok(None);
            }
            let from = end(&before, before.sense)?;
            let to = end(&after, after.sense.reversed())?;
            list.push(Stretch {
                at,
                before,
                after,
                from,
                to,
            });
        }
        out.push(Met {
            face,
            lp,
            stretches: list,
            ends: Ends::Along,
        });
    }
    Ok(Some(out))
}

/// The cut edges of a cycle run on across it, each from one end of a stretch to the other, and
/// each asked for by two stretches, one either way; `None` where one is not.
fn runs(work: &mut Work<'_, '_>, met: &[Met]) -> Result<Option<Vec<Run>>, LocalError> {
    let all: Vec<&Stretch> = met.iter().flat_map(|m| &m.stretches).collect();
    let mut out: Vec<Run> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let (a, b) = (s.before.edge, s.after.edge);
        if s.from == s.to {
            // The point of an edge the opening touches: the two pieces are one curve.
            if !one_curve(work, a, b)? {
                return Ok(None);
            }
            continue;
        }
        let mut twins = all.iter().enumerate().filter(|&(j, t)| {
            j != i && (t.from, t.to) == (s.to, s.from) && (t.before.edge, t.after.edge) == (b, a)
        });
        let (Some((j, _)), None) = (twins.next(), twins.next()) else {
            return Ok(None);
        };
        if j < i {
            continue;
        }
        let at = work
            .body
            .vertex(s.to)
            .ok_or_else(|| absent(s.to.into()))?
            .point();
        let Some(run) = run_on(work, a, s.from, (Some(s.to), at))? else {
            return Ok(None);
        };
        if !one_curve(work, a, b)? {
            return Ok(None);
        }
        out.push(run);
    }
    Ok(Some(out))
}

/// Whether the ends and the middle of edge `b` lie on the curve of edge `a`.
fn one_curve(work: &mut Work<'_, '_>, a: EdgeId, b: EdgeId) -> Result<bool, LocalError> {
    let body = work.body;
    let shape = |e: EdgeId| -> Result<_, LocalError> {
        Ok(body.edge(e).ok_or_else(|| absent(e.into()))?.shape())
    };
    let (
        EdgeShape::Curve { curve, .. },
        EdgeShape::Curve {
            curve: on,
            interval,
        },
    ) = (shape(a)?, shape(b)?)
    else {
        return Ok(false);
    };
    if curve == on {
        return Ok(true);
    }
    for t in [interval.min(), interval.mid(), interval.max()] {
        if work.foot_on(curve, on.point(t))?.foot().distance > work.tol {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The loops of `met` edited in `plan`: each stretch gives way to the run between its ends.
fn write(body: &Brep, met: &[Met], runs: Vec<Run>, plan: &mut Plan) -> Result<(), LocalError> {
    let base = plan.edges.len();
    for m in met {
        let flip = out_reversed(body, m.face)?;
        let ed = plan.edits.entry((m.face, m.lp)).or_default();
        for s in &m.stretches {
            let mut list = Vec::new();
            if s.from != s.to {
                let (k, sense) = runs
                    .iter()
                    .enumerate()
                    .find_map(|(k, r)| match (r.from, r.to) {
                        (a, Some(b)) if (a, b) == (s.from, s.to) => Some((k, r.sense)),
                        (a, Some(b)) if (b, a) == (s.from, s.to) => Some((k, r.sense.reversed())),
                        _ => None,
                    })
                    .ok_or(crate::error::LocalDefect::Boundary)?;
                // The edits are read the way out ([`super::apply`]).
                list.push((
                    Ins::New(base + k),
                    if flip { sense.reversed() } else { sense },
                ));
            }
            ed.out.extend(s.at.iter().copied());
            ed.new.entry(*nth(&s.at, 0)?).or_default().extend(list);
            plan.open.extend([s.before.edge, s.after.edge]);
            plan.seams.extend([s.from, s.to]);
        }
        plan.touched.insert(m.face);
    }
    plan.edges.extend(runs.into_iter().map(Run::edge));
    Ok(())
}

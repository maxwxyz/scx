// Written for solidcorex. Apache-2.0.
//! Where a move of planes has to be made in stages, because something closes on the way
//! (row PF8509).
//!
//! Four walls 6 apart that each move by 4 pass their opposites both ways across. The raw offset
//! turns the hole's outline inside out twice, so it winds as a hole 2 x 2 does, and the positive
//! fill rule leaves that hole. The hole closed at 3, and what comes after is no hole at all.
//!
//! **What goes wrong.** While the raw offset does not touch itself it bounds the body and winds
//! one inside and zero outside. Where two parts of it have met and gone on, it winds two or more,
//! or less than zero, and the fill rule still reads that rightly: stock over stock is stock, a gap
//! in a gap is open. It reads it wrongly only once another face crosses such a place, for the
//! winding then counts a surface that is gone. A face on such a place met something before (its
//! first *contact*), and to cross it is to meet that face: a second contact, of the same loop.
//! And only where something has turned round, for without that every place is crossed as each face
//! alone crosses it.
//!
//! **Where it applies.** Only where the whole body grows or shrinks (`super::grows`). What a gap that
//! closes leaves is defined there: nothing. Where faces go by distances of their own a stage would give a face
//! that is only passed, a void's floor under a floor pushed down, a place of its own to go on from.
//!
//! **So** the move is made in one go where no loop has two contacts that matter to each other, and
//! is otherwise split (`join.rs`, `staged`) between the first one and the second, the body cleaned
//! there, and the rest made on that body. Contacts at one moment are one, as a slot's two walls
//! meet at all their corners, unless the same part closes in two directions at once
//! ([`turns_twice`]: a square hole closing to a line; [`neck_closes`]). Then the split is that moment itself: there
//! the closed part has no width left.
//!
//! **The contacts are exact events.** Every corner is the meet of three planes that keep their
//! directions, so it goes on a straight line, evenly, and every edge keeps its direction. A corner
//! meets a plane, and an edge a line, where a linear function of the part of the move is zero.
//! Nothing is read at points of the result.
use std::collections::BTreeMap;

use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::Vec3;

use super::{SQUARE, Src, from_segment, get, spend, wind};
use crate::error::OffsetError;

/// One loop of a raw face on its way: its corners before the move and after it. The face starts
/// on `n . x = h` and moves by `d`.
#[derive(Debug, Clone)]
pub(super) struct Swept {
    pub src: Src,
    pub n: Vec3,
    pub h: f64,
    pub d: f64,
    pub from: Vec<Vec3>,
    pub to: Vec<Vec3>,
}

impl Swept {
    fn corner(&self, i: usize) -> Track {
        let i = i % self.from.len().max(1);
        let from = get(&self.from, i, Vec3::ZERO);
        Track {
            from,
            to: get(&self.to, i, from),
        }
    }
}

/// How the move is to be made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Split {
    /// In one go.
    Whole,
    /// As far as this part of it first.
    At(f64),
    /// Two contacts lie too close together to tell which is first.
    Unordered,
}

/// Contacts nearer than the zone are one, and ones this many zones apart leave room for a split:
/// what the split leaves on either side is then several zones wide.
const APART: f64 = 16.0;
/// Where between two contacts the move is split. Anywhere will do; a plain fraction would meet
/// other faces of a body of round measures.
pub(crate) const BETWEEN: f64 = 0.618;

/// The bits of a corner's way, by which the loops that share it know it.
type Way = [u64; 6];

/// What some loops share, and which.
type Shared<T> = (T, Vec<usize>);

/// A corner's way.
#[derive(Debug, Clone, Copy)]
struct Track {
    from: Vec3,
    to: Vec3,
}

impl Track {
    fn at(&self, s: f64) -> Vec3 {
        self.from + (self.to - self.from) * s
    }

    fn key(&self) -> Way {
        let (a, b) = (self.from, self.to);
        [a.x, a.y, a.z, b.x, b.y, b.z].map(f64::to_bits)
    }
}

/// The box round a set of ways.
#[derive(Debug, Clone, Copy)]
struct Reach {
    lo: Vec3,
    hi: Vec3,
}

impl Reach {
    fn of(tracks: impl IntoIterator<Item = Track>, pad: f64) -> Self {
        let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = -lo;
        for p in tracks.into_iter().flat_map(|t| [t.from, t.to]) {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let pad = Vec3::new(pad, pad, pad);
        Self {
            lo: lo - pad,
            hi: hi + pad,
        }
    }

    fn meets(&self, o: &Self) -> bool {
        self.lo.y <= o.hi.y
            && o.lo.y <= self.hi.y
            && self.lo.z <= o.hi.z
            && o.lo.z <= self.hi.z
            && self.lo.x <= o.hi.x
            && o.lo.x <= self.hi.x
    }
}

/// A corner of the raw offset, or an edge, and the loops it is on.
struct Part {
    ends: [Track; 2],
    /// An edge's direction, zero for a corner.
    along: Vec3,
    loops: Vec<usize>,
    reach: Reach,
}

impl Part {
    /// The part of the move at which this edge has no length left, where it turns round.
    fn turns(&self, tol: f64) -> Option<f64> {
        let [a, b] = self.ends;
        let was = (b.from - a.from).dot(self.along);
        let is = (b.to - a.to).dot(self.along);
        passes(was, is, tol)
    }
}

/// Two parts of the raw offset met on the way.
struct Contact {
    /// The part of the move at which they met.
    s: f64,
    /// The loops that met.
    loops: Vec<usize>,
}

/// How the move of `swept` is to be made (module docs), split at the part `between` of the way
/// from one contact to the next.
///
/// # Errors
///
/// [`OffsetError::Exhausted`]; [`OffsetError::Stopped`].
pub(super) fn split(
    swept: &[Swept],
    between: f64,
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Split, OffsetError> {
    let (corners, edges) = parts(swept, tol);
    let mut turned: Vec<(f64, &Part)> = edges
        .iter()
        .filter_map(|e| e.turns(tol).map(|s| (s, e)))
        .collect();
    turned.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fastest = corners
        .iter()
        .map(|c| c.ends[0].to - c.ends[0].from)
        .fold(0.0, |m: f64, v| m.max(v.length()));
    if fastest <= tol {
        return Ok(Split::Whole);
    }
    let mut met = on_faces(swept, &corners, tol, budget, stop)?;
    met.extend(across(&edges, tol, budget, stop)?);
    met.sort_by(|a, b| a.s.total_cmp(&b.s));
    spend(budget, stop, met.len())?;
    let one = tol / fastest;
    // The loops that have met something at an earlier moment, and which hang together by that.
    let mut before: Vec<bool> = vec![false; swept.len()];
    let mut hangs: Vec<usize> = (0..swept.len()).collect();
    // Where each loop first has an edge turned round.
    let mut turns: Vec<f64> = vec![f64::INFINITY; swept.len()];
    for (s, e) in &turned {
        for &l in &e.loops {
            if let Some(t) = turns.get_mut(l) {
                *t = t.min(*s);
            }
        }
    }
    let mut last = 0.0;
    for group in met.chunk_by(|a, b| b.s - a.s <= one) {
        let (Some(start), Some(end)) = (group.first(), group.last()) else {
            continue;
        };
        let mut again = false;
        for c in group {
            let Some(to) = c.loops.first().map(|&l| get(&hangs, l, l)) else {
                continue;
            };
            spend(budget, stop, swept.len() / 8 + 1)?;
            let with: Vec<usize> = c.loops.iter().map(|&l| get(&hangs, l, l)).collect();
            for h in hangs.iter_mut().filter(|h| with.contains(h)) {
                *h = to;
            }
            // Whether anything of what hangs together has turned round. Without that every place is
            // crossed as each face alone crosses it, and one go gives each its place.
            let round = hangs
                .iter()
                .zip(&turns)
                .any(|(&h, &t)| h == to && t <= end.s + one);
            again |= round && c.loops.iter().any(|&l| get(&before, l, false));
        }
        if again {
            return Ok(if start.s - last < APART * one {
                Split::Unordered
            } else {
                Split::At(last + (start.s - last) * between)
            });
        }
        let from = turned.partition_point(|e| e.0 < start.s - one);
        let to = turned.partition_point(|e| e.0 <= end.s + one);
        let now = turned.get(from..to).unwrap_or_default();
        let now: Vec<&Part> = now.iter().map(|e| e.1).collect();
        let at = 0.5 * (start.s + end.s);
        let here: Vec<&Part> = edges
            .iter()
            .filter(|e| {
                group
                    .iter()
                    .any(|c| e.loops.iter().any(|l| c.loops.contains(l)))
            })
            .collect();
        spend(budget, stop, edges.len())?;
        if turns_twice(swept, &edges, &now, at, tol, budget, stop)?
            || neck_closes(swept, &here, at, tol, budget, stop)?
        {
            return Ok(if end.s - start.s > one {
                Split::Unordered
            } else {
                Split::At(at)
            });
        }
        for l in group.iter().flat_map(|c| c.loops.iter().copied()) {
            if let Some(b) = before.get_mut(l) {
                *b = true;
            }
        }
        last = end.s;
    }
    Ok(Split::Whole)
}

/// Whether something is turned inside out in two directions at one moment, `turned` the edges
/// whose two corners come together and pass then.
///
/// Such edges hang together at their corners, as the outline of a square hole's mouth does,
/// however the faces round it are split. In one direction the part winds as stock over stock (or
/// as nothing in the open) and is read rightly. In two it winds as it did before. In three, all of a
/// closed piece's faces with it, it is inside out again and read rightly; a pit or a bump on a face
/// that goes on would come out on the face's other side.
///
/// Where the edges are not a whole outline two corners may only be passing each other
/// ([`corners_pass`]).
fn turns_twice(
    swept: &[Swept],
    edges: &[Part],
    turned: &[&Part],
    at: f64,
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<bool, OffsetError> {
    // Each corner with a name for the part it hangs together with.
    let mut hangs: BTreeMap<Way, usize> = BTreeMap::new();
    for (i, e) in turned.iter().enumerate() {
        spend(budget, stop, hangs.len() + 1)?;
        let ends = e.ends.map(|t| t.key());
        let with = ends.map(|k| hangs.get(&k).copied().unwrap_or(i));
        for of in hangs.values_mut().filter(|of| with.contains(of)) {
            *of = i;
        }
        hangs.extend(ends.map(|k| (k, i)));
    }
    let part = |t: Track| hangs.get(&t.key()).copied();
    let mut ways: BTreeMap<usize, Vec<Vec3>> = BTreeMap::new();
    for e in turned {
        if let Some(p) = part(e.ends[0]) {
            ways.entry(p).or_default().push(e.along);
        }
    }
    for (p, ways) in ways {
        let Some(&a) = ways.first() else { continue };
        let Some(b) = ways
            .iter()
            .map(|w| a.cross(*w))
            .find(|b| b.length() > SQUARE)
        else {
            continue;
        };
        if ways.iter().all(|w| w.dot(b).abs() <= SQUARE) {
            let here = |t: Track| part(t) == Some(p);
            spend(budget, stop, edges.len() + swept.len())?;
            if !corners_pass(swept, edges, b * (1.0 / b.length()), at, tol, here) {
                return Ok(true);
            }
            continue;
        }
        spend(budget, stop, swept.len())?;
        for face in swept.chunk_by(|a, b| a.src == b.src) {
            let corners = || {
                face.iter()
                    .flat_map(|l| (0..l.from.len()).map(|i| part(l.corner(i)) == Some(p)))
            };
            if corners().any(|c| c) && !corners().all(|c| c) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether a neck closes both ways across at the part `at` of the move: two of its long edges, across
/// from each other, come onto one line along a length. Its ends need show nothing of it: a neck as
/// wide as it is high between two halls of its own height has no edge across it.
///
/// Each of the two edges is a corner of the same kind, of the stock or of the space, and lies
/// within the other's: what is between them is of that kind, and goes. Where the tips of two
/// pieces pass each other the kinds are the other way round, and nothing goes.
fn neck_closes(
    swept: &[Swept],
    edges: &[&Part],
    at: f64,
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<bool, OffsetError> {
    // Each edge with its two normals, and 1 for a corner of the space, -1 for one of the stock.
    let mut corners: Vec<(&Part, [Vec3; 2], f64)> = Vec::new();
    for &e in edges {
        spend(budget, stop, 1)?;
        let [a, b] = e.ends;
        let &[la, lb] = e.loops.as_slice() else {
            continue;
        };
        let (Some(one), Some(two)) = (swept.get(la), swept.get(lb)) else {
            continue;
        };
        let run = (b.at(at) - a.at(at)).dot(e.along);
        let ahead = (0..one.from.len())
            .any(|i| one.corner(i).key() == a.key() && one.corner(i + 1).key() == b.key());
        let along = if ahead { e.along } else { -e.along };
        let bends = two.n.dot(one.n.cross(along));
        if run > tol && bends.abs() > SQUARE {
            corners.push((e, [one.n, two.n], bends.signum()));
        }
    }
    for (i, (e, ns, kind)) in corners.iter().enumerate() {
        spend(budget, stop, corners.len() / 8 + 1)?;
        for (f, ms, other) in corners.iter().skip(i + 1) {
            if kind != other || e.along.cross(f.along).length() > SQUARE {
                continue;
            }
            let across = |s: f64| {
                let v = f.ends[0].at(s) - e.ends[0].at(s);
                v - e.along * v.dot(e.along)
            };
            let was = across(0.0);
            let within = ns.iter().all(|n| n.dot(was) * kind > tol)
                && ms.iter().all(|m| m.dot(was) * kind < -tol);
            if !within || across(at).length() > 4.0 * tol {
                continue;
            }
            let span = |p: &Part| {
                let [p, q] = p.ends.map(|t| t.at(at).dot(e.along));
                (p.min(q), p.max(q))
            };
            let (a, b) = (span(e), span(f));
            if a.1.min(b.1) - a.0.max(b.0) > 4.0 * tol {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the edges that turn round square to `along` at the part `at` of the move, at the corners
/// `here`, are those of two corners of the stock passing each other, and nothing closes there.
///
/// Two chambers that meet along an overlap come apart so: each has its corner, and the outline of
/// the opening between them turns round on the faces across its ends. Told only where every edge
/// there runs along `along` or square to it, so that beside the place all is a prism. There a gap
/// or a piece closes only where a wall does, between two of its edges that run side by side.
fn corners_pass(
    swept: &[Swept],
    edges: &[Part],
    along: Vec3,
    at: f64,
    tol: f64,
    here: impl Fn(Track) -> bool,
) -> bool {
    let mut place = None;
    for e in edges {
        let Some(&end) = e.ends.iter().find(|&&t| here(t)) else {
            continue;
        };
        place = Some(end.at(at));
        let runs = e.along.dot(along).abs();
        if runs > SQUARE && e.along.cross(along).length() > SQUARE {
            return false;
        }
    }
    let Some(place) = place else { return false };
    let aside = |p: Vec3| (p - along * p.dot(along)).length();
    let near = 4.0 * tol;
    for l in swept {
        let corners = || (0..l.from.len()).map(|i| l.corner(i));
        if corners().all(&here) {
            return false;
        }
        if l.n.dot(along).abs() > SQUARE {
            continue;
        }
        // The wall's edges along the prism that come to the place, each with its two ends.
        let beside: Vec<[Track; 2]> = corners()
            .zip((1..=l.from.len()).map(|i| l.corner(i)))
            .map(|(a, b)| [a, b])
            .filter(|[a, b]| {
                let runs = b.at(at) - a.at(at);
                runs.length() > tol && aside(runs) <= near && aside(a.at(at) - place) <= near
            })
            .collect();
        for (i, a) in beside.iter().enumerate() {
            for b in beside.get(i + 1..).unwrap_or_default() {
                let span = |e: &[Track; 2]| {
                    let [p, q] = e.map(|t| t.at(at).dot(along));
                    (p.min(q), p.max(q))
                };
                let (a, b) = (span(a), span(b));
                if a.1.min(b.1) - a.0.max(b.0) > near {
                    return false;
                }
            }
        }
    }
    true
}

/// The corners and the edges of the raw offset, each once.
fn parts(swept: &[Swept], tol: f64) -> (Vec<Part>, Vec<Part>) {
    let mut corners: BTreeMap<Way, Shared<Track>> = BTreeMap::new();
    let mut edges: BTreeMap<[Way; 2], Shared<[Track; 2]>> = BTreeMap::new();
    for (l, face) in swept.iter().enumerate() {
        for i in 0..face.from.len() {
            let (a, b) = (face.corner(i), face.corner(i + 1));
            let (ka, kb) = (a.key(), b.key());
            let on = &mut corners.entry(ka).or_insert((a, Vec::new())).1;
            if on.last() != Some(&l) {
                on.push(l);
            }
            if ka != kb {
                let key = if ka < kb { [ka, kb] } else { [kb, ka] };
                edges.entry(key).or_insert(([a, b], Vec::new())).1.push(l);
            }
        }
    }
    let corners = corners.into_values().map(|(t, loops)| Part {
        ends: [t, t],
        along: Vec3::ZERO,
        loops,
        reach: Reach::of([t], tol),
    });
    let edges = edges.into_values().filter_map(|(ends, loops)| {
        let [a, b] = ends;
        let (was, is) = (b.from - a.from, b.to - a.to);
        let long = if was.length() > tol { was } else { is };
        (long.length() > tol).then(|| Part {
            ends,
            along: long * (1.0 / long.length()),
            loops,
            reach: Reach::of(ends, tol),
        })
    });
    (corners.collect(), edges.collect())
}

/// The part of the move at which a function that goes evenly from `was` to `is` is zero, where it
/// does not start or end there.
fn passes(was: f64, is: f64, tol: f64) -> Option<f64> {
    let through = (was > tol && is < -tol) || (was < -tol && is > tol);
    through.then(|| was / (was - is))
}

/// Where corners meet faces.
fn on_faces(
    swept: &[Swept],
    corners: &[Part],
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<Contact>, OffsetError> {
    let mut met = Vec::new();
    let mut from = 0;
    for face in swept.chunk_by(|a, b| a.src == b.src) {
        let base = from;
        from += face.len();
        let Some(me) = face.first() else { continue };
        spend(budget, stop, corners.len() / 8 + 1)?;
        let tracks = face
            .iter()
            .flat_map(|l| (0..l.from.len()).map(|i| l.corner(i)));
        let reach = Reach::of(tracks, tol);
        for c in corners.iter().filter(|c| c.reach.meets(&reach)) {
            let way = c.ends[0];
            let was = me.n.dot(way.from) - me.h;
            let is = me.n.dot(way.to) - me.h - me.d;
            let Some(s) = passes(was, is, tol) else {
                continue;
            };
            spend(budget, stop, face.iter().map(|l| l.from.len()).sum())?;
            let on = holding(face, me.n, way.at(s), s, tol);
            if !on.is_empty() {
                let on = on.into_iter().map(|l| base + l);
                let loops = on.chain(c.loops.iter().copied()).collect();
                met.push(Contact { s, loops });
            }
        }
    }
    Ok(met)
}

/// Which loops of `face` hold `p`, a point of its plane, at the part `s` of the move: the ones
/// it is on, else every one where it is inside the face, else none.
fn holding(face: &[Swept], n: Vec3, p: Vec3, s: f64, tol: f64) -> Vec<usize> {
    let hint = if n.x.abs() < 0.6 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let Some(frame) = Frame::new(p.to_point(), n, hint) else {
        return (0..face.len()).collect();
    };
    let (x, y) = (frame.x().as_vec(), frame.y().as_vec());
    let here = Point2::new(0.0, 0.0);
    let (mut on, mut round) = (Vec::new(), 0);
    for (k, l) in face.iter().enumerate() {
        let at: Vec<Point2> = (0..l.from.len())
            .map(|i| {
                let q = l.corner(i).at(s) - p;
                Point2::new(q.dot(x), q.dot(y))
            })
            .collect();
        let near = |i: usize| -> Vec2 {
            from_segment(here, get(&at, i, here), get(&at, (i + 1) % at.len(), here))
        };
        if (0..at.len()).any(|i| near(i).length() <= tol) {
            on.push(k);
        }
        round += wind(&at, here);
    }
    if on.is_empty() && round != 0 {
        on = (0..face.len()).collect();
    }
    on
}

/// Where edges meet edges across.
fn across(
    edges: &[Part],
    tol: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<Contact>, OffsetError> {
    let mut order: Vec<&Part> = edges.iter().collect();
    order.sort_by(|a, b| a.reach.lo.x.total_cmp(&b.reach.lo.x));
    let mut met = Vec::new();
    for (i, a) in order.iter().enumerate() {
        let after = order.get(i + 1..).unwrap_or_default();
        let near = after.partition_point(|b| b.reach.lo.x <= a.reach.hi.x);
        spend(budget, stop, near / 8 + 1)?;
        for b in after.iter().take(near) {
            if !a.reach.meets(&b.reach) {
                continue;
            }
            let n = a.along.cross(b.along);
            let size = n.length();
            if size <= SQUARE {
                continue;
            }
            let n = n * (1.0 / size);
            let gap = |s: f64| b.ends[0].at(s) - a.ends[0].at(s);
            let Some(s) = passes(n.dot(gap(0.0)), n.dot(gap(1.0)), tol) else {
                continue;
            };
            // How far along each edge the two lines meet, then.
            let g = gap(s);
            let on = |e: &Part, t: f64| {
                let end = (e.ends[1].at(s) - e.ends[0].at(s)).dot(e.along);
                t >= end.min(0.0) - tol && t <= end.max(0.0) + tol
            };
            let ta = g.cross(b.along).dot(n) / size;
            let tb = g.cross(a.along).dot(n) / size;
            if on(a, ta) && on(b, tb) {
                let loops = a.loops.iter().chain(&b.loops).copied().collect();
                met.push(Contact { s, loops });
            }
        }
    }
    Ok(met)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use scx_boolean::{BooleanOp, boolean};
    use scx_brep::op::{NoTrace, Scratch, Settings};
    use scx_brep::{Brep, Document, FaceId};
    use scx_num::units::Length;
    use scx_num::vector3d::Point3;

    use super::*;
    use crate::join::staged;
    use crate::planar::{Planar, planar_offset};

    /// Whole numbers in a row that tells nothing, the same every time.
    struct Row(u64);

    impl Row {
        fn below(&mut self, n: u64) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            f64::from(u32::try_from((self.0 >> 33) % n).unwrap())
        }
    }

    /// Whether the move was split, and what it made: the volume, the lumps and the faces.
    type Made = (bool, Option<(f64, usize, usize)>);

    fn made(b: &Brep, asks: &[(FaceId, Length)], between: f64) -> Made {
        let doc = Document::default();
        let settings = Settings::new();
        let (mut scratch, stop) = (Scratch::new(), Stop::new());
        let cx = &mut scx_brep::op::Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let budget = &mut Budget::unlimited();
        let (split, body) = match planar_offset(b, asks, Some(between), budget, cx) {
            Ok(Some(Planar::Closes { at })) => {
                let done = staged(b, asks, at, between, budget, cx);
                (true, done.ok().map(|d| d.body))
            }
            Ok(Some(Planar::Solid(built))) => (false, Some(built.0)),
            _ => (false, None),
        };
        let read = |b: Brep| {
            let to = scx_mass::RelAccuracy::new(1e-10).unwrap();
            let v = scx_mass::volume(&b, to, &mut Scratch::new(), budget, &stop).unwrap();
            (v.value, b.lumps().count(), b.faces().count())
        };
        (split, body.map(read))
    }

    /// Pits of random boxes in a cube, and bodies of them, every face moved, by one distance or by
    /// another along each axis: what is made does not depend on where between two contacts the
    /// move is split. An answer that did would be wrong by one of the two at least.
    #[test]
    fn where_a_move_is_split_does_not_show() {
        let doc = Document::default();
        let cx = &mut scx_brep::op::PlainCx::new();
        let block = |lo: [f64; 3], size: [f64; 3], cx: &mut scx_brep::op::Cx<'_>| {
            let at = Point3::new(lo[0], lo[1], lo[2]);
            let at = Frame::new(at, Vec3::Z, Vec3::X).unwrap();
            scx_make::block(&at, size.map(Length::from_mm), cx)
                .unwrap()
                .body
        };
        let mut splits = 0;
        for seed in 0..60 {
            let cx = &mut cx.cx(&doc);
            let mut row = Row(seed * 7919 + 13);
            for _ in 0..40 {
                row.below(2);
            }
            let pit = seed % 2 == 0;
            let mut boxes = Vec::new();
            for _ in 0..3 {
                let size = [0; 3].map(|_| 2. + row.below(9));
                let lo = size.map(|w| 3. + row.below(14 - w as u64));
                boxes.push(block(lo, size, cx));
            }
            let (mut b, op) = if pit {
                (block([0.; 3], [20.; 3], cx), BooleanOp::Subtract)
            } else {
                (boxes.remove(0), BooleanOp::Union)
            };
            for tool in &boxes {
                b = boolean(&b, tool, op, cx).unwrap().body;
            }
            for by in [[2., 2., 2.], [3., 1., 2.], [1., 1.5, 2.5]] {
                let out = if pit { 1. } else { -1. };
                let asks: Vec<(FaceId, Length)> = b
                    .faces()
                    .map(|f| {
                        let ps: Vec<Point3> = f.uses().map(|u| u.start().point()).collect();
                        let level = |r: fn(&Point3) -> f64| {
                            ps.iter().all(|p| (r(p) - r(&ps[0])).abs() < 1e-9)
                        };
                        let axis = if level(|p| p.x) {
                            0
                        } else if level(|p| p.y) {
                            1
                        } else {
                            2
                        };
                        (f.id(), Length::from_mm(out * by[axis]))
                    })
                    .collect();
                let (split, is) = made(&b, &asks, BETWEEN);
                splits += usize::from(split);
                for between in [0.31, 0.5, 0.83] {
                    let other = made(&b, &asks, between);
                    let same = match (is, other.1) {
                        (Some(a), Some(b)) => (a.0 - b.0).abs() < 1e-6 && (a.1, a.2) == (b.1, b.2),
                        (a, b) => a.is_none() && b.is_none(),
                    };
                    assert!(
                        same && split == other.0,
                        "seed {seed} by {by:?} split at {between}: {is:?}, {other:?}"
                    );
                }
            }
        }
        assert!(splits > 20, "only {splits} moves were split");
    }
}

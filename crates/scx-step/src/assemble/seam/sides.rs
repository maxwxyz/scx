// Written for solidcorex. Apache-2.0.
//! Which side of its rims a face on a closed surface, a sphere or a ring torus, is on
//! (scx#417).
//!
//! Anywhere else a loop run the wrong way round bounds nothing, so the face's sense is wrong
//! and is turned. On a sphere or a ring a rim bounds a patch and, run the other way, all the
//! rest: both are good faces, both close the shell, and one is wrong. The rest has no seam the
//! surface could be written by in uv, so left as read it comes in as the patch turned over.
//! What the file says settles it, in this order:
//!
//! - **Edges the face runs out and back.** Such an edge lies in the face, whatever way anything
//!   is turned, so the face is on its side of every rim. Two kinds are written alike. A seam that
//!   runs to the poles of the surface as the file places it belongs to the surface, and bounds
//!   the face in uv with the rims; a face so written stands as read. A seam that joins rim to
//!   rim, or runs on from one into the face and ends there, belongs to the loop: another program
//!   needed one bound where ISO 10303-42 allows several. It says the side and is then left out
//!   ([`Note::SeamsLeftOut`]), and the face gets a seam of its surface ([`Assembler::joined_rims`]).
//! - **Two rims or more, each run round the rest.** The other side of them all would be a patch
//!   apart from a patch, and no face is in two pieces ([`Assembler::sphere_outside`]).
//! - **The faces beside a single rim** ([`Assembler::settled_beside`]). A face whose own loops
//!   are proved the right way round, and which runs the edges it shares against this one as two
//!   faces of a shell do, says that the rim is written the right way too. Where the two are
//!   tangent along the edge it says more: a solid runs on smoothly there and does not fold back on
//!   itself, so the sense of this face is seen as well. A face beside on a closed surface too,
//!   its rim run round the rest as this one's is, says the same: two balls joined are each a ball
//!   less the cap inside the other.
//!
//! With nothing said the face stands as read, as it did.
//!
//! A sphere whose face is all but its rims' patches is then turned about its centre so that a seam
//! from pole to pole, or from a rim to a pole or the rim across, runs clear of them
//! ([`Assembler::seated_in_any`], [`Assembler::beside_patches`]).
//!
//! Which way a rim runs is read from its exact pcurves about an axis no rim meets, so neither the
//! way the file's axes point nor where it starts a loop changes the answer. A face beside is
//! read with its edges as far off it as they are proved to lie: a plane written a hair off its rim
//! says what it would say on it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_brep::{
    Draft, EdgeGeom, EdgeId, EdgeShape, FaceRecord, LoopRecord, ShellId, UvSide, VertexId,
    VertexRecord,
};
use scx_num::cert::{Basis, Cert, Claim, EdgeEnd, Method, Proofs, Reads, Recorded};
use scx_num::frame::{Frame, Sense};
use scx_num::units::{Accuracy, Length};
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::Approach;
use scx_surface::{Sphere, Surface};

use super::round_slit::{MAX_SLIT_POINTS, SLIT_SHARES};
use super::{Assembler, Lifted, Result, Seam, Work, poles};
use crate::assemble::{FaceIn, Reach, reversed};
use crate::import::{BuildError, Note};

/// The sine of the angle up to which two faces are tangent along an edge: far past what a file
/// rounds a fillet's tangency to, far short of a crease anyone draws.
const TANGENT: f64 = 1e-2;

/// A loop's uses.
type Loop = Vec<(EdgeId, Sense)>;

/// The rims of `loops` and the edges the loops run out and back along: each of those two uses
/// is cut out and what it joined is joined past it, so a loop that runs along seams between
/// rims falls into the rims, wherever it starts. `None` where no edge is used so, or one is used
/// more often or twice the same way.
fn rims_of(loops: &[Loop]) -> Option<(Vec<Loop>, Vec<EdgeId>)> {
    let uses: Vec<(EdgeId, Sense)> = loops.iter().flatten().copied().collect();
    let mut next: Vec<usize> = Vec::with_capacity(uses.len());
    for l in loops {
        let first = next.len();
        next.extend((1..=l.len()).map(|i| first + i % l.len()));
    }
    let mut at: BTreeMap<EdgeId, usize> = BTreeMap::new();
    let mut back: Vec<Option<usize>> = vec![None; uses.len()];
    let mut seams = Vec::new();
    for (i, &(e, s)) in uses.iter().enumerate() {
        let Some(&j) = at.get(&e) else {
            at.insert(e, i);
            continue;
        };
        let (&(_, other), slot) = (uses.get(j)?, back.get_mut(j)?);
        if other == s || slot.replace(i).is_some() {
            return None;
        }
        *back.get_mut(i)? = Some(j);
        seams.push(e);
    }
    if seams.is_empty() {
        return None;
    }
    let mut seen = vec![false; uses.len()];
    let mut rims = Vec::new();
    for start in 0..uses.len() {
        if back.get(start)?.is_some() || *seen.get(start)? {
            continue;
        }
        let mut rim = Vec::new();
        let mut i = start;
        // Every use is passed at most once: the walk is one cycle of a permutation.
        while !core::mem::replace(seen.get_mut(i)?, true) {
            rim.push(*uses.get(i)?);
            i = *next.get(i)?;
            while let Some(j) = *back.get(i)? {
                i = *next.get(j)?;
            }
        }
        rims.push(rim);
    }
    Some((rims, seams))
}

/// How a face is closed once its side is known.
enum Rest {
    /// On the sphere seated so, by this seam.
    Seamed(Surface, Seam),
    /// On the sphere seated with its axis through a rim's patch: the seam pass closes it there.
    Seated(Surface),
    /// By a ring's own two seams through this point of it.
    Boxed(Point2),
}

/// Whether `surface` is a ring torus, closed both ways with no pole.
fn ring(surface: &Surface) -> bool {
    matches!(surface, Surface::Torus(t) if t.pole().is_none())
}

/// `loops`, each run the other way.
fn turned(loops: &[Loop]) -> Vec<Loop> {
    loops.iter().map(|l| reversed(l)).collect()
}

/// The point of `surface` nearest `p`, in uv.
fn nearest(surface: &Surface, p: Point3, work: &mut Work<'_>) -> Option<Point2> {
    surface
        .invert(p, None, None, work.budget, work.stop)
        .ok()
        .map(|i| i.into_foot().at)
}

impl Assembler<'_> {
    /// Closes face `fi`, on a sphere or a ring torus, round its rims where its loops run seams
    /// that are not the surface's own (module docs). Returns whether it was such a face; `false`
    /// leaves it as read.
    pub(super) fn joined_rims(&mut self, fi: usize, work: &mut Work<'_>) -> Result<bool> {
        let Some(f) = self.faces.get(fi) else {
            return Ok(false);
        };
        let surface = f.surface.clone();
        if !matches!(surface, Surface::Sphere(_) | Surface::Torus(_)) {
            return Ok(false);
        }
        let Some((rims, seams)) = rims_of(&f.loops) else {
            return Ok(false);
        };
        let (entity, natural) = (f.entity, f.natural);
        // Bounded by seams alone it is the whole surface, whichever way they run.
        if rims.is_empty() {
            self.seamed.push(entity);
            return Ok(false);
        }
        if !(matches!(surface, Surface::Sphere(_)) || ring(&surface)) || !f.points.is_empty() {
            return Ok(false);
        }
        let gone: BTreeSet<EdgeId> = seams.iter().copied().collect();
        // As the face's sense says, then as the other sense would have it: a file with a wrong
        // sense says the side by its seams all the same.
        for turn in [false, true] {
            let about = |loops: &[Loop]| {
                if natural == turn {
                    turned(loops)
                } else {
                    loops.to_vec()
                }
            };
            let nat = about(&rims);
            let stands = if matches!(surface, Surface::Sphere(_)) {
                Some(self.stands_on_sphere(&surface, &nat, &seams, work)?)
            } else {
                let whole = self.faces.get(fi).map(|f| about(&f.loops));
                self.stands_on_ring(&surface, &nat, &whole.unwrap_or_default(), work)?
            };
            if stands != Some(false) {
                if stands.is_some() {
                    self.seamed.push(entity);
                }
                return Ok(false);
            }
            // An edge another face uses too is no seam of this one.
            if !turn && self.uses_of(&gone, work)?.values().any(|&n| n != 2) {
                return Ok(false);
            }
            let rest = match &surface {
                Surface::Sphere(s) => self.round_seams(s, &nat, &seams, entity, work)?,
                _ => self.off_patches(&surface, &nat, &seams, work)?,
            };
            let Some(rest) = rest else { continue };
            if let Some(f) = self.faces.get_mut(fi) {
                f.loops = rims;
                f.given.clear();
                f.natural = natural != turn;
                if let Rest::Seamed(s, _) | Rest::Seated(s) = &rest {
                    f.surface = s.clone();
                }
            }
            if turn {
                self.notes.push(Note::TurnedFace { face: entity });
            }
            self.notes.push(Note::SeamsLeftOut {
                face: entity,
                edges: gone.len(),
            });
            match rest {
                Rest::Seamed(_, seam) => {
                    self.add_seam(fi, entity, seam)?;
                    self.leave_out(&gone, work)?;
                }
                Rest::Seated(_) => {
                    self.leave_out(&gone, work)?;
                    self.seam_face(fi, work)?;
                }
                Rest::Boxed(at) => {
                    self.leave_out(&gone, work)?;
                    self.box_ring(fi, entity, &surface, at)?;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Leaves out the points the file gives face `fi`, on a sphere or a ring torus, by a
    /// `VERTEX_LOOP` that is at no pole ([`Note::PointsLeftOut`]), with the vertices only they
    /// used. ISO 10303-42 has such a bound for the point a sphere's or a cone's parameters
    /// run together in, where it stands for the pole. Anywhere else on these surfaces it bounds
    /// nothing, and the face is what its other bounds say: all of a sphere where there is none,
    /// which is then given its seam here. A ring with no bound but points waits, as in the pin
    /// (#22997). A point on the face's edges is on a loop already, and goes unnoted. Returns
    /// whether the face is done.
    pub(super) fn leave_out_points(&mut self, fi: usize, work: &mut Work<'_>) -> Result<bool> {
        let Some(f) = self.faces.get(fi) else {
            return Ok(false);
        };
        let ball = matches!(f.surface, Surface::Sphere(_));
        if f.points.is_empty() || !(ball || ring(&f.surface) && !f.loops.is_empty()) {
            return Ok(false);
        }
        let ps = poles(&f.surface);
        let gone: BTreeSet<VertexId> = f
            .points
            .iter()
            .copied()
            .filter(|&v| !self.at_poles(&[v], &ps))
            .collect();
        if gone.is_empty() {
            return Ok(false);
        }
        let on: BTreeSet<VertexId> = f
            .loops
            .iter()
            .flatten()
            .filter_map(|&(e, _)| self.edge_in(e))
            .flat_map(|e| e.ends)
            .collect();
        let (entity, points) = (f.entity, gone.difference(&on).count());
        let whole = f.loops.is_empty() && f.points.len() == gone.len();
        let surface = f.surface.clone();
        let uses: usize = self.faces.iter().map(|f| f.points.len()).sum();
        work.charge(self.edges.len() + self.vertices.len() + uses)?;
        if let Some(f) = self.faces.get_mut(fi) {
            f.points.retain(|v| !gone.contains(v));
        }
        self.free(gone);
        if points > 0 {
            self.notes.push(Note::PointsLeftOut {
                face: entity,
                points,
            });
        }
        if whole && let Some(seam) = self.whole_sphere(&surface, &mut Vec::new(), 0.0)? {
            self.add_seam(fi, entity, seam)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Whether a face on a sphere with `rims` (about the natural normal) and `seams` is bounded
    /// in uv as the file places the sphere. The poles say it: `u` is every angle at once at a
    /// pole, so a face that holds one must have it on its loop, where a collapsed edge spans the
    /// turn. Each pole must be at an end of a seam and in no rim's patch, or in one rim's patch
    /// alone (in two, the rims contradict each other). `false` too where a rim runs through a
    /// pole or does not lift: nothing is known by this frame.
    fn stands_on_sphere(
        &self,
        surface: &Surface,
        rims: &[Loop],
        seams: &[EdgeId],
        work: &mut Work<'_>,
    ) -> Result<bool> {
        let ps = poles(surface);
        // The rims with the lower pole, and with the upper, in their patch.
        let (mut low, mut high) = (0_usize, 0_usize);
        for l in rims {
            if self.through_a_pole(l, surface) {
                return Ok(false);
            }
            let Some(x) = self.lift(l, surface, &ps, work) else {
                return Ok(false);
            };
            // The face lies left of its rim: above one that runs with `u`.
            let (below, above) = match x.turns {
                [1, 0] => (true, false),
                [-1, 0] => (false, true),
                [0, 0] => match self.region(surface, core::slice::from_ref(l), work)? {
                    Some(patch) => (patch, patch),
                    None => return Ok(false),
                },
                _ => return Ok(false),
            };
            low += usize::from(below);
            high += usize::from(above);
        }
        let reach = self.allowance();
        let reached = |p: Point3| {
            seams
                .iter()
                .filter_map(|&e| self.edge_in(e))
                .flat_map(|e| e.ends)
                .filter_map(|v| self.point_of(v))
                .any(|q| (q - p).length() <= reach)
        };
        Ok(ps
            .iter()
            .zip([low, high])
            .all(|(p, rims)| rims == usize::from(!reached(p.point))))
    }

    /// Whether a face on a ring torus with the loops `whole` (about the natural normal), its
    /// rims `rims`, is bounded in uv as written: a rim winds round the ring, or its loops bound a
    /// region and no two rims are each a patch of their own. `None` where that does not show, a rim
    /// that does not lift or loops whose sign is not decided: the face then stays as read, but its
    /// seams are no proof of its side.
    fn stands_on_ring(
        &self,
        surface: &Surface,
        rims: &[Loop],
        whole: &[Loop],
        work: &mut Work<'_>,
    ) -> Result<Option<bool>> {
        // Beside a rim that winds round the ring the patches have one side only. Asked first: it
        // spares every rounded edge that runs round, its two rims and its seam, the search below.
        for l in rims {
            match self.lift(l, surface, &[], work) {
                Some(x) if x.turns == [0, 0] => {}
                other => return Ok(other.map(|_| true)),
            }
        }
        match self.region(surface, whole, work)? {
            Some(true) => {}
            other => return Ok(other),
        }
        let mut patches = 0_usize;
        for l in rims {
            let patch = self.region(surface, core::slice::from_ref(l), work)? == Some(true);
            patches += usize::from(patch);
        }
        Ok(Some(patches < 2))
    }

    /// The face on `sphere` round `rims` (about the natural normal) that `seams` lie in:
    /// seated with its upper pole on a seam, where every rim must run round the rest or be the
    /// one rim that bounds the cap about that pole ([`Self::seat_at`], which places its seam
    /// too). Where no meridian from such a point is clear of all the rims, about an axis through
    /// one rim's patch. `None` where the seams are not on the left of every rim.
    fn round_seams(
        &mut self,
        sphere: &Sphere,
        rims: &[Loop],
        seams: &[EdgeId],
        entity: u64,
        work: &mut Work<'_>,
    ) -> Result<Option<Rest>> {
        let points = self.points_along(seams);
        if let Some((seated, seam)) = self.seat_at(sphere, points, rims, entity, work)? {
            return Ok(Some(Rest::Seamed(seated, seam)));
        }
        if rims.len() < 2 {
            return Ok(None);
        }
        Ok(self.seated_in_any(sphere, rims, work)?.map(Rest::Seated))
    }

    /// `sphere` seated with its axis through the patch of one of `rims` and off all the others'
    /// ([`Self::seated_in`]), or else through two of them: on a ball cut flat like a die each
    /// rim has another across from it.
    fn seated_in_any(
        &self,
        sphere: &Sphere,
        rims: &[Loop],
        work: &mut Work<'_>,
    ) -> Result<Option<Surface>> {
        for across in [false, true] {
            for i in 0..rims.len() {
                let seated = self.seated_in(sphere, rims, i, across, work)?;
                if seated.is_some() {
                    return Ok(seated);
                }
            }
        }
        Ok(None)
    }

    /// `sphere` seated with its upper pole at the middle of the points of `rim`; `None` where
    /// they have none.
    fn seated_amid(
        &self,
        sphere: &Sphere,
        rim: &Loop,
        work: &mut Work<'_>,
    ) -> Option<(Surface, Point3)> {
        let surface = Surface::Sphere(*sphere);
        let lifted = self.lift(rim, &surface, &poles(&surface), work)?;
        let centre = sphere.frame().origin();
        let mut sum = Vec3::default();
        let mut n = 0.0;
        for u in &lifted.uses {
            let e = self.edge_in(u.edge)?;
            for &t in &u.ts {
                sum += e.curve.point(t) - centre;
                n += 1.0;
            }
        }
        let start = self.point_of(lifted.uses.first()?.start)?;
        let middle = sum * (1.0 / n);
        let f = Frame::new(centre, middle, start - centre)?;
        let seated = Sphere::new(f, sphere.radius(), sphere.sense()).ok()?;
        Some((Surface::Sphere(seated), centre + middle))
    }

    /// `sphere` seated with its upper pole in the patch of rim `i` of `rims` (about the natural
    /// normal), where every other rim runs round the rest about that axis, but for one that has
    /// the lower pole in its patch where `across`; `None` where that is not so. The pole is at
    /// the middle of the rim's points, and must be on the rim's right.
    fn seated_in(
        &self,
        sphere: &Sphere,
        rims: &[Loop],
        i: usize,
        across: bool,
        work: &mut Work<'_>,
    ) -> Result<Option<Surface>> {
        let Some((seated, _)) = rims
            .get(i)
            .and_then(|rim| self.seated_amid(sphere, rim, work))
        else {
            return Ok(None);
        };
        let ps = poles(&seated);
        let mut opposite = false;
        for (j, l) in rims.iter().enumerate() {
            let Some(x) = self.lift(l, &seated, &ps, work) else {
                return Ok(None);
            };
            let settled = if j == i {
                x.turns == [-1, 0]
            } else if self.through_a_pole(l, &seated) {
                false
            } else if x.turns == [1, 0] {
                across && !core::mem::replace(&mut opposite, true)
            } else {
                x.turns == [0, 0] && self.clockwise(&seated, l, work)?
            };
            if !settled {
                return Ok(None);
            }
        }
        Ok(Some(seated))
    }

    /// The middle of each of `rims` (about the natural normal) that runs round the rest of a
    /// patch its middle lies beside, as a pocket bent like a C does, and then the file's own
    /// pole: points of the face where the sphere may be seated with both poles off the patches
    /// ([`Self::seat_at`]). Empty where no rim is bent so.
    fn beside_patches(
        &self,
        sphere: &Sphere,
        rims: &[Loop],
        work: &mut Work<'_>,
    ) -> Result<Vec<Point3>> {
        let mut points = Vec::new();
        for rim in rims {
            let Some((seated, middle)) = self.seated_amid(sphere, rim, work) else {
                continue;
            };
            if !self.through_a_pole(rim, &seated)
                && self
                    .lift(rim, &seated, &poles(&seated), work)
                    .is_some_and(|x| x.turns == [0, 0])
                && self.clockwise(&seated, rim, work)?
            {
                points.push(middle);
            }
        }
        if !points.is_empty() {
            let own = poles(&Surface::Sphere(*sphere));
            points.extend(own.first().map(|p| p.point));
        }
        Ok(points)
    }

    /// The face on the ring torus `surface` that is all of it but the patches of `rims` (about
    /// the natural normal), closed by the ring's two seams clear of them ([`Self::ring_clear`]):
    /// every rim runs clockwise, and `seams` lie off every patch. `None` where that is not so.
    fn off_patches(
        &self,
        surface: &Surface,
        rims: &[Loop],
        seams: &[EdgeId],
        work: &mut Work<'_>,
    ) -> Result<Option<Rest>> {
        let Surface::Torus(torus) = surface else {
            return Ok(None);
        };
        let sides = [ShellId::from_raw(0); 2];
        let mut holes = Vec::with_capacity(rims.len());
        let mut lifted: Vec<Lifted> = Vec::with_capacity(rims.len());
        for l in rims {
            let hole = self
                .written(surface, core::slice::from_ref(l), work)?
                .map(|r| FaceRecord::new(surface.clone(), sides, r))
                .filter(|r| r.is_bounded_region() == Some(false));
            let (Some(hole), Some(x)) = (hole, self.lift(l, surface, &[], work)) else {
                return Ok(None);
            };
            holes.push(hole);
            lifted.push(x);
        }
        // One rim run round the rest is a patch turned over as well as it is the rest: a point
        // of a seam off the patch tells them apart.
        let mut off = rims.len() > 1;
        for p in self.points_along(seams) {
            let Some(uv) = nearest(surface, p, work) else {
                continue;
            };
            let at: Vec<_> = holes.iter().map(|h| h.contains_uv(uv)).collect();
            if at.contains(&Some(UvSide::Outside)) {
                return Ok(None);
            }
            off |= at.iter().all(|&s| s == Some(UvSide::Inside));
        }
        Ok(off
            .then(|| self.ring_clear(torus, &lifted))
            .flatten()
            .map(Rest::Boxed))
    }

    /// The records of `loops` on `surface` where the exact writer cannot place them: an edge lies
    /// off it by more than that writer takes or has no closed form there, or a loop runs through
    /// a pole. They are written as the body's records are once its gaps are recorded, each edge
    /// within its proved gap and each corner within its edges' ends, with a collapsed edge at
    /// each joint at a pole, but on a draft of these loops alone, since the gap pass has not run
    /// yet. Read for the way the loops run and for nothing else.
    pub(super) fn projected(
        &self,
        surface: &Surface,
        loops: &[Loop],
        work: &mut Work<'_>,
    ) -> Result<Option<Vec<LoopRecord>>> {
        let zone = self.doc.resolution().zone().mm();
        let recorded = |upper: f64, claim: Claim| {
            let bound = Length::from_mm(upper);
            Accuracy::new(bound).filter(|_| upper > zone).map(|acc| {
                Arc::new(Recorded {
                    acc,
                    basis: Basis::Certified(Cert {
                        claim,
                        bound,
                        method: Method::Interval,
                        reads: Reads::NONE,
                    }),
                })
            })
        };
        let mut draft = Draft::new();
        let mut corners: BTreeMap<VertexId, (VertexId, f64)> = BTreeMap::new();
        let mut edges: BTreeMap<EdgeId, EdgeId> = BTreeMap::new();
        let mut placed: BTreeMap<EdgeId, [VertexId; 2]> = BTreeMap::new();
        for &(e, _) in loops.iter().flatten() {
            if edges.contains_key(&e) {
                continue;
            }
            let Some(x) = self.edge_in(e) else {
                return Ok(None);
            };
            let (gap, _) = Self::edge_gap(
                Reach::document(zone),
                x.entity,
                (x.id, &x.curve, x.interval),
                surface,
                work.budget,
                work.stop,
            )?;
            let mut ends = x.ends;
            let at = [
                (EdgeEnd::Start, x.interval.min()),
                (EdgeEnd::End, x.interval.max()),
            ];
            for (v, (end, t)) in ends.iter_mut().zip(at) {
                let Some(p) = self.point_of(*v) else {
                    return Ok(None);
                };
                let off = (x.curve.point(t) - p).length();
                let (id, worst) = match corners.get(v) {
                    Some(&c) => c,
                    None => (draft.add_vertex(VertexRecord::new(p))?, 0.0),
                };
                if off > worst
                    && let Some(vx) = draft.vertex_mut(id)
                {
                    vx.accuracy = recorded(off, Claim::EndsAtVertex(end));
                }
                corners.insert(*v, (id, off.max(worst)));
                *v = id;
            }
            let mut edge = EdgeGeom::new(
                EdgeShape::Curve {
                    curve: x.curve.clone(),
                    interval: x.interval,
                },
                ends,
            );
            edge.accuracy = gap.and_then(|g| recorded(g, Claim::CurveOnSurfaces));
            let id = draft.add_edge(edge)?;
            edges.insert(e, id);
            placed.insert(id, ends);
        }
        let mut about: Vec<Loop> = loops
            .iter()
            .map(|l| {
                l.iter()
                    .filter_map(|(e, s)| edges.get(e).map(|&e| (e, *s)))
                    .collect()
            })
            .collect();
        for l in &mut about {
            while let Some((at, v)) = Self::pole_joint(&draft, *self.doc, &placed, surface, l) {
                let allowance = self.allowance();
                let Some(pole) = Self::pole_edge(&draft, surface, v, *self.doc, allowance) else {
                    return Ok(None);
                };
                l.insert(at, (draft.add_edge(pole)?, Sense::Forward));
            }
        }
        let written = draft.fitted_loops(
            surface,
            &about,
            &[],
            self.doc,
            Proofs::Prove,
            work.budget,
            work.stop,
        );
        Ok(written.ok().map(|(records, _)| records))
    }

    /// A few points along each of `seams`, its middle first.
    pub(super) fn points_along(&self, seams: &[EdgeId]) -> Vec<Point3> {
        seams
            .iter()
            .filter_map(|&e| self.edge_in(e))
            .flat_map(|e| {
                let (lo, hi) = (e.interval.min(), e.interval.max());
                SLIT_SHARES.map(|s| e.curve.point(lo + (hi - lo) * s))
            })
            .take(MAX_SLIT_POINTS)
            .collect()
    }

    /// Closes face `fi`, on a sphere, its loops `nat` (about the natural normal) winding round
    /// neither pole, where it is the outside of them all (the pin's `complete_sphere_outside`,
    /// #15046, #25090, for one loop). Returns whether it was; `false` leaves it as read.
    ///
    /// A loop that winds round neither the axis nor a pole encloses a patch, and run clockwise
    /// about the sphere's outward normal it bounds all the rest of the sphere: a ball written as
    /// two faces sharing one loop, a cap and the rest round it, has the rest so, and read as the
    /// cap turned over it comes in with both faces on the cap. One loop is taken so only where
    /// the faces beside it settle its way round ([`Self::settled_beside`]). Two or more, each
    /// run so, settle it themselves (module docs).
    ///
    /// Two or more loops off the poles are left where they are, a meridian clear of them the
    /// face's seam. Otherwise the sphere is turned about its centre (the same surface): the axis
    /// towards one loop's mean point, so the upper pole is inside its patch, and the x axis
    /// through its first vertex ([`Self::seated_in_any`]). The loop then runs once round the new
    /// axis the way `u` falls: the face holds the lower pole and the seam pass gives it its seam
    /// there, or, where another loop has that pole, a seam from the one to the other. Where the
    /// mean point of a loop lies beside its patch both poles are put on the face
    /// ([`Self::beside_patches`]).
    pub(super) fn sphere_outside(
        &mut self,
        fi: usize,
        entity: u64,
        surface: &Surface,
        nat: &[Loop],
        work: &mut Work<'_>,
    ) -> Result<bool> {
        let Surface::Sphere(sphere) = surface else {
            return Ok(false);
        };
        let several = nat.len() > 1;
        if several {
            let mut off = true;
            for l in nat {
                let through = self.through_a_pole(l, surface);
                if !through && !self.clockwise(surface, l, work)? {
                    return Ok(false);
                }
                off &= !through;
            }
            if off
                && let Some(u) = self.clear_meridian(surface, nat, &[])
                && let Some(seam) = self.whole_sphere(surface, &mut Vec::new(), u)?
            {
                self.add_seam(fi, entity, seam)?;
                return Ok(true);
            }
        }
        let seated = self.seated_in_any(sphere, nat, work)?;
        let mut points = Vec::new();
        if seated.is_none() {
            points = self.beside_patches(sphere, nat, work)?;
            if points.is_empty() {
                return Ok(false);
            }
        }
        if !several {
            let centre = sphere.frame().origin();
            let (radius, reach) = (sphere.radius().mm(), self.allowance());
            let same = |g: &Surface| {
                matches!(g, Surface::Sphere(o)
                    if (o.frame().origin() - centre).length() <= reach
                        && (o.radius().mm() - radius).abs() <= reach)
            };
            if !self.settled_beside(fi, same, work)? {
                work.open.push(fi);
                return Ok(false);
            }
        }
        let (seated, seam) = match seated {
            Some(seated) => (seated, None),
            None => match self.seat_at(sphere, points, nat, entity, work)? {
                Some((seated, seam)) => (seated, Some(seam)),
                None => return Ok(false),
            },
        };
        if let Some(f) = self.faces.get_mut(fi) {
            f.surface = seated;
            f.given.clear();
        }
        match seam {
            Some(seam) => self.add_seam(fi, entity, seam)?,
            None => self.seam_face(fi, work)?,
        }
        Ok(true)
    }

    /// The faces beside face `fi` settle its loops' way round (the pin's `patch_beside`, which
    /// asks planes alone): one lies on a surface `same` takes for face `fi`'s and faces the same
    /// way; or one is found the right way round itself ([`Self::way`]) and runs every edge it
    /// shares with face `fi` against it, as two faces of a closed shell run an edge they share,
    /// and none that is tangent to face `fi` there faces the other way ([`Self::beside`]).
    pub(super) fn settled_beside(
        &self,
        fi: usize,
        same: impl Fn(&Surface) -> bool,
        work: &mut Work<'_>,
    ) -> Result<bool> {
        let Some(f) = self.faces.get(fi) else {
            return Ok(false);
        };
        let mine: BTreeMap<EdgeId, Sense> = f.loops.iter().flatten().copied().collect();
        let mut near = Vec::new();
        for (gi, g) in self.faces.iter().enumerate() {
            if gi == fi || !g.loops.iter().flatten().any(|(e, _)| mine.contains_key(e)) {
                continue;
            }
            if g.natural == f.natural && same(&g.surface) {
                return Ok(true);
            }
            near.push(g);
        }
        let mut settled = false;
        for g in near {
            match self.beside(f, g, &mine, work)? {
                Some(false) => return Ok(false),
                said => settled |= said.is_some(),
            }
        }
        Ok(settled)
    }

    /// What face `g` says of face `f`, whose uses are `mine`: `Some(true)` that `f` is the right
    /// way round as read, `Some(false)` that its sense is wrong, `None` nothing. It speaks where
    /// its own loops are proved the right way round and run against `f`'s on every edge they
    /// share. Where the two surfaces are tangent along such an edge a solid runs on from one to
    /// the other, so their normals agree there; opposed, one of them would fold back along the
    /// other. Where they meet at an angle that shows nothing, and `f`'s sense is taken as `g`'s
    /// is.
    ///
    /// On another closed surface `g` may be all but a patch as `f` is, run the way that says so:
    /// two balls joined are each a ball less the cap inside the other. The file then says the
    /// same twice, and turned over both would have to be wrong.
    fn beside(
        &self,
        f: &FaceIn,
        g: &FaceIn,
        mine: &BTreeMap<EdgeId, Sense>,
        work: &mut Work<'_>,
    ) -> Result<Option<bool>> {
        let shared: Vec<(EdgeId, Sense)> = g
            .loops
            .iter()
            .flatten()
            .filter(|(e, _)| mine.contains_key(e))
            .copied()
            .collect();
        if shared.iter().any(|(e, s)| mine.get(e) == Some(s)) {
            return Ok(None);
        }
        let closed = matches!(g.surface, Surface::Sphere(_)) || ring(&g.surface);
        match self.way(g, work)? {
            Some(true) => {}
            Some(false) if closed => {}
            _ => return Ok(None),
        }
        for &(e, _) in &shared {
            let Some(p) = self.edge_in(e).map(|x| x.curve.point(x.interval.mid())) else {
                continue;
            };
            let (Some(a), Some(b)) = (Self::outward(f, p, work), Self::outward(g, p, work)) else {
                continue;
            };
            if a.cross(b).length() > TANGENT {
                continue;
            }
            if a.dot(b) < 0.0 {
                return Ok(Some(false));
            }
        }
        Ok(Some(true))
    }

    /// The normal of face `f` at the point of its surface nearest `p`.
    fn outward(f: &FaceIn, p: Point3, work: &mut Work<'_>) -> Option<Vec3> {
        let at = nearest(&f.surface, p, work)?;
        let n = f.surface.normal(at, [Approach::Above; 2])?.as_vec();
        Some(if f.natural { n } else { -n })
    }

    /// Whether face `g` has its loops the right way round: about its surface's natural normal
    /// they bound a region ([`FaceRecord::is_bounded_region`], the certified signed area), or all
    /// the surface but one. Its edges are taken on the surface first, then as far off it as they
    /// are proved to lie: a plane written a hair off its rim has a loop as good as one on it.
    /// A loop through a pole of the surface (a cone to its apex, a ball with its seam) runs a
    /// whole turn there that no edge of it shows, so it is read with an edge at the pole. `None`
    /// for loops the writer cannot place (a wall whose rims have no seam yet), or whose sign does
    /// not show.
    fn way(&self, g: &FaceIn, work: &mut Work<'_>) -> Result<Option<bool>> {
        let about = if g.natural {
            g.loops.clone()
        } else {
            turned(&g.loops)
        };
        let ends: BTreeMap<EdgeId, [VertexId; 2]> = about
            .iter()
            .flatten()
            .filter_map(|&(e, _)| self.edge_in(e).map(|x| (e, x.ends)))
            .collect();
        let through = about
            .iter()
            .any(|l| Self::pole_joint(&self.draft, *self.doc, &ends, &g.surface, l).is_some());
        let written = if through {
            self.projected(&g.surface, &about, work)
        } else if let Ok(records) = self.draft.exact_loops(&g.surface, &about, self.doc) {
            Ok(Some(records))
        } else {
            self.written(&g.surface, &about, work)
        };
        let records = match written {
            // A gap too wide to prove leaves this face with nothing to say: the gap pass names
            // it, with its edge.
            Err(BuildError::Gap { .. } | BuildError::Undecided { .. }) => None,
            written => written?,
        };
        let sides = [ShellId::from_raw(0); 2];
        Ok(records.and_then(|records| {
            FaceRecord::new(g.surface.clone(), sides, records).is_bounded_region()
        }))
    }
}

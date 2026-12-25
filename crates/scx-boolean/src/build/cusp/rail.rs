// Written for solidcorex. Apache-2.0.
//! A wall pinched along a straight line, opened (row `PF8542`): the tip of a three-cornered hole
//! exactly on a cutting plane, or a net's wall touching it along a ruling.
//!
//! The build leaves an edge of four fins there, two sharp ends of material meeting along it, and
//! `mouth` opens the like for a cylinder (PF2786). Here each end gets an edge of its own:
//!
//! - **a corner** (straight sides): the plane and the side meet at an angle `a` in the material.
//!   The new edge stands `d` off both, inside the material, which is `d cot(a / 2)` along each
//!   from where the two meet. The two angles make less than half a turn, so with the plane
//!   anywhere within the zone of the tip the two edges stand more than two zones apart for `d`
//!   the zone, and `d` is taken midway between that and the least that parts them so;
//! - **a tangent wall** (bent sides): as at a point ([`Corner::extent`]), back to where the wall
//!   has turned from the plane by half the zone, the edge midway between them.
//!
//! The new edges are straight between their two vertices; how far each stands off its two faces
//! is proved over the whole of it and recorded, within the zone too. Only a line whose
//! material is joined elsewhere is opened: one that alone holds two parts together stays (ruling B
//! of `PF3057`). A line that ends inside a side (a pocket's floor half way down the hole) has
//! more than four other edges at that end and is left as it is.

use super::{Corner, Cut, End, Opening, Reach, Tip, apart, around, end, joined, profile, solids};
use super::{along, middle, offset, stands};
use crate::build::Kept;
use crate::geom::Side;
use crate::imprint::EndsRaised;
use scx_brep::{
    Draft, EdgeGeom, EdgeId, EdgeShape, EdgeUse, FaceId, Fin, Origin, UseGeom, VertexId,
};
use scx_curve::{Curve, Curve2, Line, Line2};
use scx_num::{
    budget::{Budget, Stop},
    cert::{Basis, Cert, Claim, Method, Reads, Recorded},
    extent1d::Extent1d,
    frame::Sense,
    interval::Ivl,
    vector3d::Vec3,
};
use scx_surface::{Aim, Surface, pcurve_edge_gap};
use std::{cmp::Ordering, collections::BTreeMap, sync::Arc};

/// The line's fins by side: the cutting plane's piece, then the wall's. By the fin, not its
/// face: a closed wall touched along one line runs up to it from both sides.
type Fans = [[Fin; 2]; 2];

/// One new edge's use on a face: the fin it takes the place of, its side, its place there.
struct Use {
    fin: Fin,
    side: usize,
    uv: Curve2,
}

pub(super) struct Strip {
    id: EdgeId,
    at: [Opening; 2],
    lines: [Curve; 2],
    /// The farthest each line stands off its faces.
    off: [f64; 2],
    uses: Vec<Use>,
    area: f64,
}

/// The four other edge ends at one end of the line, two a side in the order of [`Fans`].
struct Foot {
    v: VertexId,
    ends: [[End; 2]; 2],
}

/// The end beside `x` round the face it shares with it, and the fin of the line `id` beside it.
fn beside(d: &Draft, x: End, id: EdgeId) -> Option<(End, Fin)> {
    let edge = d.edge(x.0)?;
    if edge.fins().len() != 2 {
        return None;
    }
    let (mut next, mut on) = (None, None);
    for fin in edge.fins() {
        let [before, after] = around(d, fin.face, x.0, fin.sense)?;
        let first = (x.1 == 0) == (fin.sense == Sense::Forward);
        let u = if first { before } else { after };
        if u.edge == id {
            let is = |f: &Fin| f.face == fin.face && f.sense == u.sense;
            on = d.edge(id)?.fins().find(is);
        } else {
            next = Some(end(u, first));
        }
    }
    Some((next?, on?))
}

impl Foot {
    fn read(d: &Draft, v: VertexId, ends: &[End], id: EdgeId, fans: Fans) -> Option<Self> {
        if ends.len() != 4 {
            return None;
        }
        let of = |fin: Fin| {
            ends.iter()
                .find_map(|&x| beside(d, x, id).filter(|b| b.1 == fin).map(|b| (x, b.0)))
        };
        let mut out = [[(id, 0); 2]; 2];
        for (out, [plane, side]) in out.iter_mut().zip(fans) {
            let ((p, q), (r, s)) = (of(plane)?, of(side)?);
            if q != r || s != p {
                return None;
            }
            *out = [p, r];
        }
        Some(Self { v, ends: out })
    }

    fn tips(&self, d: &Draft) -> Option<Vec<Tip>> {
        let all = self.ends.iter().flatten();
        all.map(|&x| Tip::read(d, x)).collect()
    }

    /// The opening from its cuts and the two new points.
    fn opening(
        &self,
        d: &Draft,
        cuts: Vec<Cut>,
        points: [scx_num::vector3d::Point3; 2],
        reach: f64,
    ) -> Option<Opening> {
        let mut points = points.map(|p| (p, 0.0));
        for c in &cuts {
            let (p, miss) = points.get_mut(c.side)?;
            *miss = f64::max(*miss, stands(d, c, *p)?);
        }
        Some(Opening {
            v: self.v,
            points,
            cuts,
            width: 0.0,
            reach,
        })
    }

    /// Straight sides: each new point `off` from both of its side's two edges, inside.
    fn corner(&self, d: &Draft, zone: f64) -> Option<Opening> {
        let tips = self.tips(d)?;
        let mut sides = Vec::with_capacity(2);
        for [a, b] in tips.as_chunks::<2>().0 {
            let at = |t: &Tip| match d.edge(t.end.0)?.shape()? {
                EdgeShape::Curve { curve, .. } => Some(curve.point(t.t)),
                EdgeShape::Collapsed => None,
            };
            let (p, q) = (at(a)?, at(b)?);
            let (u, w) = (a.direction, b.direction);
            let cosine = u.dot(w);
            let square = 1.0 - cosine * cosine;
            // where the two lines come nearest: they meet there, both in the end's own face
            let between = q - p;
            let l = (between.dot(u) - cosine * between.dot(w)) / square;
            let m = (cosine * between.dot(u) - between.dot(w)) / square;
            // half the angle between them, as `cot = (1 + cos) / sin`
            let cot = (1.0 + cosine) / scx_num::vector3d::sqrt(square);
            // the point a unit off both: that far along each, and a unit across
            let unit = (u + w) * (cot / (1.0 + cosine));
            if !(cot.is_finite() && cot > 0.0 && l.is_finite() && m.is_finite()) {
                return None;
            }
            sides.push(((p + u * l), unit, [(a, l), (b, m)], cot));
        }
        let [(p, u, ta, ca), (q, w, tb, cb)] = &sides[..] else {
            return None;
        };
        // the least `off` that puts the two points two zones apart, and midway from it to the zone
        let (from, by) = (*q - *p, *w - *u);
        let (k2, k1, k0) = (
            by.length_squared(),
            from.dot(by),
            from.length_squared() - 4.0 * zone * zone,
        );
        let root = scx_num::vector3d::sqrt(k1 * k1 - k2 * k0);
        let least = (root - k1) / k2;
        if least.partial_cmp(&zone) != Some(Ordering::Less) {
            return None;
        }
        let off = (0.5 * (least + zone)).max(0.0);
        let mut cuts = Vec::with_capacity(4);
        let mut reach = 0.0_f64;
        for (side, (ends, cot)) in [(ta, ca), (tb, cb)].into_iter().enumerate() {
            for (tip, l) in ends {
                // never past where the end was: a net has no surface there. Short of the tip the
                // new vertex then stands off the end by what is left, under the zone or so, and
                // records it.
                let run = (l + off * cot).max(0.0);
                let t = tip.t + tip.rate * run;
                let EdgeShape::Curve { interval, .. } = d.edge(tip.end.0)?.shape()? else {
                    return None;
                };
                // it may not be used up
                let kept = if tip.end.1 == 0 {
                    t < interval.max()
                } else {
                    t > interval.min()
                };
                if !(kept && t.is_finite()) {
                    return None;
                }
                reach = reach.max(run.abs());
                cuts.push(Cut {
                    end: tip.end,
                    t,
                    side,
                });
            }
        }
        self.opening(d, cuts, [*p + *u * off, *q + *w * off], reach)
    }

    /// The common tangent across the line, and where each end leaves it.
    fn tangent(&self, d: &Draft) -> Option<(Corner, Vec<Reach>)> {
        let ends: Vec<End> = self.ends.iter().flatten().copied().collect();
        let c = Corner::read(d, self.v, &ends)?;
        let mut reaches = Vec::with_capacity(4);
        for (i, t) in c.tips.iter().enumerate() {
            let EdgeShape::Curve { curve, .. } = d.edge(t.end.0)?.shape()? else {
                return None;
            };
            let r = c.line.reach(curve, t);
            // the plane's end is straight, the side's bent, and the two go one way
            if (t.bend == 0.0) != (i % 2 == 0) {
                return None;
            }
            reaches.push(r);
        }
        let [a, b, x, y] = &reaches[..] else {
            return None;
        };
        (a.side == b.side && x.side == y.side && a.side != x.side).then_some((c, reaches))
    }

    /// Bent sides, taken back to `s` along the common tangent, by the side of [`Fans`].
    fn bent(
        &self,
        d: &Draft,
        (c, ends): &(Corner, Vec<Reach>),
        s: f64,
        zone: f64,
    ) -> Option<Opening> {
        let o = c.trim(d, ends, s, zone)?;
        let side = |e: End| self.ends.iter().position(|x| x.contains(&e));
        let mut cuts = Vec::with_capacity(4);
        let mut at: [Vec<_>; 2] = [Vec::new(), Vec::new()];
        for c in o.cuts {
            let i = side(c.end)?;
            let EdgeShape::Curve { curve, .. } = d.edge(c.end.0)?.shape()? else {
                return None;
            };
            at.get_mut(i)?.push(curve.point(c.t));
            cuts.push(Cut { side: i, ..c });
        }
        let [p, q] = at.map(|x| middle(&x));
        self.opening(d, cuts, [p?, q?], o.reach)
    }
}

impl Strip {
    /// The strip along the edge `id` of four fins, the other edge ends at a vertex being `at` it;
    /// `None` where it is no such contact, or one to be left (module docs).
    pub(super) fn read(
        d: &Draft,
        id: EdgeId,
        at: impl Fn(VertexId) -> Vec<End>,
        kept: &BTreeMap<FaceId, Kept>,
        zone: f64,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Option<Self> {
        let edge = d.edge(id)?;
        let EdgeShape::Curve {
            curve: Curve::Line(_),
            ..
        } = edge.shape()?
        else {
            return None;
        };
        // One operand's two fins lie on one plane, its piece either side of the line.
        let of = |side: Side| {
            let mut own = edge
                .fins()
                .filter(|f| kept.get(&f.face).is_some_and(|k| k.side == side));
            let two = [own.next()?, own.next()?];
            (own.next().is_none()).then_some(two)
        };
        let (a, b) = (of(Side::A)?, of(Side::B)?);
        let flat = |[f, g]: [Fin; 2]| {
            let (f, g) = (d.face(f.face)?, d.face(g.face)?);
            let one = matches!(f.surface(), Surface::Plane(_)) && f.surface() == g.surface();
            Some(one)
        };
        let (planes, walls) = if flat(b)? {
            (b, a)
        } else if flat(a)? {
            (a, b)
        } else {
            return None;
        };
        let [v, q] = edge.ends();
        if v == q {
            return None;
        }
        let (at_v, at_q) = (at(v), at(q));
        // which wall goes with which piece of the plane, both ends alike
        let feet = |fans| {
            Some([
                Foot::read(d, v, &at_v, id, fans)?,
                Foot::read(d, q, &at_q, id, fans)?,
            ])
        };
        let straight = [[planes[0], walls[0]], [planes[1], walls[1]]];
        let turned = [[planes[0], walls[1]], [planes[1], walls[0]]];
        let (fans, feet) = feet(straight)
            .map(|x| (straight, x))
            .or_else(|| feet(turned).map(|x| (turned, x)))?;
        if joined(d, &fans.map(|x| x.map(|f| f.face).to_vec())) != Some(true) {
            return None;
        }
        let bends: Vec<bool> = {
            let mut all = feet[0].tips(d)?;
            all.extend(feet[1].tips(d)?);
            all.iter().map(|t| t.bend != 0.0).collect()
        };
        let at = if bends.iter().all(|b| !b) {
            [feet[0].corner(d, zone)?, feet[1].corner(d, zone)?]
        } else {
            let read = [feet[0].tangent(d)?, feet[1].tangent(d)?];
            let mut s = 0.0_f64;
            for (c, ends) in &read {
                s = s.max(c.extent(ends, zone)?);
            }
            [
                feet[0].bent(d, &read[0], s, zone)?,
                feet[1].bent(d, &read[1], s, zone)?,
            ]
        };
        for o in &at {
            o.connected(d, Some(id))?;
            if !material(d, o, fans)? {
                return None;
            }
        }
        Self::along(d, id, fans, at, zone, budget, stop)
    }

    fn along(
        d: &Draft,
        id: EdgeId,
        fans: Fans,
        at: [Opening; 2],
        zone: f64,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Option<Self> {
        let line = |side: usize| {
            let [p, q] = [&at[0], &at[1]].map(|o| o.points.get(side).map(|x| x.0));
            Some(Curve::Line(Line::through(p?, q?).ok()?))
        };
        let lines = [line(0)?, line(1)?];
        let range = Extent1d::new(0.0, 1.0)?;
        let mut off = [0.0_f64; 2];
        let mut uses = Vec::with_capacity(4);
        for fin in d.edge(id)?.fins() {
            let side = fans.iter().position(|x| x.contains(&fin))?;
            let [before, after] = around(d, fin.face, id, fin.sense)?;
            let (first, last) = if fin.sense == Sense::Forward {
                ((before, end(before, true)), (after, end(after, false)))
            } else {
                ((after, end(after, false)), (before, end(before, true)))
            };
            let place = |o: &Opening, (u, x): (&EdgeUse, End)| profile(u, o.cut(x)?.t);
            let uv = Line2::through(place(&at[0], first)?, place(&at[1], last)?).ok()?;
            let uv = Curve2::Line(uv);
            let (surface, curve) = (d.face(fin.face)?.surface(), lines.get(side)?);
            let gap = pcurve_edge_gap(surface, &uv, curve, &range, Aim::near(zone), budget, stop);
            let gap = gap.ok()?.upper();
            // as a point's opening: past that it is no contact of this kind
            if gap.partial_cmp(&(3.0 * zone)) != Some(Ordering::Less) {
                return None;
            }
            let most = off.get_mut(side)?;
            *most = most.max(gap);
            uses.push(Use { fin, side, uv });
        }
        // Each side takes a strip off the plane and one off the wall, and a corner off each end.
        let long = lines.iter().map(|l| l.point(0.0).distance(l.point(1.0)));
        let long = long.fold(0.0, f64::max);
        let reach = at[0].reach.max(at[1].reach);
        let area = 4.0 * reach * (long + 2.0 * reach);
        Some(Self {
            id,
            at,
            lines,
            off,
            uses,
            area,
        })
    }

    pub(super) fn cuts(&self) -> impl Iterator<Item = &Cut> {
        self.at.iter().flat_map(|o| &o.cuts)
    }

    pub(super) const fn edge(&self) -> EdgeId {
        self.id
    }

    pub(super) const fn area(&self) -> f64 {
        self.area
    }

    pub(super) fn apply(self, d: &mut Draft, raised: &EndsRaised, zone: f64) -> Option<()> {
        let [one, two] = &self.at;
        let (a, b) = (one.apply(d, raised, zone)?, two.apply(d, raised, zone)?);
        let range = Extent1d::new(0.0, 1.0)?;
        let [first, second] = self.lines;
        let geom = |curve: Curve, side: usize| {
            let (p, q) = (*a.get(side)?, *b.get(side)?);
            let at = curve.point(0.0);
            let shape = EdgeShape::Curve {
                curve,
                interval: range,
            };
            let mut g = EdgeGeom::new(shape, [p, q]);
            // Recorded within the zone too: the edge stands off both its faces all along, and the
            // body's volume is closed over the strip between only where that is on record
            // (`scx_mass`, "Gap closure"). Left out, the volume misses the strip's length times its
            // width times its distance from the body's middle.
            // The number bounds the whole edge: it is the proved upper end of each face's gap over
            // all of the edge's interval, the larger of the two, not a reading at stations.
            let acc = apart(*self.off.get(side)?, at)?;
            let basis = Basis::Certified(Cert {
                claim: Claim::CurveOnSurfaces,
                bound: acc.length(),
                method: Method::Interval,
                reads: Reads::NONE,
            });
            g.accuracy = Some(Arc::new(Recorded { acc, basis }));
            Some(g)
        };
        *d.edge_mut(self.id)? = geom(first, 0)?;
        let other = d.add_edge(geom(second, 1)?).ok()?;
        d.derive(other, Origin::Edge(self.id)).ok()?;
        for Use { fin, side, uv } in self.uses {
            d.edit_face(fin.face, |face| {
                let mut uses = face.loops.iter_mut().flat_map(|l| &mut l.uses);
                let u = uses.find(|u| u.edge == self.id && u.sense == fin.sense)?;
                let geom = UseGeom::Pcurve {
                    curve: uv,
                    interval: range,
                };
                *u = EdgeUse::new(*[self.id, other].get(side)?, fin.sense, geom);
                Some(())
            })??;
        }
        Some(())
    }
}

/// Whether each side of `o` is a sharp end of material: at the plane's piece of it the wall's end
/// leaves to the material side, by an enclosed distance. (Two hollows meeting along a line inside
/// material leave to the other side, as a union's crevice does; they stay.)
fn material(d: &Draft, o: &Opening, fans: Fans) -> Option<bool> {
    for (side, [plane, wall]) in fans.into_iter().enumerate() {
        let face = d.face(plane.face)?;
        let Surface::Plane(p) = face.surface() else {
            return Some(false);
        };
        let out: Vec3 = match solids(d, face)? {
            [None, Some(_)] => p.frame().z().as_vec(),
            [Some(_), None] => -p.frame().z().as_vec(),
            _ => return Some(false),
        };
        let own = o.cuts.iter().filter(|c| c.side == side);
        let on = |c: &&Cut| {
            d.edge(c.end.0)
                .is_some_and(|e| e.fins().any(|f| f.face == wall.face))
        };
        let c = own.into_iter().find(on)?;
        let EdgeShape::Curve { curve, .. } = d.edge(c.end.0)?.shape()? else {
            return None;
        };
        let far = curve.point_over(Ivl::from(c.t));
        let height = along(offset(far, p.frame().origin()), out).hi;
        if height.partial_cmp(&0.0) != Some(Ordering::Less) {
            return Some(false);
        }
    }
    Some(true)
}

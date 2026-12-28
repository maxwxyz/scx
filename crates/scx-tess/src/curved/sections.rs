// Written for solidcorex. Apache-2.0.
//! Whole sections of a round opening quadratically from a single vertex (#700).
//!
//! A pole's many parameters name one vertex. Their spacing is for a
//! triangulation in the chart. Carrying it down the whole round can multiply
//! the number of points, and inserting a centroid into a failed triangle
//! leaves its long diagonal in place. Instead join consecutive sections
//! directly. Only the real end arc determines the number of fan triangles.
//! All of them still go through the ordinary triangle reader.

use super::{Budget, Point2, Points, Split, Stop, Surface, TessError};
use crate::shape::cuttable;

/// Local indices on both rails, from the tip out, and along the far arc
/// from the first rail to the second. The pole runs the same way as the arc.
pub(crate) struct Sections {
    rails: [Vec<u32>; 2],
    arc: Vec<u32>,
    pole: Vec<u32>,
    reverse: bool,
}

impl Sections {
    /// One rectangular ring, with a matching station on each rail. Sorting
    /// alone would fill a slit, a hole, or a trim across a corner. Require
    /// each consecutive pair on each side to be a boundary segment.
    pub(crate) fn of(s: &Points, lo: Point2, hi: Point2) -> Option<Self> {
        let n = s.uv.len();
        if !(lo.x < hi.x && lo.y < hi.y)
            || s.rings.as_slice() != [(0, n)]
            || s.segments.len() != n
            || s.shape.is_some()
            || s.fan.is_some()
            || !s.guides.is_empty()
            || !s.fans.is_empty()
            || !s.creases.is_empty()
            || !s.strips.is_empty()
            || !s.apart.is_empty()
            || !s.across.is_empty()
            || s.segments
                .iter()
                .enumerate()
                .any(|(i, &[a, b])| a as usize != i || b as usize != (i + 1) % n)
        {
            return None;
        }
        let tip = s.pole.iter().position(|&p| p)?;
        let at = s.uv.get(tip)?.x;
        let reverse = at == hi.x;
        if !reverse && at != lo.x {
            return None;
        }
        let end = if reverse { lo.x } else { hi.x };
        let vertex = s.mesh.get(tip)?.as_ref()?;
        let (mut bottom, mut top, mut arc, mut pole) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, &p) in (0u32..).zip(&s.uv) {
            if *s.pole.get(i as usize)? != (p.x == at) {
                return None;
            }
            if p.y == lo.y {
                bottom.push((p.x, i));
            } else if p.y == hi.y {
                top.push((p.x, i));
            } else if p.x != end && p.x != at {
                return None;
            }
            if p.x == end {
                arc.push((p.y, i));
            } else if p.x == at {
                if s.mesh.get(i as usize)?.as_ref()? != vertex {
                    return None;
                }
                pole.push((p.y, i));
            }
        }
        let line = |mut side: Vec<(f64, u32)>, a, b| {
            side.sort_unstable_by(|p, q| p.0.total_cmp(&q.0));
            if side.first()?.0 != a || side.last()?.0 != b {
                return None;
            }
            for w in side.windows(2) {
                let &[(x, i), (y, j)] = w else { return None };
                let d = i.abs_diff(j) as usize;
                if x >= y || !(d == 1 || d == n - 1) {
                    return None;
                }
            }
            Some(side.into_iter().map(|(_, i)| i).collect::<Vec<_>>())
        };
        let mut rails = [line(bottom, lo.x, hi.x)?, line(top, lo.x, hi.x)?];
        if reverse {
            for rail in &mut rails {
                rail.reverse();
            }
        }
        Some(Self {
            rails,
            arc: line(arc, lo.y, hi.y)?,
            pole: line(pole, lo.y, hi.y)?,
            reverse,
        })
    }

    /// One rail can have an extra sample from the face on its other
    /// side. On straight pcurves only, the fraction in u is also the
    /// fraction of the edge parameter. Request the missing stations
    /// on the shared wire first. Never insert a point a rounding away
    /// from a sample or move either endpoint.
    pub(crate) fn align(&self, s: &Points, zone: f64) -> Option<Vec<Split>> {
        let [a, b] = &self.rails;
        let mut cuts = Vec::new();
        let x = |k: u32| {
            s.uv.get(k as usize)
                .map(|p| if self.reverse { -p.x } else { p.x })
        };
        let noise = 32.0 * f64::EPSILON * x(*a.first()?)?.abs().max(x(*a.last()?)?.abs());
        for (src, dst) in [(a, b), (b, a)] {
            let mut j = 0;
            for &k in src.iter().skip(1).take(src.len() - 2) {
                let u = x(k)?;
                while x(*dst.get(j + 1)?)? < u {
                    j += 1;
                }
                let (i, l) = (*dst.get(j)?, *dst.get(j + 1)?);
                let (lo, hi) = (x(i)?, x(l)?);
                if u - lo <= noise || hi - u <= noise {
                    continue;
                }
                cuttable(s, i, l, zone)?;
                let ends = [
                    s.mesh.get(i as usize).copied()??,
                    s.mesh.get(l as usize).copied()??,
                ];
                cuts.push(Split {
                    ends,
                    at: (u - lo) / (hi - lo),
                });
            }
        }
        (a.len() == b.len() || !cuts.is_empty()).then_some(cuts)
    }

    /// One point at each interior crossing, and at most one new
    /// parameter on the collapsed edge per arc segment.
    pub(crate) fn needed(&self) -> f64 {
        let sections = self.rails[0].len() - 2;
        let width = self.arc.len() - 2;
        sections as f64 * width as f64 + (width + 1) as f64
    }

    /// One triangle per arc segment on the first strip, two thereafter.
    /// Charge the complete strip before reserving any product of the counts.
    pub(super) fn join(
        &self,
        s: &mut Points,
        surface: &Surface,
        budget: &mut Budget,
        stop: &Stop,
        lost: &dyn Fn() -> TessError,
    ) -> Result<Vec<[u32; 3]>, TessError> {
        let [bottom, top] = &self.rails;
        if bottom.len() != top.len() {
            return Err(lost());
        }
        let (nu, nv) = (bottom.len() - 1, self.arc.len() - 1);
        let count = nu
            .checked_mul(2)
            .and_then(|n| (n - 1).checked_mul(nv))
            .ok_or_else(lost)?;
        budget.charge(count as u64)?;
        stop.check()?;
        let uv = |i: u32| s.uv.get(i as usize).copied().ok_or_else(lost);
        let v = |&i: &u32| Ok(uv(i)?.y);
        let vs = self
            .arc
            .iter()
            .map(v)
            .collect::<Result<Vec<_>, TessError>>()?;
        let poles = self
            .pole
            .iter()
            .map(v)
            .collect::<Result<Vec<_>, TessError>>()?;
        let mut tris = Vec::with_capacity(count);
        let mut prev = Vec::new();
        let mut row = Vec::new();
        let mut add = |a, b, c| tris.push(if self.reverse { [a, c, b] } else { [a, b, c] });
        for (k, (&a, &b)) in bottom.iter().zip(top).enumerate().skip(1) {
            stop.check()?;
            row.clear();
            if k == nu {
                row.extend_from_slice(&self.arc);
            } else {
                let p = *s.uv.get(a as usize).ok_or_else(lost)?;
                let q = *s.uv.get(b as usize).ok_or_else(lost)?;
                row.push(a);
                for &y in vs.iter().skip(1).take(nv - 1) {
                    let x = p.x + (q.x - p.x) * ((y - p.y) / (q.y - p.y));
                    let uv = Point2::new(x, y);
                    row.push(u32::try_from(s.uv.len()).map_err(|_| lost())?);
                    s.push(uv, surface.point(uv), None, false);
                }
                row.push(b);
            }
            for (j, w) in row.windows(2).enumerate() {
                let &[c, d] = w else { return Err(lost()) };
                if k == 1 {
                    // The limit normal is taken at the mean v of the
                    // two off-pole corners. Read the bound through the
                    // same foot. Rounding to a fixed pole sample would
                    // leave a non-shrinking side after a cut of the arc.
                    let y = vs
                        .get(j)
                        .ok_or_else(lost)?
                        .midpoint(*vs.get(j + 1).ok_or_else(lost)?);
                    let foot = if let Ok(i) = poles.binary_search_by(|p| p.total_cmp(&y)) {
                        *self.pole.get(i).ok_or_else(lost)?
                    } else {
                        let tip = *bottom.first().ok_or_else(lost)? as usize;
                        let p = *s.uv.get(tip).ok_or_else(lost)?;
                        let at = *s.at.get(tip).ok_or_else(lost)?;
                        let mesh = *s.mesh.get(tip).ok_or_else(lost)?;
                        let k = u32::try_from(s.uv.len()).map_err(|_| lost())?;
                        s.push(Point2::new(p.x, y), at, mesh, true);
                        k
                    };
                    add(foot, c, d);
                } else {
                    let a = *prev.get(j).ok_or_else(lost)?;
                    let b = *prev.get(j + 1).ok_or_else(lost)?;
                    add(a, c, d);
                    add(a, d, b);
                }
            }
            std::mem::swap(&mut prev, &mut row);
        }
        Ok(tris)
    }

    /// The two rail segments and the end segment spanning a failed panel.
    /// Cutting them on the wire keeps both incident faces in agreement.
    pub(super) fn cuts(
        &self,
        s: &Points,
        triangle: usize,
        zone: f64,
    ) -> impl Iterator<Item = [u32; 2]> {
        let n = self.arc.len() - 1;
        let (i, j) = if triangle < n {
            (0, triangle)
        } else {
            let cell = (triangle - n) / 2;
            (1 + cell / n, cell % n)
        };
        [(&self.rails[0], i), (&self.rails[1], i), (&self.arc, j)]
            .into_iter()
            .filter_map(move |(line, k)| cuttable(s, *line.get(k)?, *line.get(k + 1)?, zone))
    }
}

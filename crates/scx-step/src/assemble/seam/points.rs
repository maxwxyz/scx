// Written for solidcorex. Apache-2.0.
//! Points a file bounds a face by where they bound nothing (scx#417).
//!
//! ISO 10303-42 has the `VERTEX_LOOP` for the point a sphere's or a cone's parameters run
//! together in, where it stands for the pole. Some files give a ball or a ring one anywhere on it.
//! There it bounds nothing, and the face is what its other bounds say: all of a sphere where there
//! is none.

use std::collections::BTreeSet;

use scx_brep::VertexId;
use scx_surface::Surface;

use super::{Work, poles};
use crate::assemble::{Assembler, Result};
use crate::import::Note;

impl Assembler<'_> {
    /// Leaves out the points of face `fi`, on a sphere or a ring torus, that are at no pole
    /// ([`Note::PointsLeftOut`]), with the vertices only they used (module docs). A sphere they
    /// alone bound is given its seam here. A ring with no bound but points waits, as in the pin
    /// (#22997). A point on the face's edges is on a loop already, and goes unnoted. Returns
    /// whether the face is done.
    pub(super) fn leave_out_points(&mut self, fi: usize, work: &mut Work<'_>) -> Result<bool> {
        let Some(f) = self.faces.get(fi) else {
            return Ok(false);
        };
        let ball = matches!(f.surface, Surface::Sphere(_));
        let ring = matches!(&f.surface, Surface::Torus(t) if t.pole().is_none());
        if f.points.is_empty() || !(ball || ring && !f.loops.is_empty()) {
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
        let surface = f.surface.clone();
        let uses: usize = self.faces.iter().map(|f| f.points.len()).sum();
        work.charge(self.edges.len() + self.vertices.len() + uses)?;
        let mut whole = false;
        if let Some(f) = self.faces.get_mut(fi) {
            // Two bounds may name one vertex.
            f.points.retain(|v| !gone.contains(v));
            whole = f.loops.is_empty() && f.points.is_empty();
        }
        self.free(gone);
        if points > 0 {
            self.notes.push(Note::PointsLeftOut {
                face: entity,
                points,
            });
        }
        if whole && let Some(seam) = self.whole_meridian(&surface, &mut Vec::new(), 0.0)? {
            self.add_seam(fi, entity, seam)?;
            return Ok(true);
        }
        Ok(false)
    }
}

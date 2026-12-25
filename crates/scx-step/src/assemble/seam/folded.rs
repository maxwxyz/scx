// Written for solidcorex. Apache-2.0.
//! A shell folded back on itself: two of its faces on one side of an edge, on one ball or one ring
//! (rows PF8246, PF9043).
//!
//! A ball or a ring is closed, so a loop on it bounds the regions on both its sides, and a face
//! that is the rest of it round a patch reads as the patch where nothing settles its side. The two
//! then lie on each other and enclose nothing. No proof of a volume tells that apart from a very
//! thin solid; the edge they share does.

use std::collections::BTreeMap;

use scx_brep::EdgeId;
use scx_num::frame::Sense;
use scx_surface::Surface;

use super::beside::one_surface;
use super::outside::same_sphere;
use super::sphere_run::outwards;
use crate::assemble::{Assembler, BuildError, FaceIn, Result};

/// Whether face `f` looks out of its ball or its ring; `None` on any other surface.
fn looks_out(f: &FaceIn) -> Option<bool> {
    match &f.surface {
        Surface::Sphere(s) => Some(outwards(f, s)),
        Surface::Torus(t) => Some(f.natural == (t.sense() == Sense::Forward)),
        _ => None,
    }
}

/// Whether `a` and `b` are one ball or one ring within `reach`.
fn one_round(a: &Surface, b: &Surface, reach: f64) -> bool {
    match (a, b) {
        (Surface::Sphere(a), Surface::Sphere(b)) => same_sphere(a, b, reach),
        (Surface::Torus(_), Surface::Torus(_)) => one_surface(a, b, reach),
        _ => false,
    }
}

impl Assembler<'_> {
    /// No two faces of one shell lie on one side of an edge they alone share, both on one ball or
    /// one ring: the shell is folded back on itself there and has no inside.
    ///
    /// # Errors
    ///
    /// [`BuildError::Folded`] for the first two that do.
    pub(in crate::assemble) fn unfolded(&self) -> Result<()> {
        if !self.faces.iter().any(|f| looks_out(f).is_some()) {
            return Ok(());
        }
        let mut uses: BTreeMap<EdgeId, Vec<(usize, Sense)>> = BTreeMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            for &(e, way) in f.loops.iter().flatten() {
                uses.entry(e).or_default().push((fi, way));
            }
        }
        let reach = self.allowance();
        for u in uses.values() {
            let [(f, a), (g, b)] = u[..] else { continue };
            let (Some(f), Some(g)) = (self.faces.get(f), self.faces.get(g)) else {
                continue;
            };
            let (Some(out), Some(other)) = (looks_out(f), looks_out(g)) else {
                continue;
            };
            // Both about the outward normal: the same way there is the same side.
            let one_side = (a == b) == (out == other);
            if one_side
                && f.entity != g.entity
                && f.shell == g.shell
                && one_round(&f.surface, &g.surface, reach)
            {
                return Err(BuildError::Folded {
                    face: f.entity,
                    beside: g.entity,
                });
            }
        }
        Ok(())
    }
}

// Written for solidcorex. Apache-2.0.
//! A shell folded back on itself: two of its faces on one side of an edge, on one surface that is
//! closed all round (rows PF8246, PF9043).
//!
//! A loop on a ball, a ring or a spindle torus's apple bounds the regions on both its sides, and a
//! face that is the rest of it round a patch reads as the patch where nothing settles its side.
//! The two then lie on each other and enclose nothing. No proof of a volume tells that apart from
//! a very thin solid; the edge they share does.

use std::collections::BTreeMap;

use scx_brep::EdgeId;
use scx_num::frame::Sense;
use scx_surface::Surface;

use super::beside::one_surface;
use super::closed_at_two_poles;
use super::outside::same_sphere;
use super::sphere_run::outwards;
use crate::assemble::{Assembler, BuildError, FaceIn, Result};

/// Whether `surface` is closed all round: a ball, a ring, one closed one way with a pole at either
/// end of the other, or one closed both ways. All have two sides, so an edge on one has a side in
/// every face on it.
fn closed(surface: &Surface) -> bool {
    let domain = surface.domain();
    match [domain.u.period(), domain.v.period()] {
        [None, None] => false,
        [Some(_), Some(_)] => true,
        _ => closed_at_two_poles(surface),
    }
}

/// Whether faces `f` and `g` look the same way out of the one closed surface they are on: one ball
/// or one ring within `reach`, or the very same surface of another kind. `None` where they are not
/// on one.
fn look_alike(f: &FaceIn, g: &FaceIn, reach: f64) -> Option<bool> {
    match (&f.surface, &g.surface) {
        (Surface::Sphere(s), Surface::Sphere(o)) => {
            same_sphere(s, o, reach).then(|| outwards(f, s) == outwards(g, o))
        }
        (a @ Surface::Torus(s), b @ Surface::Torus(o)) => {
            one_surface(a, b, reach).then(|| (f.natural == g.natural) == (s.sense() == o.sense()))
        }
        (a, b) => (a == b && closed(a)).then_some(f.natural == g.natural),
    }
}

impl Assembler<'_> {
    /// No two faces of one shell lie on one side of an edge they alone share, both on one closed
    /// surface: the shell is folded back on itself there and has no inside.
    ///
    /// # Errors
    ///
    /// [`BuildError::Folded`] for the first two that do.
    pub(in crate::assemble) fn unfolded(&self) -> Result<()> {
        let round = |f: &FaceIn| {
            let d = f.surface.domain();
            d.u.period().is_some() || d.v.period().is_some()
        };
        if !self.faces.iter().any(round) {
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
            if f.entity == g.entity || f.shell != g.shell {
                continue;
            }
            // Both about the surface's one normal: the same way there is the same side.
            if look_alike(f, g, reach) == Some(a == b) {
                return Err(BuildError::Folded {
                    face: f.entity,
                    beside: g.entity,
                });
            }
        }
        Ok(())
    }
}

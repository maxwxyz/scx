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
use scx_nurbs_surface::Boundary;
use scx_surface::{Sphere, Surface, Torus};

use super::beside::one_surface;
use super::outside::same_sphere;
use super::sphere_run::outwards;
use super::{pole_of_side, revolution};
use crate::assemble::{Assembler, BuildError, FaceIn, Result};

/// How far two rings, or two balls, written as one may differ, over the size of their numbers: the rounding of the
/// last digits a writer and a change of units leave. Not the file's allowance, nor the resolution: two
/// that lie a hair apart may bound a layer between them, a sound solid thinner than either.
const ROUNDING: f64 = 64.0 * f64::EPSILON;

/// Whether `a` and `b` are the same torus as numbers, to their last digits ([`ROUNDING`]): the same
/// centre, axis (either way along it) and radii, wherever their meridians start.
fn same_torus(a: &Torus, b: &Torus) -> bool {
    let size = |t: &Torus| t.frame().origin().to_vec().length() + t.major().mm() + t.minor().mm();
    let [s, o] = [a, b].map(|t| Surface::Torus(t.clone()));
    one_surface(&s, &o, ROUNDING * size(a).max(size(b)))
}

/// Whether `surface`, neither a sphere nor a torus, is known to be closed all round: it repeats both
/// ways, or one way with a pole at either end of the other. A spline's pole is one its control points
/// prove ([`pole_of_side`] with no debt), never one read from samples. It need not be one point as
/// numbers: the ends of a spindle torus's apple are rings of a rounding's radius. All such have two
/// sides, so an edge on one has a side in every face on it; a spline joined to itself with a twist has
/// not, and repeats neither way.
fn closed(surface: &Surface) -> bool {
    let domain = surface.domain();
    let ends = match [domain.u.period(), domain.v.period()] {
        [None, None] => return false,
        [Some(_), Some(_)] => return true,
        [Some(_), None] => [Boundary::VMin, Boundary::VMax],
        [None, Some(_)] => [Boundary::UMin, Boundary::UMax],
    };
    match surface {
        Surface::Nurbs(n) => ends
            .into_iter()
            .all(|side| pole_of_side(n, side).is_some_and(|p| p.owed.is_none())),
        _ => revolution(surface).is_some_and(|r| r.poles().len() > 1),
    }
}

/// Whether `a` and `b` are the same ball as numbers, to their last digits ([`ROUNDING`]).
fn same_ball(a: &Sphere, b: &Sphere) -> bool {
    let size = |s: &Sphere| s.frame().origin().to_vec().length() + s.radius().mm();
    same_sphere(a, b, ROUNDING * size(a).max(size(b)))
}

/// Whether faces `f` and `g` look the same way out of the one closed surface they are on: one ball
/// ([`same_ball`]), one ring ([`same_torus`]), or the very same surface of another kind ([`closed`]).
/// `None` where they are not known to be on one.
fn look_alike(f: &FaceIn, g: &FaceIn) -> Option<bool> {
    match (&f.surface, &g.surface) {
        (Surface::Sphere(s), Surface::Sphere(o)) => {
            same_ball(s, o).then(|| outwards(f, s) == outwards(g, o))
        }
        (Surface::Torus(s), Surface::Torus(o)) => {
            same_torus(s, o).then(|| (f.natural == g.natural) == (s.sense() == o.sense()))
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
        for u in uses.values() {
            let [(f, a), (g, b)] = u[..] else { continue };
            let (Some(f), Some(g)) = (self.faces.get(f), self.faces.get(g)) else {
                continue;
            };
            if f.entity == g.entity || f.shell != g.shell {
                continue;
            }
            // Both about the surface's one normal: the same way there is the same side.
            if look_alike(f, g) == Some(a == b) {
                return Err(BuildError::Folded {
                    face: f.entity,
                    beside: g.entity,
                });
            }
        }
        Ok(())
    }
}

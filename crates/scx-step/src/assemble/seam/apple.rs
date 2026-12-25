// Written for solidcorex. Apache-2.0.
//! The rest of a spline closed at two poles round a patch of it (row PF9292): a spindle torus's
//! apple or lemon, or any other spline that repeats one way and closes to a point at either end of
//! the other.
//!
//! As on a ball or a ring, a loop there bounds the regions on both its sides, and the face that is
//! the rest round a patch reads as the patch where nothing settles its side. The pin settles it for
//! a revolution whose profile's height goes one way (`complete_revolved_outside`), which an apple's
//! does not: its arc rises past the poles and comes back. Here the side is read in the surface's own
//! `u` and `v`, which no distance from the origin rounds away.

use scx_brep::EdgeId;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_surface::{Surface, TorusPart};

use super::beside::one_ring;
use super::{Lifted, Work, poles, seam_curve, widest_free};
use crate::assemble::{Assembler, Result};
use crate::import::{BuildError, Waits};

/// The part of a spindle torus a face is on, as the numbers its file gives the torus by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spindle {
    pub(crate) frame: Frame,
    pub(crate) major: Length,
    pub(crate) minor: Length,
    pub(crate) part: TorusPart,
}

impl Spindle {
    /// Whether the two are one surface as numbers, wherever each starts round its axis: their
    /// centres, axes (either way along) and radii together within `reach`. Their splines differ where
    /// the starts do. The radii are signed, so one surface as numbers has one normal too.
    pub(super) fn is(&self, other: &Self, reach: f64) -> bool {
        let ring = |s: &Self| (s.frame, s.major, s.minor);
        self.part == other.part && one_ring(ring(self), ring(other), reach)
    }
}

/// `surface` as a spline that repeats one way and closes to two points apart from each other at the
/// ends of the other.
pub(super) fn closed_spline(surface: &Surface, reach: f64) -> bool {
    use scx_nurbs_surface::ParamAxis::{U, V};
    let Surface::Nurbs(n) = surface else {
        return false;
    };
    match [n.period(U), n.period(V)] {
        [Some(_), None] => {
            matches!(poles(surface)[..], [s, t] if (s.point - t.point).length() > reach)
        }
        [None, Some(_)] => closed_spline(&Surface::Nurbs(std::sync::Arc::new(n.swapped())), reach),
        _ => false,
    }
}

impl Assembler<'_> {
    /// The `u` of the meridian that is the outer bound of face `fi`, on a spline closed at two poles
    /// ([`closed_spline`], `u` going round), when it is the outside of its loops `nat` (about the
    /// natural normal, none winding round; `lifted` each one's pcurves): every loop is clockwise by
    /// its certified area ([`Self::region`]), and the faces beside it settle its way round
    /// ([`Self::patch_beside`]) and are not the rest of the same surface themselves. `None` leaves the
    /// face as read.
    ///
    /// The meridian goes through the middle of the widest stretch of `u` the loops' samples leave,
    /// and is proved to pass every edge by more than four times the allowance (the pin's margin).
    ///
    /// # Errors
    ///
    /// [`Waits::Seamless`] for such a face with no meridian proved clear of its loops: read as what
    /// they enclose, it would lie on the patches beside it.
    pub(super) fn spline_outside(
        &self,
        fi: usize,
        surface: &Surface,
        nat: &[Vec<(EdgeId, Sense)>],
        lifted: &[Lifted],
        work: &mut Work<'_>,
    ) -> Result<Option<f64>> {
        let reach = self.allowance();
        let (Some(period), true) = (surface.domain().u.period(), closed_spline(surface, reach))
        else {
            return Ok(None);
        };
        let Some(f) = self.faces.get(fi) else {
            return Ok(None);
        };
        if nat.is_empty() || !self.all_clockwise(surface, nat, work)? {
            return Ok(None);
        }
        let mine: Vec<(EdgeId, Sense)> = f.loops.iter().flatten().copied().collect();
        if !self.patch_beside(fi, &mine, work)? {
            return Ok(None);
        }
        for kin in self.kin_on_surface(fi, &mine) {
            if self.all_clockwise(&kin.surface, &kin.loops, work)? {
                return Ok(None);
            }
        }
        let wait = BuildError::Pending {
            entity: f.entity,
            waits: Waits::Seamless,
        };
        let spans: Vec<(f64, f64)> = lifted
            .iter()
            .map(|l| {
                let us = l.uses.iter().flat_map(|u| &u.pts).map(|p| p.x / period);
                let (lo, hi) = us.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                    (a.min(x), b.max(x))
                });
                let start = lo.rem_euclid(1.0);
                (start, start + (hi - lo))
            })
            .collect();
        let ([south, north], true) = (
            &poles(surface)[..],
            spans.iter().all(|(lo, hi)| hi - lo < 1.0),
        ) else {
            return Err(wait);
        };
        let Some(u) = widest_free(&spans, 0.0).map(|turn| turn * period) else {
            return Err(wait);
        };
        let ends = [south.v, north.v].map(|v| Point2 { x: u, y: v });
        let Some((curve, over)) = seam_curve(surface, ends[0], ends[1]) else {
            return Err(wait);
        };
        let gap = Length::from_mm(4.0 * reach);
        for &(e, _) in &mine {
            let Some(x) = self.edge_in(e) else {
                return Err(wait);
            };
            work.charge(1)?;
            let apart = curve.proved_apart(over, &x.curve, x.interval, gap, work.stop);
            if !apart.map_err(|_| BuildError::Cancelled)? {
                return Err(wait);
            }
        }
        Ok(Some(u))
    }
}

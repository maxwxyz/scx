// Written for solidcorex. Apache-2.0.
//! A face's box read on the surface's own period (PF9299).
//!
//! A procedural surface or a net that closes repeats, but what the searches read of it (its
//! generator's range, its knots) is one period from the domain's base, home. A face's box may lie
//! a turn on, or run across the seam (a twisted tube's wall whose trims run from 0.85 of a period
//! before the seam to 0.12 past it). Searched as it stands such a box lost what lies outside
//! home, in silence. So the box is read at home, the whole period where it runs across the
//! seam by however little, and each hit is moved back to the box's turn.

use scx_num::domain::ParamDomain;
use scx_num::extent1d::Extent1d;
use scx_num::extent2d::Extent2d;
use scx_num::vector2d::Point2;

use crate::Surface;
use crate::error::SurfaceError;
use crate::intersect::CurveSurfaceHit;

/// The most periods a box may span. A face covers its surface once, so its box spans one and
/// its rounding, or a few on a strip that winds; a box of more is no face's.
const MOST: f64 = 64.0;

/// One direction of the box.
#[derive(Debug, Clone, Copy)]
struct Axis {
    /// What is read, at home.
    home: Extent1d,
    /// The box asked and the period, where `home` is not the box itself.
    turned: Option<(Extent1d, f64)>,
}

/// A uv box of a surface, and where it is read ([the module](self)).
#[derive(Debug, Clone, Copy)]
pub struct Turns {
    window: Extent2d,
    u: Axis,
    v: Axis,
}

impl Turns {
    /// How the box `uv` of `surface` is read. The box itself where it lies in the surface's own
    /// period, and for every kind that takes its periods in the search.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::Undecided`] for a box that cannot be covered: one of more than 64
    /// periods, or so far from home that its place in the period is lost to rounding.
    pub fn of(surface: &Surface, uv: &Extent2d) -> Result<Self, SurfaceError> {
        let whole = |x: Extent1d| Axis {
            home: x,
            turned: None,
        };
        if !matches!(surface, Surface::Procedural(_) | Surface::Nurbs(_)) {
            return Ok(Self {
                window: *uv,
                u: whole(uv.x_interval()),
                v: whole(uv.y_interval()),
            });
        }
        let d = surface.domain();
        let lost = SurfaceError::Undecided { t: 0.0 };
        let u = axis(d.u, uv.x_interval()).ok_or(lost)?;
        let v = axis(d.v, uv.y_interval()).ok_or(lost)?;
        let window = Extent2d::from_bounds(u.home.min(), v.home.min(), u.home.max(), v.home.max())
            .ok_or(lost)?;
        Ok(Self { window, u, v })
    }

    /// The box to read and search, in the surface's own period.
    #[must_use]
    pub const fn window(&self) -> &Extent2d {
        &self.window
    }

    /// `uv`, a place of the box asked, in the box read: where a net of the window is evaluated.
    #[must_use]
    pub fn home(&self, uv: Point2) -> Point2 {
        Point2::new(self.u.to_home(uv.x), self.v.to_home(uv.y))
    }

    /// The hits of a search over [`Turns::window`] as hits of the box asked: each point at its
    /// turn there (at each, in a box of more than a period), and those of the window outside
    /// the box left out. An overlap has no uv and is kept as it is, though the box may hold less
    /// of it.
    #[must_use]
    pub fn hits(&self, found: Vec<CurveSurfaceHit>) -> Vec<CurveSurfaceHit> {
        if self.u.turned.is_none() && self.v.turned.is_none() {
            return found;
        }
        let mut out = Vec::with_capacity(found.len());
        for hit in found {
            let CurveSurfaceHit::Point {
                t,
                uv,
                point,
                contact,
            } = hit
            else {
                out.push(hit);
                continue;
            };
            for u in self.u.places(uv.x) {
                out.extend(self.v.places(uv.y).map(|v| CurveSurfaceHit::Point {
                    t,
                    uv: Point2::new(u, v),
                    point,
                    contact,
                }));
            }
        }
        out
    }
}

/// How the range `x` is read on a direction `d`; `None` where it cannot be covered.
///
/// An end past the seam by no more than its own rounding ([`slack`], as
/// [`one_period`](crate::one_period) takes it) is cut there. Nothing is lost by it: the end is
/// the reach of the face's boundary, so a place of the face past the seam has the boundary
/// within that rounding of it, and the seam's own places are read.
fn axis(d: ParamDomain, x: Extent1d) -> Option<Axis> {
    let ParamDomain::Periodic { period, base, .. } = d else {
        return Some(Axis {
            home: x,
            turned: None,
        });
    };
    if x.min() >= base && x.max() <= base + period {
        return Some(Axis {
            home: x,
            turned: None,
        });
    }
    let far = x.min().abs().max(x.max().abs()).max(base.abs());
    if x.length() > MOST * period || far * f64::EPSILON * 1e6 > period {
        return None;
    }
    // In one turn the same stretch at home will do, else the whole period.
    let slack = slack(x, period);
    let turn = ((x.min() + slack - base) / period).floor() * period;
    let (lo, hi) = (x.min() - turn, x.max() - turn);
    let home = if hi <= base + period + slack {
        // Moved ends are rounded: the stretch is read that much wider.
        let wide = if turn == 0.0 { 0.0 } else { slack };
        Extent1d::new((lo - wide).max(base), (hi + wide).min(base + period))?
    } else {
        Extent1d::new(base, base + period)?
    };
    Some(Axis {
        home,
        turned: Some((x, period)),
    })
}

/// What moving a place of `x` whole periods may round by, and more.
fn slack(x: Extent1d, period: f64) -> f64 {
    16.0 * f64::EPSILON * (period + x.min().abs() + x.max().abs())
}

impl Axis {
    /// The places in the box asked of the place `at` read at home. In a box of a period or less
    /// one at most: where both ends are the seam, a place on it is given once.
    fn places(&self, at: f64) -> impl Iterator<Item = f64> {
        let (first, last, step, ends, once) = match self.turned {
            None => (0.0, 0.0, 0.0, None, true),
            Some((x, period)) => {
                let s = slack(x, period);
                (
                    ((x.min() - s - at) / period).ceil(),
                    ((x.max() + s - at) / period).floor(),
                    period,
                    Some(x),
                    x.length() <= period + 2.0 * s,
                )
            }
        };
        let last = if once { last.min(first) } else { last };
        core::iter::successors(Some(first), |k| Some(k + 1.0))
            .take_while(move |k| *k <= last)
            .map(move |k| {
                let to = at + k * step;
                ends.map_or(to, |x| to.clamp(x.min(), x.max()))
            })
    }

    /// The place at home of the place `at` of the box asked.
    fn to_home(self, at: f64) -> f64 {
        let Some((_, period)) = self.turned else {
            return at;
        };
        let home = at - ((at - self.home.min()) / period).floor() * period;
        home.clamp(self.home.min(), self.home.max())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(lo: f64, hi: f64) -> Option<Axis> {
        axis(
            ParamDomain::periodic(1.0, 0.0).unwrap(),
            Extent1d::new(lo, hi).unwrap(),
        )
    }

    /// Every place of a box that runs across the seam is read, by however little it does.
    #[test]
    fn a_box_across_the_seam_is_read_whole() {
        for (lo, hi) in [
            (-0.88, 1e-10),
            (-1e-10, 0.88),
            (-1e-13, 0.5),
            (0.5, 1.0 + 1e-13),
            (0.5, 1.5),
            (-0.25, 2.5),
        ] {
            let a = at(lo, hi).unwrap();
            assert_eq!((a.home.min(), a.home.max()), (0.0, 1.0), "{lo} {hi}");
            for k in 0..=100 {
                let x = lo + (hi - lo) * f64::from(k) / 100.0;
                let home = a.to_home(x);
                assert!((0.0..=1.0).contains(&home), "{lo} {hi}: {x} at {home}");
                let near = |y: f64| {
                    let d = (y - x).abs();
                    // a place on the seam is given once, at either end
                    d < 1e-12 || (hi - lo <= 1.0 + 1e-12 && (d - 1.0).abs() < 1e-12)
                };
                assert!(a.places(home).any(near), "{lo} {hi}: {x}");
            }
        }
    }

    /// An end the box's rounding puts past the seam does not make it a whole period.
    #[test]
    fn a_box_rounded_past_the_seam_is_cut_there() {
        for (lo, hi, want) in [
            (-1e-16, 0.5, (0.0, 0.5)),
            (0.5, 1.0 + 4e-16, (0.5, 1.0)),
            (-2e-300, 1.0 + 4e-16, (0.0, 1.0)),
        ] {
            let a = at(lo, hi).unwrap();
            assert_eq!((a.home.min(), a.home.max()), want);
            assert_eq!(a.places(a.home.min()).count(), 1);
        }
    }

    /// A box in the surface's own period is read as it is, one in another turn as the same
    /// stretch, and a place outside the box is given nowhere.
    #[test]
    fn a_box_in_one_turn_is_read_as_its_stretch() {
        let a = at(0.25, 1.0).unwrap();
        assert!(a.turned.is_none());
        let a = at(-2.75, -2.5).unwrap();
        assert!((a.home.min() - 0.25).abs() < 1e-12 && (a.home.max() - 0.5).abs() < 1e-12);
        let to: Vec<f64> = a.places(0.375).collect();
        assert_eq!(to, [-2.625]);
        assert_eq!(at(-0.88, 0.1).unwrap().places(0.11).count(), 0);
        assert_eq!(at(-0.25, 2.5).unwrap().places(0.25).count(), 3);
    }

    /// A box whose places in the period are lost, or of too many periods, is refused: neither
    /// is walked turn by turn.
    #[test]
    fn a_box_that_cannot_be_covered_is_refused() {
        // 2^53
        let far = 9_007_199_254_740_992.0_f64;
        assert!(at(far, far + 2.0).is_none());
        assert!(at(0.5, 1e6).is_none());
    }
}

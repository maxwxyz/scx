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

    /// The hits of a search over [`Turns::window`] as hits of the box asked, those outside it
    /// left out. A point the box holds at two turns or more (the ends of a box of about a
    /// period, a longer box) is one meeting still, given at the place `rank` puts highest, the
    /// first of equals: a caller that trims the box ranks a place on the face above one off it.
    /// An overlap has no uv and is kept as it is, though the box may hold less of it.
    #[must_use]
    pub fn hits(
        &self,
        found: Vec<CurveSurfaceHit>,
        rank: impl Fn(Point2) -> u8,
    ) -> Vec<CurveSurfaceHit> {
        if self.u.turned.is_none() && self.v.turned.is_none() {
            return found;
        }
        found
            .into_iter()
            .filter_map(|hit| {
                let CurveSurfaceHit::Point {
                    t,
                    uv,
                    point,
                    contact,
                } = hit
                else {
                    return Some(hit);
                };
                let places = self
                    .u
                    .places(uv.x)
                    .flat_map(|u| self.v.places(uv.y).map(move |v| Point2::new(u, v)));
                let uv = places.min_by_key(|&at| core::cmp::Reverse(rank(at)))?;
                Some(CurveSurfaceHit::Point {
                    t,
                    uv,
                    point,
                    contact,
                })
            })
            .collect()
    }
}

/// How the range `x` is read on a direction `d`; `None` where it cannot be covered.
///
/// A box that runs past the seam by anything at all is read over the whole period: the stretch
/// past it, however short in the parameter, is at the period's other end, and how long it is in
/// space is not known here. Rounding only ever widens what is read.
// perf: a face that ends on the seam, its box rounded an ulp past it, is read over the whole
// period where a part would do.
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
    // In one turn, clear of the seam by more than moving it rounds, the same stretch at home will
    // do, read that much wider; else the whole period.
    let slack = slack(x, period);
    let turn = ((x.min() - base) / period).floor() * period;
    let (lo, hi) = (x.min() - turn - slack, x.max() - turn + slack);
    let home = if lo >= base && hi <= base + period {
        Extent1d::new(lo, hi)?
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
    /// Every place in the box asked of the place `at` read at home. One within rounding of an end
    /// is taken for the end.
    fn places(&self, at: f64) -> impl Iterator<Item = f64> {
        let (first, last, step, ends) = match self.turned {
            None => (0.0, 0.0, 0.0, None),
            Some((x, period)) => {
                let s = slack(x, period);
                (
                    ((x.min() - s - at) / period).ceil(),
                    ((x.max() + s - at) / period).floor(),
                    period,
                    Some(x),
                )
            }
        };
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
    #![allow(clippy::unwrap_used, clippy::panic, clippy::float_cmp)]

    use scx_num::vector3d::Point3;

    use super::*;
    use crate::intersect::Contact;

    fn at(lo: f64, hi: f64) -> Option<Axis> {
        axis(
            ParamDomain::periodic(1.0, 0.0).unwrap(),
            Extent1d::new(lo, hi).unwrap(),
        )
    }

    /// Every place of a box that runs across the seam is read, by however little it does: its
    /// place at home is in the window, and is moved back to it.
    #[test]
    fn a_box_across_the_seam_is_read_whole() {
        // 2^-48, 2^31 and 2^-17
        let (tiny, high, step) = (
            3.552_713_678_800_501e-15,
            2_147_483_648.0,
            7.629_394_531_25e-6,
        );
        for (lo, hi) in [
            (-0.88, 1e-10),
            (-1e-10, 0.88),
            (-1e-13, 0.5),
            (0.5, 1.0 + 1e-13),
            (-tiny, 0.5),
            (0.5, 1.0 + tiny),
            (-tiny, 1.0),
            (0.0, 1.0 + tiny),
            (-1e-16, 0.5),
            (high - step, high + 0.5),
            (high - 0.5, high + step),
            (0.5, 1.5),
            (-0.25, 2.5),
        ] {
            let a = at(lo, hi).unwrap();
            assert_eq!((a.home.min(), a.home.max()), (0.0, 1.0), "{lo} {hi}");
            let s = slack(Extent1d::new(lo, hi).unwrap(), 1.0);
            let ends = [lo * 0.5, lo + step * 0.5, hi - step * 0.5, hi - tiny * 0.5];
            let across = (0..=100).map(|k| lo + (hi - lo) * f64::from(k) / 100.0);
            for x in across.chain(ends).filter(|x| (lo..=hi).contains(x)) {
                let home = a.to_home(x);
                assert!((0.0..=1.0).contains(&home), "{lo} {hi}: {x} at {home}");
                // The same place of the surface, not the window's nearer end.
                let off = (x - home).rem_euclid(1.0);
                assert!(off.min(1.0 - off) <= s, "{lo} {hi}: {x} at {home}");
                assert!(a.places(home).any(|y| (y - x).abs() <= s), "{lo} {hi}: {x}");
            }
        }
    }

    /// A stretch past the seam shorter than the rounding is at the period's other end, not at
    /// the end of the box; and a hit held at both ends of a box is one hit, at the place the
    /// caller ranks highest.
    #[test]
    fn a_hit_at_both_ends_of_a_box_is_given_where_it_is_wanted() {
        let half = 1.776_356_839_400_250_5e-15; // 2^-49
        let a = at(-2.0 * half, 0.5).unwrap();
        assert_eq!(a.to_home(-half), 1.0 - half);
        assert_eq!(a.places(1.0 - half).collect::<Vec<_>>(), [-half]);
        let u = at(-2.0 * half, 1.0).unwrap();
        assert_eq!(
            u.places(1.0 - half).collect::<Vec<_>>(),
            [-half, 1.0 - half]
        );
        let v = at(0.0, 1.0).unwrap();
        let turns = Turns {
            window: Extent2d::from_bounds(0.0, 0.0, 1.0, 1.0).unwrap(),
            u,
            v,
        };
        let hit = CurveSurfaceHit::Point {
            t: 0.0,
            uv: Point2::new(1.0 - half, 0.5),
            point: Point3::ORIGIN,
            contact: Contact::Crossing,
        };
        for low in [true, false] {
            let hits = turns.hits(vec![hit], |uv| u8::from((uv.x < 0.0) == low));
            let [CurveSurfaceHit::Point { uv, .. }] = hits.as_slice() else {
                panic!("{hits:?}");
            };
            assert_eq!(uv.x < 0.0, low);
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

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
use scx_num::expansion::Expansion;
use scx_num::extent1d::Extent1d;
use scx_num::extent2d::Extent2d;
use scx_num::units::Resolution;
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
pub struct Turns<'a> {
    surface: &'a Surface,
    window: Extent2d,
    u: Axis,
    v: Axis,
}

/// One turn's copy of a place read at home ([`Axis::places`]).
#[derive(Debug, Clone, Copy)]
struct Place {
    /// Where it is in the box asked.
    at: f64,
    /// `at` at home: the place read, or where it has to move to be in the box.
    home: f64,
    /// Whether the copy itself is past an end of the box, by less than [`slack`]: `at` is that
    /// end.
    moved: bool,
}

impl<'a> Turns<'a> {
    /// How the box `uv` of `surface` is read. The box itself where it lies in the surface's own
    /// period, and for every kind that takes its periods in the search.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::Undecided`] for a box that cannot be covered: one of more than 64
    /// periods, or so far from home that its place in the period is lost to rounding.
    pub fn of(surface: &'a Surface, uv: &Extent2d) -> Result<Self, SurfaceError> {
        let whole = |x: Extent1d| Axis {
            home: x,
            turned: None,
        };
        if !matches!(surface, Surface::Procedural(_) | Surface::Nurbs(_)) {
            return Ok(Self {
                surface,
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
        Ok(Self {
            surface,
            window,
            u,
            v,
        })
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
    ///
    /// Whether the box holds a copy is told exactly. One past an end by no more than the
    /// rounding is on that end only where the surface moves by no more than `res` from the one
    /// to the other, `res` being the resolution of the search and so how well it knows the
    /// place; else it is outside, and the hit is left out where it has no other copy.
    #[must_use]
    pub fn hits(
        &self,
        found: Vec<CurveSurfaceHit>,
        res: Resolution,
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
                let at_home = |u: f64, v: f64| self.surface.point(Point2::new(u, v));
                let (_, uv) = self
                    .u
                    .places(uv.x)
                    .flat_map(|u| self.v.places(uv.y).map(move |v| (u, v)))
                    .filter(|(u, v)| {
                        !(u.moved || v.moved)
                            || (at_home(u.home, v.home) - at_home(uv.x, uv.y)).length()
                                <= res.zone().mm()
                    })
                    .map(|(u, v)| (u.moved || v.moved, Point2::new(u.at, v.at)))
                    .min_by_key(|&(moved, at)| (core::cmp::Reverse(rank(at)), moved))?;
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
    /// The copies of the place `at` read at home that the box asked holds, and those past an end
    /// of it by no more than [`slack`], each told by the exact value of `at` and its periods.
    fn places(&self, at: f64) -> impl Iterator<Item = Place> {
        let (first, last, turned) = match self.turned {
            None => (0.0, 0.0, None),
            Some((x, period)) => {
                let s = slack(x, period);
                (
                    ((x.min() - s - at) / period).ceil(),
                    ((x.max() + s - at) / period).floor(),
                    Some((x, period)),
                )
            }
        };
        core::iter::successors(Some(first), |k| Some(k + 1.0))
            .take_while(move |k| *k <= last)
            .map(move |k| {
                let Some((x, period)) = turned else {
                    return Place {
                        at,
                        home: at,
                        moved: false,
                    };
                };
                let copy = Expansion::of(k)
                    .mul(&Expansion::of(period))
                    .add(&Expansion::of(at));
                let below = Expansion::of(x.min()).sub(&copy);
                let above = copy.sub(&Expansion::of(x.max()));
                if below.sign() > 0 {
                    Place {
                        at: x.min(),
                        home: at + below.enclosure().hi,
                        moved: true,
                    }
                } else if above.sign() > 0 {
                    Place {
                        at: x.max(),
                        home: at - above.enclosure().hi,
                        moved: true,
                    }
                } else {
                    Place {
                        at: (at + k * period).clamp(x.min(), x.max()),
                        home: at,
                        moved: false,
                    }
                }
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

    use std::sync::Arc;

    use scx_curve::{Curve, Line};
    use scx_num::budget::{Budget, Stop};
    use scx_num::vector3d::{Point3, Vec3};
    use scx_nurbs::KnotVector;
    use scx_nurbs_surface::{Net, NurbsSurface, ParamAxis};

    use super::*;
    use crate::intersect::{Contact, intersect_curve};

    fn at(lo: f64, hi: f64) -> Option<Axis> {
        axis(
            ParamDomain::periodic(1.0, 0.0).unwrap(),
            Extent1d::new(lo, hi).unwrap(),
        )
    }

    /// The places of the box that are copies of `home` themselves, none moved to an end.
    fn held(a: Axis, home: f64) -> Vec<f64> {
        a.places(home).filter(|p| !p.moved).map(|p| p.at).collect()
    }

    /// The wall of a 2.5 mm square, 1 high, its outline of period 1 from the corner at the
    /// origin, a quarter a side; `back` runs the outline the other way round, `across` takes it for v.
    fn square([back, across]: [bool; 2]) -> Surface {
        let round = KnotVector::new(1, vec![0.0, 0.0, 0.25, 0.5, 0.75, 1.0, 1.0]).unwrap();
        let up = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        let mut ring = [[0.0, 0.0], [2.5, 0.0], [2.5, 2.5], [0.0, 2.5], [0.0, 0.0]];
        if back {
            ring.reverse();
        }
        let n = if across {
            let points = [0.0, 1.0]
                .iter()
                .flat_map(|&z| ring.map(|[x, y]| [x, y, z]))
                .collect();
            NurbsSurface::new(up, round, Net::new(2, 5, points).unwrap(), None)
        } else {
            let points = ring
                .iter()
                .flat_map(|&[x, y]| [0.0, 1.0].map(|z| [x, y, z]))
                .collect();
            NurbsSurface::new(round, up, Net::new(5, 2, points).unwrap(), None)
        };
        let axis = if across { ParamAxis::V } else { ParamAxis::U };
        Surface::Nurbs(Arc::new(n.unwrap().with_period(axis).unwrap()))
    }

    /// Review 1312Y: 2^31 turns out, where a place rounds by 5e-7 of a turn, a box starts `d` =
    /// 2^-17 of a turn, 7.6e-5 mm of wall, before the seam, or ends as far past it. A line along x
    /// meets the wall's last side `y` from the seam. Within the box the hit is given with its own
    /// place, on the end exactly too; past the end it is none, though by less than the slack:
    /// it was given on the end, 7.6e-5 mm from its point. Past it by under the resolution, it is on
    /// the end. Both ends, and the period along u and v.
    #[test]
    fn a_hit_past_an_end_of_the_box_is_not_put_on_it() {
        let (high, d) = (2_147_483_648.0, 7.629_394_531_25e-6);
        for across in [false, true] {
            for back in [false, true] {
                let s = square([back, across]);
                let (lo, hi) = if back {
                    (high - 0.5, high + d)
                } else {
                    (high - d, high + 0.5)
                };
                let asked = if across {
                    Extent2d::from_bounds(0.0, lo, 1.0, hi)
                } else {
                    Extent2d::from_bounds(lo, 0.0, hi, 1.0)
                }
                .unwrap();
                let turns = Turns::of(&s, &asked).unwrap();
                for (y, held) in [
                    (5.0, true),
                    (10.0, true),
                    (10.5, true),
                    (12.0, false),
                    (20.0, false),
                ] {
                    let what = format!("across {across}, back {back}, {y} d");
                    let from = Point3::new(0.0, y * d, 0.5);
                    let found = intersect_curve(
                        &Curve::Line(Line::new(from, Vec3::new(1.0, 0.0, 0.0)).unwrap()),
                        &Extent1d::new(-1.0, 1.0).unwrap(),
                        &s,
                        turns.window(),
                        Resolution::DEFAULT,
                        &mut Budget::unlimited(),
                        &Stop::new(),
                    )
                    .unwrap();
                    assert_eq!(found.len(), 1, "{what}: {found:?}");
                    let hits = turns.hits(found, Resolution::DEFAULT, |_| 0);
                    assert_eq!(hits.len(), usize::from(held), "{what}: {hits:?}");
                    for h in hits {
                        let CurveSurfaceHit::Point { uv, point, .. } = h else {
                            panic!("{what}: {h:?}");
                        };
                        let off = (s.point(turns.home(uv)) - point).length();
                        assert!(off <= 1e-5, "{what}: {off:e} from its point");
                    }
                }
            }
        }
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
                assert!(
                    a.places(home).any(|p| (p.at - x).abs() <= s),
                    "{lo} {hi}: {x}"
                );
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
        assert_eq!(held(a, 1.0 - half), [-half]);
        let u = at(-2.0 * half, 1.0).unwrap();
        assert_eq!(held(u, 1.0 - half), [-half, 1.0 - half]);
        let v = at(0.0, 1.0).unwrap();
        let s = square([false; 2]);
        let turns = Turns {
            surface: &s,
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
            let hits = turns.hits(vec![hit], Resolution::DEFAULT, |uv| {
                u8::from((uv.x < 0.0) == low)
            });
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
        assert_eq!(held(a, 0.375), [-2.625]);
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

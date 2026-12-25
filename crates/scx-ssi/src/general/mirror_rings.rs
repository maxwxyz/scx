// Written for solidcorex. Apache-2.0.
//! Two ring tori of one size that are mirror images of each other (row PF8508: the rounds of two
//! of a ball's rims, seen alike from its centre): the curves in the mirror plane in closed form,
//! with the proof that the extents hold no other.
//!
//! Such a pair is hard for a march where the two are nearly tangent: rounds that only just cross
//! leave a lens thinner than the resolution, half a millimetre long and 2e-5 deep. The mirror
//! plane cuts each torus steeply there however thin the lens is.
//!
//! # The closed form
//!
//! `M` is the plane halfway between the centres `o_A`, `o_B`, `n` its unit normal towards `o_B`,
//! `2 d` the centres' distance. `A`'s axis `z` has `z . n = alpha`, and `n = alpha z + beta e`
//! with `e` square to `z`, `beta > 0`. A point of `A` at the angle `u` about `z` from `e` and at
//! the tube angle `v` is `rho = R + r cos v` from the axis and `r sin v` along it, so it is on
//! `M` where `alpha r sin v + beta rho cos u = d`:
//!
//! `P cos v + Q sin v = T`, `P = beta r cos u`, `Q = alpha r`, `T = d - beta R cos u`,
//!
//! so `v = phi +- acos(T / H)` with `H = hypot(P, Q)`, `phi = atan2(Q, P)`. The two signs are the
//! two families. A point of `A` on `M` is its own mirror image, so it is on `B` too.
//!
//! For `cos u >= 0` the ratio `T / H` falls as `cos u` grows (its derivative by `cos u` has the
//! sign of `-(R Q^2 + d beta r^2 cos u)`), and with `d > |Q|` it is past 1 where `cos u <= 0`,
//! `T = d + beta R |cos u|` then being more than `|Q| + beta r |cos u| >= H`. So each family is
//! one arc about `u = 0`, on which `psi = acos(T / H)` falls to nothing at both ends. The walk
//! stops at `psi = PSI`; the rest, `v` within `PSI` of `phi`, is to be outside the extents
//! ([`Mirror::families`]).
//!
//! # Nothing off the plane
//!
//! Let a point at the height `m` over `M` be on both tori, at the tube angles `v_A` on `A` and
//! `v_B` on `B` (measured in the mirror image of `A`'s axes). From `|p - o_A|^2 + R^2 - r^2 = 2 R
//! rho_A`, the same of `B`, and `rho^2 = |p - o|^2 - w^2` with `w` the height along the axis:
//!
//! `m (h(v_A) + h(v_B)) = 0`, `h(v) = 2 d cos v + 2 R alpha sin v`.
//!
//! So where `h` keeps one sign over both extents' tube angles, every common point is on `M`. A
//! ball's round runs from its rim on the plane to its rim on the ball, and `h` is zero just at
//! the latter: there both `h` are zero, both angles are that rim's, and `2 d m = R r (cos v_A -
//! cos v_B)` puts the point on `M` again. An extent that runs past its rim by a little, and tori
//! that mirror each other only to rounding, leave a small `m`; [`Mirror::off_plane`] bounds it.
//! Such a point is within `m / sin psi` of the plane's curve along the torus, and where that may be
//! past the resolution the pair is not this module's. A face's extent runs past its rim by what
//! its own sharp lines were fitted to, a hundred-thousandth of a millimetre: that is held.
//!
//! # Bounds
//!
//! A chord over `du` leaves its curve by at most `|p''| du^2 / 8`. With `G(u, v) = P cos v + Q sin
//! v - T`: `G_v = -+ H sin psi`, `|G_u| = beta rho |sin u|`, `|G_uu| = beta rho |cos u|`, `|G_uv|
//! = beta r |sin u sin v|` and `G_vv = -T` on the curve, which bound `v'` and `v''`, and
//! `|p''| <= r |v''| + r v'^2 + 2 r |v'| + rho`.

use scx_num::expansion::Expansion;
use scx_num::extent2d::Extent2d;
use scx_num::fmath;
use scx_num::frame::Frame;
use scx_num::tol::rounding_of_copies;
use scx_num::vector2d::Point2;
use scx_num::vector3d::Vec3;
use scx_surface::{Surface, Torus};

use super::Traced;
use super::closed_walk::{Bounds, Pt, RunPt, Seg, Walk, Way, traced, wrap, zip2, zip3};
use super::net::up;
use super::ring_pair::Axes;
use crate::SsiError;

use core::f64::consts::{FRAC_PI_2, PI, TAU};

/// Where the walk of a family stops short of its end, as the angle `psi` (module docs), and the
/// room the excluded rest is given past it. The curve turns back in `u` at `psi = 0`; one radian
/// from it `u` still runs along the curve.
const PSI: f64 = 1.0;
const ROOM: f64 = 0.01;

/// The most `|cos psi|` may be: `M` then cuts the torus at 18 degrees or more.
const STEEP: f64 = 0.95;

/// How steeply the tori may cross in the middle of their curve, `2 |T| / r` at `u = 0`, for the
/// pair to be this module's. A walk's spans are bounded by their chords, some hundreds of them on
/// a curve a few millimetres long, where the march makes a few tens; a pair that crosses more
/// steeply is the march's, which resolves it. Measured, not proved: rounds of a ball and of two
/// hole rims that the march refused crossed at 0.05 or less, and at 1.1 (a ball of radius 14.5 in
/// a cube of half side 10) making and checking a body with this module's line took about 2.5 times
/// the work.
const NEARLY: f64 = 0.1;

/// An angle range, `[from, to]`, over at most a turn.
type Turn = [f64; 2];

/// The pair in `A`'s axes (module docs).
struct Mirror<'s> {
    a: Axes<'s>,
    b: Axes<'s>,
    /// `n`'s part square to `A`'s axis, and the third axis.
    e: Vec3,
    f: Vec3,
    big: f64,
    small: f64,
    d: f64,
    alpha: f64,
    beta: f64,
    /// `B`'s tube angle is this times the mirror image's.
    turn: f64,
    /// How far `B`'s points stand at most from the mirror image of `A`'s, of the numbers as
    /// stored ([`stand_apart`]): 0 only where that is exactly so.
    apart: f64,
    size: f64,
    d2: [[f64; 3]; 2],
    bar: f64,
}

impl<'s> Mirror<'s> {
    /// The pair, where the second torus is the first's mirror image to the rounding of the numbers
    /// they are stored in ([`rounding_of_copies`]) and the two nearly touch ([`NEARLY`]); `None`
    /// for any other.
    fn of(a: &'s Surface, b: &'s Surface, bar: f64) -> Option<Self> {
        let (Surface::Torus(ta), Surface::Torus(tb)) = (a, b) else {
            return None;
        };
        let (big, small) = (ta.major().mm(), ta.minor().mm());
        let (aa, ab) = (Axes::of(ta), Axes::of(tb));
        let size = [aa.o.x, aa.o.y, aa.o.z, ab.o.x, ab.o.y, ab.o.z]
            .iter()
            .fold(0.0_f64, |m, x| m.max(x.abs()))
            + big
            + small;
        let o = ab.o - aa.o;
        let d = 0.5 * o.length();
        let n = o.normalized()?.as_vec();
        let alpha = aa.z.dot(n);
        let image = aa.z - n * (2.0 * alpha);
        let turn = if image.dot(ab.z) < 0.0 { -1.0 } else { 1.0 };
        // read as computed first: the exact reading is for a pair that may be this module's
        let to = ab.z * turn;
        let tilt = (aa.z - to).cross(o).length() + (aa.z + to).dot(o).abs();
        let rounding = rounding_of_copies(size).mm();
        // NaN is no pair either
        if !(tilt / o.length() * (big + small) <= 2.0 * rounding
            && d > (alpha * small).abs() + rounding)
        {
            return None;
        }
        let e = (n - aa.z * alpha).normalized()?.as_vec();
        let beta = n.dot(e);
        if 2.0 * (d - beta * big).abs() > NEARLY * small {
            return None;
        }
        let apart = stand_apart([ta, tb], [&aa, &ab], turn);
        if apart.is_nan() || apart > rounding {
            return None;
        }
        Some(Self {
            f: aa.z.cross(e),
            a: aa,
            b: ab,
            e,
            big,
            small,
            d,
            alpha,
            beta,
            turn,
            apart,
            size,
            d2: [ta.second_partials_most(), tb.second_partials_most()],
            bar,
        })
    }

    /// `T / H` at `cos u = c`.
    fn ratio(&self, c: f64) -> f64 {
        (self.d - self.beta * self.big * c)
            / fmath::hypot(self.beta * self.small * c, self.alpha * self.small)
    }

    fn phi(&self, c: f64) -> f64 {
        fmath::atan2(self.alpha, self.beta * c)
    }

    /// The families of the closed form the extents may hold, by their signs, and the `u` each is
    /// walked to on either side of 0; `None` where the walk would leave out what an extent may
    /// hold, or where the plane does not cut the torus steeply all along (module docs).
    fn families(&self, tubes: [Turn; 2]) -> Option<(Vec<f64>, f64)> {
        let stop = fmath::cos(PSI);
        let least = self.ratio(1.0);
        if !(least > -STEEP && least < stop) {
            return None;
        }
        // the ratio falls from past 1 at `c = 0` to `least` at `c = 1`
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if self.ratio(mid) > stop {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let far = fmath::atan2((1.0 - hi * hi).max(0.0).sqrt(), hi);
        // `phi` runs from its value at `c = 1` to `+- pi / 2` at `c = 0`
        let (p0, p1) = (self.phi(1.0), self.phi(0.0));
        let phi = [p0.min(p1), p0.max(p1)];
        let most = fmath::atan2((1.0 - least * least).sqrt(), least);
        let mut out = Vec::new();
        for s in [1.0, -1.0] {
            let swept = |psi: f64| {
                let psi = psi + ROOM;
                if s > 0.0 {
                    [phi[0] - ROOM, phi[1] + psi]
                } else {
                    [phi[0] - psi, phi[1] + ROOM]
                }
            };
            let clear = |of: Turn| tubes.iter().any(|t| apart(*t, of));
            if clear(swept(most)) {
                continue;
            }
            if !clear(swept(PSI)) {
                return None;
            }
            out.push(s);
        }
        Some((out, far))
    }

    /// A bound on how far from the mirror plane a point of both tori within the tube angles
    /// `tubes` is (module docs); infinite where `h` changes sign inside them.
    ///
    /// Of tori that mirror each other to `t` only (`apart`), `m (h_A + h_B)` is not zero but at
    /// most `t (rho_A + rho_B)`. So for any `l > 0` either `|m| <= 2 t (R + r) / l`, or `|h_A +
    /// h_B| <= l`; and then, with neither `h` past zero by more than `x` on the wrong side, both
    /// are within `x + l` of it, both angles within `w = asin((x + l) / K)` of the one zero of `h =
    /// K cos(v - eta)` there, where `|sin v| = |cos eta| = 2 d / K`, and `2 d |m| <= R r |cos v_A -
    /// cos v_B| + r t`, the cosines no more than `2 w (2 d / K + w)` apart. Any `l` will do.
    fn off_plane(&self, tubes: [Turn; 2]) -> f64 {
        let (x, y) = (2.0 * self.d, 2.0 * self.big * self.alpha);
        let (k, eta) = (fmath::hypot(x, y), fmath::atan2(y, x));
        let [a, b] = tubes;
        // `B`'s range by whole turns beside `A`'s: one zero of `h`, half a turn from the next
        let by = (((a[0] + a[1]) - (b[0] + b[1])) / (2.0 * TAU)).round() * TAU;
        let wide = a[1].max(b[1] + by) - a[0].min(b[0] + by);
        if wide.is_nan() || wide > 3.0 {
            return f64::INFINITY;
        }
        let (ha, hb) = (cosines(a, eta), cosines(b, eta));
        let past = ha[1].max(hb[1]).min(-ha[0].min(hb[0])).max(0.0);
        let past = k * (past + 64.0 * f64::EPSILON);
        // what the angles and `h` are computed to counts with what parts the tori
        let (big, small) = (self.big, self.small);
        let t = self.apart + 16.0 * f64::EPSILON * self.size;
        let l = (2.0 * t * (big + small) * k * 2.0 * self.d / (PI * big * small)).sqrt();
        let sine = (past + l) / k;
        if sine > 0.05 {
            return f64::INFINITY;
        }
        let near = fmath::atan2(sine, (1.0 - sine * sine).sqrt());
        let cosines = 2.0 * near * (x / k + near);
        let by_angle = (big * small * cosines + small * t) / (2.0 * self.d);
        up(1.1 * by_angle.max(2.0 * t * (big + small) / l))
    }

    /// How far a point of the plane's curve at `u` can stand from the crossing of the tori as they
    /// are stored. `apart` between them moves the crossing by that over the sine they cross at,
    /// `2 |T| / r`; beside a place where they touch, by no more than the way along the curve to
    /// where they cross plainly and what it is moved there. Nothing for an exact pair.
    fn moved(&self, u: f64) -> f64 {
        if self.apart == 0.0 {
            return 0.0;
        }
        let (d, big) = (self.d, self.beta * self.big);
        let noise = 4.0 * f64::EPSILON * (d + big);
        let across = |u: f64| {
            // no crossing is sure where `T` is nothing to its own rounding
            let t = ((d - big * fmath::cos(u)).abs() - noise).max(0.0);
            self.apart * self.small / (2.0 * t)
        };
        let mut least = across(u);
        let mut step = 1e-10;
        while step < 0.1 {
            let there = across(u - step).min(across(u + step));
            least = least.min((self.big + 2.0 * self.small) * step + there);
            step *= 1.5;
        }
        1.25 * least
    }

    /// The most [`Self::moved`] is from `u0` to `u1`: at the place there nearest to where the tori
    /// touch, `T = 0`, or come nearest to it. A span's ends do not tell it, for they can stand
    /// well to either side of that place.
    fn moved_over(&self, u0: f64, u1: f64) -> f64 {
        if self.apart == 0.0 {
            return 0.0;
        }
        let c = self.d / (self.beta * self.big);
        let at = if c < 1.0 {
            fmath::atan2((1.0 - c * c).sqrt(), c)
        } else {
            0.0
        };
        let (lo, hi) = (u0.min(u1), u0.max(u1));
        let most = |at: f64| self.moved(at.max(lo).min(hi));
        most(at).max(most(-at))
    }

    /// A bound on `|p''(u)|` over the span from `u0` to `u1` (module docs); infinite where it may
    /// turn back.
    fn curvature(&self, u0: f64, u1: f64) -> f64 {
        let (lo, hi) = (u0.min(u1), u0.max(u1));
        // both within a quarter turn of 0, where the cosine falls as `|u|` grows
        let most = lo.abs().max(hi.abs());
        let least = if lo <= 0.0 && hi >= 0.0 {
            0.0
        } else {
            lo.abs().min(hi.abs())
        };
        if most >= FRAC_PI_2 {
            return f64::INFINITY;
        }
        let w = 8.0 * f64::EPSILON;
        let (c0, c1) = (fmath::cos(most) - w, fmath::cos(least) + w);
        let sine = fmath::sin(most) + w;
        let (r, big, beta) = (self.small, self.big, self.beta);
        let (ta, tb) = (self.d - beta * big * c1, self.d - beta * big * c0);
        let t = ta.abs().max(tb.abs()) + w * (self.d + big);
        let p = beta * r * c0.max(0.0);
        let q = self.alpha * r;
        let under = (p * p + q * q) * (1.0 - w) - t * t;
        if under.is_nan() || under <= 0.0 {
            return f64::INFINITY;
        }
        let gv = under.sqrt();
        let rho = big + r;
        let v1 = beta * rho * sine / gv;
        let v2 = (beta * rho + 2.0 * beta * r * sine * v1 + t * v1 * v1) / gv;
        (r * v2 + r * v1 * v1 + 2.0 * r * v1 + rho) * (1.0 + 64.0 * f64::EPSILON)
    }
}

/// How far the points of the second torus stand at most from the mirror image of the first's, of
/// the numbers as stored: 0 only where they mirror each other exactly. Where the tori touch, any
/// difference at all can open the contact, and the way to the nearest crossing grows as its cube
/// root ([`Mirror::moved`]): `8e-16` between two origins, less than their difference rounds to,
/// leaves no crossing within `1e-5`. So nothing is read from a rounded difference.
///
/// `turn` times the second's `z` is to be the first's mirrored, and misses it by the length of the
/// axes' difference square to the centres' line and of their sum along it. A frame whose stored
/// axes are not square units leaves its torus by what [`skew`] tells.
fn stand_apart(tori: [&Torus; 2], axes: [&Axes<'_>; 2], turn: f64) -> f64 {
    let less = |x: f64, y: f64| Expansion::difference(x, y);
    let [a, b] = axes;
    let o = [less(b.o.x, a.o.x), less(b.o.y, a.o.y), less(b.o.z, a.o.z)];
    let to = b.z * turn;
    let [dx, dy, dz] = [less(a.z.x, to.x), less(a.z.y, to.y), less(a.z.z, to.z)];
    let [sx, sy, sz] = [less(a.z.x, -to.x), less(a.z.y, -to.y), less(a.z.z, -to.z)];
    let [ox, oy, oz] = &o;
    let missed = [
        dy.mul(oz).sub(&dz.mul(oy)),
        dz.mul(ox).sub(&dx.mul(oz)),
        dx.mul(oy).sub(&dy.mul(ox)),
        sx.mul(ox).add(&sy.mul(oy)).add(&sz.mul(oz)),
    ];
    let tilt = length(missed.iter().map(most)) / (b.o - a.o).length();
    let [big, small] = [Torus::major, Torus::minor].map(|of| tori.map(|t| of(t).mm()));
    let off = tilt + skew(tori[0].frame()) + skew(tori[1].frame());
    let sizes = most(&less(big[0], big[1])) + most(&less(small[0], small[1]));
    let apart = sizes + off * (big[0].max(big[1]) + small[0].max(small[1]));
    if apart == 0.0 {
        return 0.0;
    }
    // the rounding of these few sums of nonnegative terms, and the squares of what is a rounding
    up(apart * (1.0 + 1e-9))
}

/// The most the magnitude of an exact value is.
fn most(x: &Expansion) -> f64 {
    let x = x.enclosure();
    x.lo.abs().max(x.hi.abs())
}

/// The length of a vector of these parts.
fn length(parts: impl Iterator<Item = f64>) -> f64 {
    parts.fold(0.0, fmath::hypot)
}

/// How far, for each unit of its size, a torus in the frame `f` as stored stands from the torus
/// about the stored `z`; 0 only where the stored axes are exactly square units. With `G` the axes'
/// products less the unit matrix, the nearest square axes are `G / 2` off, over all three axes by
/// at most half `G`'s norm and `z` by half that of its own row.
fn skew(f: &Frame) -> f64 {
    let dot = |p: Vec3, q: Vec3, less: f64| {
        let by = |x: f64, y: f64| Expansion::of(x).mul(&Expansion::of(y));
        let sum = by(p.x, q.x).add(&by(p.y, q.y)).add(&by(p.z, q.z));
        most(&sum.sub(&Expansion::of(less)))
    };
    let (x, y, z) = (*f.x(), *f.y(), *f.z());
    let (xy, xz, yz) = (dot(x, y, 0.0), dot(x, z, 0.0), dot(y, z, 0.0));
    let (xx, yy, zz) = (dot(x, x, 1.0), dot(y, y, 1.0), dot(z, z, 1.0));
    let all = length([xx, yy, zz, xy, xy, xz, xz, yz, yz].into_iter());
    0.5 * (all + length([xz, yz, zz].into_iter()))
}

/// The least and the most of `cos(v - eta)` over `v`.
fn cosines([lo, hi]: Turn, eta: f64) -> [f64; 2] {
    let (lo, hi) = (lo - eta, hi - eta);
    let holds = |at: f64| ((lo - at) / TAU).ceil() * TAU + at <= hi;
    let (a, b) = (fmath::cos(lo), fmath::cos(hi));
    [
        if holds(PI) { -1.0 } else { a.min(b) },
        if holds(0.0) { 1.0 } else { a.max(b) },
    ]
}

/// Whether two angle ranges have no angle in common, whole turns aside.
fn apart(a: Turn, b: Turn) -> bool {
    let by = ((a[0] - b[1]) / TAU).ceil() * TAU;
    // the first copy of `b` that ends at `a`'s start or later
    b[0] + by > a[1] && b[1] + by - TAU < a[0]
}

/// `torus`'s tube angles over `e`, in STEP's radians.
fn tube_of(torus: &Torus, e: &Extent2d) -> Turn {
    let at = |v: f64| {
        let whole = v.floor();
        torus.to_step(Point2::new(0.0, v - whole)).y + whole * TAU
    };
    [at(e.y_min()), at(e.y_max())]
}

impl Walk for Mirror<'_> {
    fn at(&self, t: f64, way: Way) -> Pt {
        let eps = f64::EPSILON;
        let (su, cu) = fmath::sin_cos(t);
        let (big, small) = (self.big, self.small);
        let (p, q) = (self.beta * small * cu, self.alpha * small);
        let (off, h) = (self.d - self.beta * big * cu, fmath::hypot(p, q));
        let across = (h * h - off * off).max(0.0).sqrt();
        let v = fmath::atan2(q, p) + way.s * fmath::atan2(across, off);
        let (sv, cv) = fmath::sin_cos(v);
        let rho = big + small * cv;
        let point = self.a.o + (self.e * cu + self.f * su) * rho + self.a.z * (small * sv);
        // `T`'s and `H`'s rounding, over the rate `H sin psi` at which `v` answers them
        let turned = 16.0 * eps * (self.d + big + small) / across.max(f64::MIN_POSITIVE);
        let fe = up(small * turned.min(PI) + 16.0 * eps * self.size);
        let res = up(self.a.distance(&point).max(self.b.distance(&point)) + 64.0 * eps * self.size);
        Pt {
            t,
            way,
            w: v,
            p: point,
            st: self.a.steps(&point),
            sk: self.b.steps(&point),
            res,
            off,
            fe,
        }
    }

    fn way(&self, a: &Pt, _: &Pt) -> Way {
        a.way
    }

    fn uvs(&self, a: &Pt) -> [Point2; 2] {
        [
            self.a.torus.from_step(Point2::new(a.st[0], a.st[1])),
            self.b.torus.from_step(Point2::new(a.sk[0], a.sk[1])),
        ]
    }

    fn periods(&self) -> [[f64; 2]; 2] {
        [[1.0, 1.0], [1.0, 1.0]]
    }

    fn span(&self, a: &Pt, b: &Pt) -> Bounds {
        let (ua, ub) = (self.uvs(a), self.uvs(b));
        let on = zip3(
            ua,
            ub,
            zip2(self.periods(), self.d2, |q, d| (q, d)),
            |x, y, (q, [muu, muv, mvv])| {
                let (du, dv) = (wrap(y.x - x.x, q[0]).abs(), wrap(y.y - x.y, q[1]).abs());
                let bend = up(muu * du * du + 2.0 * muv * du * dv + mvv * dv * dv);
                up(0.125 * bend + a.res.max(b.res))
            },
        );
        let du = b.t - a.t;
        let bend = 0.125 * self.curvature(a.t, b.t) * du * du;
        let to = up(on[0].max(on[1]) + bend + a.fe.max(b.fe) + self.moved_over(a.t, b.t));
        Bounds { on, to, cross: to }
    }

    fn bar(&self) -> f64 {
        self.bar
    }

    // `B`'s normal is `A`'s mirrored, and the curve runs square to both and to `n`: their cross
    // product goes to nothing where the tori touch, the curve's direction does not.
    fn normals(&self, a: &Pt) -> [Vec3; 2] {
        let n = self.e * self.beta + self.a.z * self.alpha;
        [self.a.normal(&a.p), n]
    }

    fn base(&self) -> f64 {
        0.0
    }

    fn swapped(&self) -> bool {
        false
    }

    fn contact(&self, _: &[RunPt]) -> bool {
        false
    }
}

/// The pair and its families where it is this module's over the extents (module docs).
fn taken<'s>(
    a: &'s Surface,
    ae: &Extent2d,
    b: &'s Surface,
    be: &Extent2d,
    zone: f64,
    bar: f64,
) -> Option<(Mirror<'s>, Vec<f64>, f64)> {
    let pair = Mirror::of(a, b, bar)?;
    let own = tube_of(pair.a.torus, ae);
    let other = tube_of(pair.b.torus, be).map(|v| v * pair.turn);
    let tubes = [own, [other[0].min(other[1]), other[0].max(other[1])]];
    let (families, far) = pair.families(tubes)?;
    // the extents hold `psi` from `PSI` to where `T / H` is least: `1 / sin psi` at its most there
    let least = pair.ratio(1.0).abs().max(fmath::cos(PSI));
    let along = pair.off_plane(tubes) / (1.0 - least * least).sqrt();
    // NaN is not taken either; a fifth of the bar is left for the walk's spans
    if !(1.1 * along <= zone && 1.25 * pair.moved_over(-far, far) <= bar) {
        return None;
    }
    Some((pair, families, far))
}

/// Whether [`closed`] answers the pair over the extents, decided from the surfaces and the tube
/// angles alone.
pub(super) fn takes(
    a: &Surface,
    ae: &Extent2d,
    b: &Surface,
    be: &Extent2d,
    zone: f64,
    bar: f64,
) -> bool {
    taken(a, ae, b, be, zone, bar).is_some()
}

/// Where two ring tori that mirror each other meet within the extents (module docs); `None` for
/// any other pair, or where a span cannot meet `bar` (the general method answers then).
pub(super) fn closed(
    a: &Surface,
    ae: &Extent2d,
    b: &Surface,
    be: &Extent2d,
    zone: f64,
    bar: f64,
) -> Result<Option<Traced>, SsiError> {
    let Some((pair, families, far)) = taken(a, ae, b, be, zone, bar) else {
        return Ok(None);
    };
    // the walk's ends, outside the extents
    let mut ends = Vec::new();
    let mut cuts = Vec::new();
    for s in families {
        let way = Way { sigma: 1.0, s };
        let at = ends.len();
        ends.extend([pair.at(-far, way), pair.at(far, way)]);
        let seg = Seg {
            side: 1.0,
            way,
            d0: -far,
            d1: far,
        };
        cuts.push((vec![seg], Some([at, at + 1])));
    }
    traced(&pair, cuts, &ends, &[], [ae, be], [a, b])
}

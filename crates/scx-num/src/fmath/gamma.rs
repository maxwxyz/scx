// Written for solidcorex. Apache-2.0.
//! `ln_gamma`, the logarithm of the gamma function's magnitude.
//!
//! One series holds the middle: `ln Gamma(2 + z) = z B(z)` for `|z| <= 1/2`, which keeps its
//! relative accuracy at the zero at 2. `Gamma(x + 1) = x Gamma(x)` brings every other `x`
//! between -1/2 and 16 there, the factors as one or two logarithms; next to the zero at 1
//! that leaves `z B(z) - ln(1 + z)`, accurate there too. From 16 the Stirling series serves.
//! Below -1/2, among the poles and the zeros between them, the accurate phase does it all
//! (some hundred times slower).

use super::accurate;
use super::dd::{self, round_ball_or, round_or, round_scaled_or};
use super::log::{LN_1P_ERR, ln_1p_dd, ln_dd, ln_radius};
use super::tables::{HALF_LN_2PI_LESS_HALF, LN_GAMMA_2, LN_GAMMA_2_TAIL};
use crate::eft::two_sum;

/// From here `ln Gamma(x) > x (ln x - 1) > 2^1024`, which rounds to infinity.
const HUGE: f64 = 3.511119404027961e305; // 2^1015

/// From here the Stirling series.
const STIRLING: f64 = 16.0;

/// From here [`stirling`] works on `x 2^-DOWN`, as its product may overflow.
const LARGE: f64 = 8.452712498170644e270; // 2^900
const DOWN: i32 = 200;

/// Below this, `ln(1 + x)` is within `2^-109` of `x`.
const TINY: f64 = 5.551115123125783e-17; // 2^-54

/// The rounding tests' error radii (`docs/research/70-fmath-correct-rounding.md`), each at
/// least twice its bound: [`series`]'s `2^-70.5`, relative.
const SERIES_ERR: f64 = 1.6940658945086007e-21; // 2^-69
/// The double-double sums, and [`below_16`]'s product (up to 13 factors, each within
/// `2^-102`), against the size of the parts: `2^-97`.
const PARTS_ERR: f64 = 2.524354896707238e-29; // 2^-95
/// [`stirling`]'s: at 16, the worst, `ln x` within `2^-73.5` gives `2^-74.3` of the value, the
/// first term left out `2^-75.2` and the terms in doubles, within 9 units of `2^-53` of
/// `1/(360 x^3)`, `2^-75.1`; together `2^-73.2`.
const STIRLING_ERR: f64 = 2.117582368135751e-22; // 2^-72

/// `1/12` as a double-double.
const TWELFTH: (f64, f64) = (1.0 / 12.0, 4.625_929_269_271_485e-18);

/// `ln |Gamma(x)|`.
pub(super) fn ln_gamma(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    // The poles: zero, the negative integers (every double from -2^52 down) and -infinity.
    if x >= HUGE || (x <= 0.0 && x == x.floor()) {
        return f64::INFINITY;
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x >= STIRLING {
        return stirling(x);
    }
    if x > -0.5 {
        return below_16(x);
    }
    accurate::ln_gamma(x)
}

/// `B(z) = ln Gamma(2 + z) / z` for `|z| <= 1/2`, within `2^-70.5` of itself: the Taylor series,
/// its terms to `z^8` in double-double and to `z^33` in doubles. `B` rises from 0.2415 at
/// -1/2; against that the terms left out (`(zeta(n) - 1) / n |z|^(n-1)` from `n = 35`) are
/// below `2^-71.6`, and the doubles' roundings, `2 (n - 9) + 2` units of `2^-53` for the term in
/// `z^n`, below `2^-71.5`.
fn series(z: f64) -> (f64, f64) {
    let tail = LN_GAMMA_2_TAIL.iter().rev().fold(0.0, |s, b| b + z * s);
    LN_GAMMA_2
        .iter()
        .rev()
        .fold((tail, 0.0), |s, &b| dd::add(b, dd::mul(s, (z, 0.0))))
}

/// `ln |Gamma(x)|` for `-1/2 < x < 16` but 0, 1 and 2: `ln Gamma(2 + z)` and the logarithms of the
/// factors between, `z` exact in each case. The error is stated absolutely, from each
/// part's size, so what cancels between the parts is counted.
fn below_16(x: f64) -> f64 {
    let of = |z: f64| dd::mul(series(z), (z, 0.0));
    if (1.5..2.5).contains(&x) {
        let (h, l) = of(x - 2.0);
        return round_or(h, l, SERIES_ERR, || accurate::ln_gamma(x));
    }
    let (s, a, b, b_err);
    if x < 0.5 {
        // Gamma(x) = Gamma(2 + x) / (x (1 + x))
        s = of(x);
        a = neg(ln_dd(x.abs()));
        b = if x.abs() < TINY {
            (-x, 0.0)
        } else {
            neg(ln_1p_dd(x, 0.0))
        };
        b_err = LN_1P_ERR * b.0.abs();
    } else if x < 1.5 {
        // Gamma(x) = Gamma(1 + x) / x
        s = of(x - 1.0);
        a = neg(ln_dd(x));
        (b, b_err) = ((0.0, 0.0), 0.0);
    } else {
        // Gamma(x) = (x - 1) (x - 2) ... y Gamma(y), y in [1.5, 2.5)
        let mut y = x - 1.0;
        let mut product = (y, 0.0);
        while y >= 2.5 {
            y -= 1.0;
            product = dd::mul(product, (y, 0.0));
        }
        s = of(y - 2.0);
        a = ln_dd(product.0);
        // ln(p + q) = ln p + q/p, but for (q/p)^2 < 2^-104
        (b, b_err) = ((product.1 / product.0, 0.0), 0.0);
    }
    let (h, l) = dd::add(dd::add(s, a), b);
    let err = SERIES_ERR * s.0.abs()
        + ln_radius(a.0)
        + b_err
        + PARTS_ERR * (s.0.abs() + a.0.abs() + b.0.abs());
    round_ball_or(h, l, err, || accurate::ln_gamma(x))
}

fn neg((h, l): (f64, f64)) -> (f64, f64) {
    (-h, -l)
}

/// `ln Gamma(x)` for `16 <= x < 2^1015`:
/// `(x - 1/2) (ln x - 1) + (ln(2 pi) - 1)/2 + 1/(12 x) - 1/(360 x^3) + ...`, eight terms of the
/// series, the first of them in double-double. The first term left out, `43867/(244188 x^17)`,
/// bounds the rest.
fn stirling(x: f64) -> f64 {
    let u = dd::add(ln_dd(x), (-1.0, 0.0));
    let accurate = || accurate::ln_gamma(x);
    if x >= LARGE {
        // The other terms are below 2^-890 of this one.
        let (h, l) = dd::mul(u, (x * dd::pow2(-DOWN), 0.0));
        return round_scaled_or(h, l, STIRLING_ERR, DOWN, accurate);
    }
    let main = dd::mul(u, two_sum(x, -0.5));
    let w = dd::recip((x, 0.0));
    let t = w.0 * w.0;
    let rest = -1.0 / 360.0
        + t * (1.0 / 1260.0
            + t * (-1.0 / 1680.0
                + t * (1.0 / 1188.0
                    + t * (-691.0 / 360_360.0 + t * (1.0 / 156.0 + t * (-3617.0 / 122_400.0))))));
    let first = dd::mul(TWELFTH, w);
    let small = dd::add(HALF_LN_2PI_LESS_HALF, (first.0, first.1 + w.0 * t * rest));
    let (h, l) = dd::add(main, small);
    round_or(h, l, STIRLING_ERR, accurate)
}

#[cfg(test)]
mod tests {
    use super::super::big::Big;
    use super::super::fast_check::uniform;
    use super::*;
    use crate::hash::Rng;

    /// The largest `|dd / big - 1|` of `z B(z)` against 512 bits stays inside its bound.
    #[test]
    fn the_series_is_within_its_bound() {
        let mut rng = Rng::new(0x522);
        let mut most = f64::NEG_INFINITY;
        for i in 0..400 {
            let z = match i {
                0 => -0.5,
                1 => 0.5,
                _ => uniform(&mut rng, -0.5, 0.5),
            };
            // 2 + z, exactly
            let x = 2.0 + z;
            let z = x - 2.0;
            let (h, l) = dd::mul(series(z), (z, 0.0));
            let want = accurate::ln_gamma_big(x, 8);
            let got = Big::from_f64(h, 8).add(Big::from_f64(l, 8));
            let off = got.sub(want).div(want).to_f64().abs();
            most = most.max(crate::fmath::log2(off.max(1e-40)));
        }
        println!("ln Gamma(2 + z) 2^{most:.2}");
        assert!(most < -70.5, "{most}");
    }
}

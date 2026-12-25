// Written for solidcorex. Apache-2.0.
//! `ln_gamma`, the logarithm of the gamma function's magnitude.

use super::accurate;

/// From here `ln Gamma(x) > x (ln x - 1) > 2^1024`, which rounds to infinity.
const HUGE: f64 = 3.511119404027961e305; // 2^1015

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
    accurate::ln_gamma(x)
}

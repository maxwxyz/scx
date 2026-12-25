// Written for solidcorex. Apache-2.0.
//! `erfc`, the complementary error function `2/sqrt(pi) int_x^inf e^(-t^2) dt`.

use super::accurate;

/// Up to this magnitude `erfc x = 1 - 1.13 x + ...` rounds to 1: it lies above
/// `1 - 2^-54.8`, and 1's neighbours are `2^-53` below it and `2^-52` above.
const TINY: f64 = 2.7755575615628914e-17; // 2^-55

/// Below this, `erfc x = 2 - erfc |x|` rounds to 2: `erfc 6 < 2^-55`, and 2's neighbour
/// below is `2^-52` away.
const TWO: f64 = -6.0;

/// Above this, `erfc x < 2^-1080`, which rounds to 0.
const ZERO: f64 = 27.3;

/// `erfc x`.
pub(super) fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > ZERO {
        return 0.0;
    }
    if x < TWO {
        return 2.0;
    }
    if x.abs() <= TINY {
        return 1.0;
    }
    accurate::erfc(x)
}

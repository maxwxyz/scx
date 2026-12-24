// Written for solidcorex. Apache-2.0.
//! Directions as a place on a sixth of an eighth of the sphere (§10.3.4), after Michael
//! Deering, "Geometry Compression", SIGGRAPH 1995.
//!
//! A code holds, high bits first, three bits for the eighth, three for the sixth, and two
//! angles of `bits` bits each. The sixths and their numbers are the reference's Figure 154.
//!
//! The reference's two angle formulas have lost their exponents in print: "2n" is 2 to the
//! power `n`, and the "n" that θ' is taken from is that too, as in Deering's paper, so that
//! both angles run over whole steps of the same size. Which of the three high bits is which
//! axis, and which way round, **it does not say**: here the highest is x, then y, then z, and a
//! bit that is set is a minus sign, as in a number's own sign bit. No other program's file
//! confirms that. A mesh read with such normals is compared with its triangles.

use scx_num::fmath;

use super::error::{CodingError, Damage};

/// The most bits of one angle.
pub const MAX_BITS: u8 = 13;

/// The largest elevation in a sixth: that of the diagonal (1, 1, 1), whose sine is `1/√3`.
fn steepest() -> f64 {
    fmath::asin(1.0 / 3.0_f64.sqrt())
}

/// The direction, of unit length, of a code with angles of `bits` bits.
///
/// # Errors
///
/// [`Damage::Quantiser`] for more than [`MAX_BITS`] bits; [`Damage::Code`] for a code with more
/// bits than it can have, or that names a sixth past the sixth.
pub fn direction(code: u32, bits: u8) -> Result<[f64; 3], CodingError> {
    if bits > MAX_BITS {
        return Err(Damage::Quantiser.into());
    }
    let code = u64::from(code);
    let steps = 1_u64 << bits;
    let field = |shift: u8, size: u64| (code >> shift) % size;
    let (phi, theta) = (field(0, steps), field(bits, steps));
    let (sixth, eighth) = (field(2 * bits, 8), code >> (2 * bits + 3));
    if eighth > 7 {
        return Err(Damage::Code.into());
    }
    let angle = |k: u64| steepest() * k as f64 / steps as f64;
    let theta = fmath::asin(fmath::tan(angle(steps - theta)).min(1.0));
    let (sin_theta, cos_theta) = fmath::sin_cos(theta);
    let (sin_phi, cos_phi) = fmath::sin_cos(angle(phi));
    // In sixth 0 the x is the largest and the y the smallest.
    let (large, middle, small) = (cos_theta * cos_phi, sin_theta * cos_phi, sin_phi);
    let [x, y, z] = match sixth {
        0 => [large, small, middle],
        1 => [middle, small, large],
        2 => [small, middle, large],
        3 => [small, large, middle],
        4 => [middle, large, small],
        5 => [large, middle, small],
        _ => return Err(Damage::Code.into()),
    };
    let sign = |bit: u64, v: f64| if eighth & bit != 0 { -v } else { v };
    Ok([sign(4, x), sign(2, y), sign(1, z)])
}

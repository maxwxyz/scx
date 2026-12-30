// Written for solidcorex. Apache-2.0.
// Ported from solidcore `solidcore/crates/solidcore-kernel/src/surface/bspline_coincide/exact_rat.rs`
// (pin 22ba5d37ce, new at #4547), which has no upstream.
// Changes: the type is public here as [`Rational`] (the pin's `ExactRat`); each operation
// returns a typed [`Refusal`] where the pin returns `None` (the 16,384-bit cap, a zero
// divisor, a value that is not finite, a power of two past `i32`), never panics. The
// pin's `to_f64_upper_mag` is not moved (its boundary-curve user is not ported yet).
// Written here: `Refusal`, the names `try_*` (typed) and `checked_*` (the pin's `Option`) of
// the operations (the pin's `mul`, `div`, `add`, `sub`, `cmp_val`), and the tests beyond the
// pin's two.
//! [`Rational`]: exact rational numbers `(-1)^neg * (num / den) * 2^exp2` with a bounded
//! size, for exact algebraic certificates where expansions cannot go (a quotient).
//!
//! Every finite double converts without loss, extreme exponents included (`2^600` and
//! `2^-600` stay one limb, the power of two held apart in `exp2`). The numerator and
//! denominator are held odd and coprime, so two equal values are equal structurally. Any
//! intermediate past [`MAX_BITS`] refuses with [`Refusal::TooLarge`]: the run time is
//! bounded and a result is never wrong, only absent.

use core::cmp::Ordering;

/// The bound on a numerator's or a denominator's size, in bits (`512` limbs of `32`).
pub const MAX_BITS: usize = MAX_LIMBS * 32;

/// Maximum `u32` limbs per `BigUint` (`512 * 32 = 16,384` bits).
const MAX_LIMBS: usize = 512;

/// Why a [`Rational`] operation gave no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// An intermediate passed [`MAX_BITS`], or the power of two passed `i32`.
    TooLarge,
    /// A quotient by zero.
    DivideByZero,
    /// A double that is NaN or infinite.
    NotFinite,
}

impl core::fmt::Display for Refusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "exact rational past its size bound",
            Self::DivideByZero => "exact rational divided by zero",
            Self::NotFinite => "a double that is not finite has no exact rational",
        })
    }
}

impl std::error::Error for Refusal {}

/// Fallible preallocation: a capacity that cannot be had refuses, never aborts.
fn try_vec<T>(capacity: usize) -> Option<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(capacity).ok()?;
    Some(out)
}

/// Unsigned arbitrary-precision integer in little-endian base-`2^32` limbs (no trailing zero limb).
#[derive(Clone, Debug, PartialEq, Eq)]
struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    const fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    fn one() -> Self {
        Self { limbs: vec![1] }
    }

    fn from_u64(v: u64) -> Self {
        if v == 0 {
            return Self::zero();
        }
        let lo = (v & 0xffff_ffff) as u32;
        let hi = (v >> 32) as u32;
        if hi == 0 {
            Self { limbs: vec![lo] }
        } else {
            Self {
                limbs: vec![lo, hi],
            }
        }
    }

    fn from_u128(mut v: u128) -> Self {
        let mut limbs = Vec::new();
        while v != 0 {
            limbs.push((v & 0xffff_ffff) as u32);
            v >>= 32;
        }
        Self { limbs }
    }

    /// Stack-width value, lossless when there are at most four 32-bit limbs.
    fn as_u128(&self) -> Option<u128> {
        if self.limbs.len() > 4 {
            return None;
        }
        Some(
            self.limbs
                .iter()
                .rev()
                .fold(0, |v, &limb| (v << 32) | u128::from(limb)),
        )
    }

    fn trim(&mut self) {
        while self.limbs.last().is_some_and(|&w| w == 0) {
            self.limbs.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn is_one(&self) -> bool {
        self.limbs.as_slice() == [1]
    }

    fn bit_len(&self) -> usize {
        let Some(&top) = self.limbs.last() else {
            return 0;
        };
        (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize)
    }

    fn trailing_zeros(&self) -> usize {
        let mut total = 0usize;
        for &w in &self.limbs {
            if w == 0 {
                total += 32;
            } else {
                total += w.trailing_zeros() as usize;
                break;
            }
        }
        total
    }

    fn set_bit(&mut self, bit: usize) -> Option<()> {
        let word = bit / 32;
        let shift = bit % 32;
        if word >= MAX_LIMBS {
            return None;
        }
        if self.limbs.len() <= word {
            self.limbs.resize(word + 1, 0);
        }
        let slot = self.limbs.get_mut(word)?;
        *slot |= 1u32 << shift;
        Some(())
    }

    fn shl_bits(&self, bits: usize) -> Option<Self> {
        if self.is_zero() || bits == 0 {
            return Some(self.clone());
        }
        let word_shift = bits / 32;
        let bit_shift = bits % 32;
        let out_len = self
            .limbs
            .len()
            .checked_add(word_shift)?
            .checked_add(usize::from(bit_shift > 0))?;
        if out_len > MAX_LIMBS {
            return None;
        }
        let mut limbs = vec![0u32; out_len];
        if bit_shift == 0 {
            for (i, &w) in self.limbs.iter().enumerate() {
                *limbs.get_mut(i + word_shift)? = w;
            }
        } else {
            let mut carry = 0u32;
            let inv = 32 - bit_shift;
            for (i, &w) in self.limbs.iter().enumerate() {
                *limbs.get_mut(i + word_shift)? = (w << bit_shift) | carry;
                carry = w >> inv;
            }
            if carry != 0 {
                *limbs.get_mut(self.limbs.len() + word_shift)? = carry;
            }
        }
        let mut out = Self { limbs };
        out.trim();
        (out.limbs.len() <= MAX_LIMBS).then_some(out)
    }

    fn shr_bits(&self, bits: usize) -> Self {
        if self.is_zero() || bits == 0 {
            return self.clone();
        }
        let word_shift = bits / 32;
        let bit_shift = bits % 32;
        if word_shift >= self.limbs.len() {
            return Self::zero();
        }
        let rem = self.limbs.len() - word_shift;
        let mut limbs = vec![0u32; rem];
        if bit_shift == 0 {
            for (dst, &src) in limbs.iter_mut().zip(self.limbs.iter().skip(word_shift)) {
                *dst = src;
            }
        } else {
            let inv = 32 - bit_shift;
            for (i, dst) in limbs.iter_mut().enumerate() {
                let lo = self.limbs.get(i + word_shift).copied().unwrap_or(0);
                let hi = self.limbs.get(i + word_shift + 1).copied().unwrap_or(0);
                *dst = (lo >> bit_shift) | (hi << inv);
            }
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    fn cmp_val(&self, other: &Self) -> Ordering {
        match self.limbs.len().cmp(&other.limbs.len()) {
            Ordering::Equal => {
                for (&a, &b) in self.limbs.iter().rev().zip(other.limbs.iter().rev()) {
                    let ord = a.cmp(&b);
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                Ordering::Equal
            }
            ord => ord,
        }
    }

    fn add(&self, other: &Self) -> Option<Self> {
        let n = self.limbs.len().max(other.limbs.len());
        if n > MAX_LIMBS {
            return None;
        }
        let mut limbs = try_vec(n.checked_add(1)?)?;
        let mut carry = 0u64;
        for i in 0..n {
            let a = u64::from(self.limbs.get(i).copied().unwrap_or(0));
            let b = u64::from(other.limbs.get(i).copied().unwrap_or(0));
            let sum = a + b + carry;
            limbs.push((sum & 0xffff_ffff) as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            if limbs.len() >= MAX_LIMBS {
                return None;
            }
            limbs.push(carry as u32);
        }
        let mut out = Self { limbs };
        out.trim();
        Some(out)
    }

    /// Computes `self - other`; returns `None` if `self < other`.
    fn sub(&self, other: &Self) -> Option<Self> {
        if self.cmp_val(other) == Ordering::Less {
            return None;
        }
        let mut limbs = try_vec(self.limbs.len())?;
        let mut borrow = 0i64;
        for (i, &a) in self.limbs.iter().enumerate() {
            let b = i64::from(other.limbs.get(i).copied().unwrap_or(0));
            let mut diff = i64::from(a) - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            limbs.push(diff as u32);
        }
        if borrow != 0 {
            return None;
        }
        let mut out = Self { limbs };
        out.trim();
        Some(out)
    }

    fn mul(&self, other: &Self) -> Option<Self> {
        if self.is_zero() || other.is_zero() {
            return Some(Self::zero());
        }
        if self.is_one() {
            return Some(other.clone());
        }
        if other.is_one() {
            return Some(self.clone());
        }
        let out_len = self.limbs.len().checked_add(other.limbs.len())?;
        if out_len > MAX_LIMBS + 1 {
            return None;
        }
        let mut limbs = vec![0u32; out_len];
        for (i, &a) in self.limbs.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let a64 = u64::from(a);
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let slot = limbs.get_mut(i + j)?;
                let prod = a64 * u64::from(b) + u64::from(*slot) + carry;
                *slot = (prod & 0xffff_ffff) as u32;
                carry = prod >> 32;
            }
            let mut k = i + other.limbs.len();
            while carry != 0 {
                let slot = limbs.get_mut(k)?;
                let sum = u64::from(*slot) + carry;
                *slot = (sum & 0xffff_ffff) as u32;
                carry = sum >> 32;
                k += 1;
            }
        }
        let mut out = Self { limbs };
        out.trim();
        (out.limbs.len() <= MAX_LIMBS).then_some(out)
    }

    /// Exact integer division `self / divisor`; returns `None` if `divisor == 0` or remainder != 0.
    fn div_exact(&self, divisor: &Self) -> Option<Self> {
        if divisor.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        if divisor.is_one() {
            return Some(self.clone());
        }
        if let (Some(a), Some(b)) = (self.as_u128(), divisor.as_u128()) {
            return if a.checked_rem(b)? == 0 {
                Some(Self::from_u128(a.checked_div(b)?))
            } else {
                None
            };
        }
        let max_steps = self.bit_len() + 2;
        let mut rem = self.clone();
        let mut q = Self::zero();
        for _ in 0..max_steps {
            if rem.is_zero() {
                return Some(q);
            }
            if rem.cmp_val(divisor) == Ordering::Less {
                return None;
            }
            let mut shift = rem.bit_len().saturating_sub(divisor.bit_len());
            let mut cand = divisor.shl_bits(shift)?;
            if cand.cmp_val(&rem) == Ordering::Greater {
                shift = shift.checked_sub(1)?;
                cand = divisor.shl_bits(shift)?;
            }
            rem = rem.sub(&cand)?;
            q.set_bit(shift)?;
        }
        None
    }

    /// Binary GCD (Stein's algorithm) for two nonzero odd integers.
    fn gcd_odd(a: &Self, b: &Self) -> Option<Self> {
        if a.is_zero() || b.is_zero() {
            return None;
        }
        if a.is_one() || b.is_one() {
            return Some(Self::one());
        }
        // Euclid on values that fit a machine-wide integer uses exactly the same
        // integer operations, without allocating limb vectors at each Euclidean step.
        if let (Some(mut u), Some(mut v)) = (a.as_u128(), b.as_u128()) {
            while v != 0 {
                let rem = u.checked_rem(v)?;
                u = v;
                v = rem;
            }
            return Some(Self::from_u128(u));
        }
        let mut u = a.clone();
        let mut v = b.clone();
        let max_iters = 2 * (u.bit_len() + v.bit_len() + 2);
        for _ in 0..max_iters {
            match u.cmp_val(&v) {
                Ordering::Equal => return Some(u),
                Ordering::Greater => {
                    u = u.sub(&v)?;
                    let tz = u.trailing_zeros();
                    u = u.shr_bits(tz);
                    if u.is_one() {
                        return Some(u);
                    }
                }
                Ordering::Less => {
                    v = v.sub(&u)?;
                    let tz = v.trailing_zeros();
                    v = v.shr_bits(tz);
                    if v.is_one() {
                        return Some(v);
                    }
                }
            }
        }
        None
    }

    /// Approximate conversion to `f64` using the top 64 bits and shift exponent.
    #[allow(clippy::cast_precision_loss)]
    fn to_f64_with_shift(&self) -> (f64, i32) {
        let bits = self.bit_len();
        if bits == 0 {
            return (0.0, 0);
        }
        if bits <= 64 {
            let lo = u64::from(self.limbs.first().copied().unwrap_or(0));
            let hi = u64::from(self.limbs.get(1).copied().unwrap_or(0));
            return ((lo | (hi << 32)) as f64, 0);
        }
        let shift = bits - 64;
        let top = self.shr_bits(shift);
        let lo = u64::from(top.limbs.first().copied().unwrap_or(0));
        let hi = u64::from(top.limbs.get(1).copied().unwrap_or(0));
        ((lo | (hi << 32)) as f64, shift as i32)
    }
}

/// An exact rational `(-1)^neg * (num / den) * 2^exp2`, held canonical: zero is
/// `neg = false, num = 0, den = 1, exp2 = 0`; any other value has `num` and `den` odd,
/// positive and coprime. Equal values are therefore equal structurally (`==`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rational {
    neg: bool,
    num: BigUint,
    den: BigUint,
    exp2: i32,
}

/// The pin's `None` from a limb-level step, read as the size bound (the steps that are not
/// a size failure are guarded before they are reached).
fn big<T>(x: Option<T>) -> Result<T, Refusal> {
    x.ok_or(Refusal::TooLarge)
}

impl Rational {
    /// Zero.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            neg: false,
            num: BigUint::zero(),
            den: BigUint::one(),
            exp2: 0,
        }
    }

    /// One.
    #[must_use]
    pub fn one() -> Self {
        Self {
            neg: false,
            num: BigUint::one(),
            den: BigUint::one(),
            exp2: 0,
        }
    }

    /// The integer `v`.
    #[must_use]
    pub fn from_u128(v: u128) -> Self {
        if v == 0 {
            return Self::zero();
        }
        let tz = v.trailing_zeros();
        let odd = v >> tz;
        Self {
            neg: false,
            num: BigUint::from_u128(odd),
            den: BigUint::one(),
            exp2: tz as i32,
        }
    }

    /// `x` exactly, subnormals and extreme exponents included; [`Refusal::NotFinite`] for
    /// NaN or an infinity.
    pub fn from_f64(x: f64) -> Result<Self, Refusal> {
        if !x.is_finite() {
            return Err(Refusal::NotFinite);
        }
        let bits = x.to_bits();
        if bits.trailing_zeros() >= 63 {
            return Ok(Self::zero());
        }
        let neg = (bits >> 63) != 0;
        let biased = ((bits >> 52) & 0x7ff) as i32;
        let frac = bits & 0x000f_ffff_ffff_ffff;
        let (mut sig, mut exp2) = if biased == 0 {
            (frac, -1074_i32)
        } else {
            ((1u64 << 52) | frac, biased - 1075_i32)
        };
        let tz = sig.trailing_zeros();
        sig >>= tz;
        exp2 += tz as i32;
        Ok(Self {
            neg,
            num: BigUint::from_u64(sig),
            den: BigUint::one(),
            exp2,
        })
    }

    /// Whether this is zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// `-1`, `0` or `1`.
    #[must_use]
    pub fn signum(&self) -> i8 {
        if self.is_zero() {
            0
        } else if self.neg {
            -1
        } else {
            1
        }
    }

    /// `-self`.
    #[must_use]
    pub fn negated(&self) -> Self {
        if self.is_zero() {
            Self::zero()
        } else {
            Self {
                neg: !self.neg,
                num: self.num.clone(),
                den: self.den.clone(),
                exp2: self.exp2,
            }
        }
    }

    /// `|self|`.
    #[must_use]
    pub fn abs(&self) -> Self {
        if self.neg {
            self.negated()
        } else {
            self.clone()
        }
    }

    fn canonicalize(neg: bool, mut num: BigUint, mut den: BigUint, mut exp2: i32) -> Option<Self> {
        if den.is_zero() {
            return None;
        }
        if num.is_zero() {
            return Some(Self::zero());
        }
        let tz_n = num.trailing_zeros();
        if tz_n > 0 {
            num = num.shr_bits(tz_n);
            exp2 = exp2.checked_add(i32::try_from(tz_n).ok()?)?;
        }
        let tz_d = den.trailing_zeros();
        if tz_d > 0 {
            den = den.shr_bits(tz_d);
            exp2 = exp2.checked_sub(i32::try_from(tz_d).ok()?)?;
        }
        let g = BigUint::gcd_odd(&num, &den)?;
        if !g.is_one() {
            num = num.div_exact(&g)?;
            den = den.div_exact(&g)?;
        }
        Some(Self {
            neg,
            num,
            den,
            exp2,
        })
    }

    /// `self * other`, exactly.
    pub fn try_mul(&self, other: &Self) -> Result<Self, Refusal> {
        big(self.mul_opt(other))
    }

    fn mul_opt(&self, other: &Self) -> Option<Self> {
        if self.is_zero() || other.is_zero() {
            return Some(Self::zero());
        }
        let neg = self.neg ^ other.neg;
        let exp2 = self.exp2.checked_add(other.exp2)?;
        if self.num.is_one() && self.den.is_one() {
            return Some(Self {
                neg,
                num: other.num.clone(),
                den: other.den.clone(),
                exp2,
            });
        }
        if other.num.is_one() && other.den.is_one() {
            return Some(Self {
                neg,
                num: self.num.clone(),
                den: self.den.clone(),
                exp2,
            });
        }
        let g1 = BigUint::gcd_odd(&self.num, &other.den)?;
        let g2 = BigUint::gcd_odd(&other.num, &self.den)?;
        let n1 = if g1.is_one() {
            self.num.clone()
        } else {
            self.num.div_exact(&g1)?
        };
        let d2 = if g1.is_one() {
            other.den.clone()
        } else {
            other.den.div_exact(&g1)?
        };
        let n2 = if g2.is_one() {
            other.num.clone()
        } else {
            other.num.div_exact(&g2)?
        };
        let d1 = if g2.is_one() {
            self.den.clone()
        } else {
            self.den.div_exact(&g2)?
        };
        let num = n1.mul(&n2)?;
        let den = d1.mul(&d2)?;
        Some(Self {
            neg,
            num,
            den,
            exp2,
        })
    }

    /// `self / other`, exactly; [`Refusal::DivideByZero`] where `other` is zero.
    pub fn try_div(&self, other: &Self) -> Result<Self, Refusal> {
        if other.is_zero() {
            return Err(Refusal::DivideByZero);
        }
        if self.is_zero() {
            return Ok(Self::zero());
        }
        let recip = Self {
            neg: other.neg,
            num: other.den.clone(),
            den: other.num.clone(),
            exp2: big(other.exp2.checked_neg())?,
        };
        self.try_mul(&recip)
    }

    /// `self + other`, exactly.
    pub fn try_add(&self, other: &Self) -> Result<Self, Refusal> {
        big(self.add_opt(other))
    }

    fn add_opt(&self, other: &Self) -> Option<Self> {
        if self.is_zero() {
            return Some(other.clone());
        }
        if other.is_zero() {
            return Some(self.clone());
        }
        let min_exp = self.exp2.min(other.exp2);
        let shift_a = usize::try_from(i64::from(self.exp2) - i64::from(min_exp)).ok()?;
        let shift_b = usize::try_from(i64::from(other.exp2) - i64::from(min_exp)).ok()?;
        let g_den = BigUint::gcd_odd(&self.den, &other.den)?;
        let d1_red = if g_den.is_one() {
            self.den.clone()
        } else {
            self.den.div_exact(&g_den)?
        };
        let d2_red = if g_den.is_one() {
            other.den.clone()
        } else {
            other.den.div_exact(&g_den)?
        };
        let t1 = self.num.mul(&d2_red)?.shl_bits(shift_a)?;
        let t2 = other.num.mul(&d1_red)?.shl_bits(shift_b)?;
        let common_den = self.den.mul(&d2_red)?;
        let (neg, sum) = if self.neg == other.neg {
            (self.neg, t1.add(&t2)?)
        } else {
            match t1.cmp_val(&t2) {
                Ordering::Equal => return Some(Self::zero()),
                Ordering::Greater => (self.neg, t1.sub(&t2)?),
                Ordering::Less => (other.neg, t2.sub(&t1)?),
            }
        };
        Self::canonicalize(neg, sum, common_den, min_exp)
    }

    /// `self - other`, exactly.
    pub fn try_sub(&self, other: &Self) -> Result<Self, Refusal> {
        self.try_add(&other.negated())
    }

    /// The exact order of two rationals (the pin's `cmp_val`).
    pub fn try_cmp(&self, other: &Self) -> Result<Ordering, Refusal> {
        big(self.cmp_opt(other))
    }

    fn cmp_opt(&self, other: &Self) -> Option<Ordering> {
        match self.signum().cmp(&other.signum()) {
            Ordering::Equal => {}
            ord => return Some(ord),
        }
        if self.is_zero() {
            return Some(Ordering::Equal);
        }
        let lhs = self.num.mul(&other.den)?;
        let rhs = other.num.mul(&self.den)?;
        let lhs_top = i64::try_from(lhs.bit_len()).ok()? + i64::from(self.exp2);
        let rhs_top = i64::try_from(rhs.bit_len()).ok()? + i64::from(other.exp2);
        let mag_ord = match lhs_top.cmp(&rhs_top) {
            Ordering::Equal => {
                let min_exp = self.exp2.min(other.exp2);
                let sa = usize::try_from(i64::from(self.exp2) - i64::from(min_exp)).ok()?;
                let sb = usize::try_from(i64::from(other.exp2) - i64::from(min_exp)).ok()?;
                lhs.shl_bits(sa)?.cmp_val(&rhs.shl_bits(sb)?)
            }
            ord => ord,
        };
        Some(if self.neg { mag_ord.reverse() } else { mag_ord })
    }

    /// [`Self::try_add`], the refusal dropped.
    #[must_use]
    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        self.add_opt(other)
    }

    /// [`Self::try_sub`], the refusal dropped.
    #[must_use]
    pub fn checked_sub(&self, other: &Self) -> Option<Self> {
        self.add_opt(&other.negated())
    }

    /// [`Self::try_mul`], the refusal dropped.
    #[must_use]
    pub fn checked_mul(&self, other: &Self) -> Option<Self> {
        self.mul_opt(other)
    }

    /// [`Self::try_div`], the refusal dropped.
    #[must_use]
    pub fn checked_div(&self, other: &Self) -> Option<Self> {
        self.try_div(other).ok()
    }

    /// [`Self::try_cmp`], the refusal dropped.
    #[must_use]
    pub fn checked_cmp(&self, other: &Self) -> Option<Ordering> {
        self.cmp_opt(other)
    }

    /// A double near this value (top 64 bits of each part, then one division): for
    /// reporting and for candidates only, never inside an exact decision.
    #[must_use]
    pub fn to_f64_approx(&self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        let (nf, ns) = self.num.to_f64_with_shift();
        let (df, ds) = self.den.to_f64_with_shift();
        let ratio = nf / df;
        let total_exp = i64::from(self.exp2) + i64::from(ns) - i64::from(ds);
        let scaled = scale_by_pow2(ratio, total_exp);
        if self.neg { -scaled } else { scaled }
    }
}

/// `x 2^exp` in `f64` without `ldexp` (the same on every target): exact unless the result
/// overflows or falls below the normal range (it is then the rounded steps' product).
#[must_use]
pub fn scale_by_pow2(mut x: f64, mut exp: i64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    while exp > 1023 {
        x *= f64::from_bits(0x7fe0_0000_0000_0000); // 2^1023
        exp -= 1023;
        if !x.is_finite() {
            return x;
        }
    }
    while exp < -1022 {
        x *= f64::from_bits(0x0010_0000_0000_0000); // 2^-1022
        exp += 1022;
        if x == 0.0 {
            return x;
        }
    }
    let factor = f64::from_bits(((exp + 1023) as u64) << 52);
    x * factor
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `2^e`, exactly (a normal double).
    fn pow2(e: i64) -> f64 {
        f64::from_bits(((e + 1023) as u64) << 52)
    }

    // The pin's `exact_rat_handles_extreme_gauges_and_tiny_shifts`.
    #[test]
    fn extreme_gauges_and_tiny_shifts_stay_exact() -> Result<(), Refusal> {
        let big = Rational::from_f64(pow2(600))?;
        let small = Rational::from_f64(pow2(-600))?;
        assert_eq!(big.try_mul(&small)?, Rational::one());
        assert!(big.try_sub(&big)?.is_zero());

        let a = Rational::from_f64(1000.0)?;
        let shift = pow2(-38);
        let b = Rational::from_f64(1000.0 + shift)?;
        let diff = b.try_sub(&a)?;
        assert!(!diff.is_zero());
        assert_eq!(diff, Rational::from_f64(shift)?);
        Ok(())
    }

    // The pin's `exact_rat_matches_i128_arithmetic`.
    #[test]
    fn field_laws_and_order_match_the_doubles() -> Result<(), Refusal> {
        let vals = [
            0.0,
            1.0,
            -1.0,
            0.5,
            -0.375,
            16384.0,
            1e-10,
            1e10,
            0.3,
            1.0 / 3.0,
        ];
        for &a in &vals {
            let ra = Rational::from_f64(a)?;
            assert!((ra.to_f64_approx() - a).abs() <= 1e-15 * a.abs().max(1.0));
            for &b in &vals {
                let rb = Rational::from_f64(b)?;
                let sum = ra.try_add(&rb)?;
                assert_eq!(sum.try_sub(&rb)?, ra);
                assert_eq!(ra.try_add(&rb)?, rb.try_add(&ra)?);
                assert_eq!(ra.try_mul(&rb)?, rb.try_mul(&ra)?);
                if !rb.is_zero() {
                    assert_eq!(ra.try_mul(&rb)?.try_div(&rb)?, ra);
                }
                assert_eq!(ra.try_cmp(&rb)?, a.total_cmp(&b));
            }
        }
        Ok(())
    }

    #[test]
    fn thirds_are_exact_and_canonical() -> Result<(), Refusal> {
        let three = Rational::from_u128(3);
        let third = Rational::one().try_div(&three)?;
        let sum = third.try_add(&third)?.try_add(&third)?;
        assert_eq!(sum, Rational::one());
        assert_eq!(
            Rational::from_u128(2).try_div(&Rational::from_u128(6))?,
            third
        );
        Ok(())
    }

    #[test]
    fn refusals_are_typed_never_panics() -> Result<(), Refusal> {
        assert_eq!(Rational::from_f64(f64::NAN), Err(Refusal::NotFinite));
        assert_eq!(Rational::from_f64(f64::INFINITY), Err(Refusal::NotFinite));
        assert_eq!(
            Rational::one().try_div(&Rational::zero()),
            Err(Refusal::DivideByZero)
        );
        // An odd numerator squared past the size bound.
        let mut x = Rational::from_u128(u128::MAX);
        let mut refused = None;
        for _ in 0..16 {
            match x.try_mul(&x) {
                Ok(y) => x = y,
                Err(e) => {
                    refused = Some(e);
                    break;
                }
            }
        }
        assert_eq!(refused, Some(Refusal::TooLarge));
        // Powers of two alone never grow a limb, but past `i32` they refuse.
        let tiny = Rational::from_f64(f64::from_bits(1))?;
        let mut p = tiny.clone();
        let mut refused = None;
        for _ in 0..40 {
            match p.try_mul(&p) {
                Ok(y) => p = y,
                Err(e) => {
                    refused = Some(e);
                    break;
                }
            }
        }
        assert_eq!(refused, Some(Refusal::TooLarge));
        Ok(())
    }
}

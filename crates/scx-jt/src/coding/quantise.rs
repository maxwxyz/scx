// Written for solidcorex. Apache-2.0.
//! Numbers held as whole steps of a range (§10.2.12, §10.3.1), and colours made of them
//! (§10.2.11).

use super::error::{CodingError, Damage};
use super::input::Input;

/// A range cut into even steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantiser {
    /// The range's least number.
    pub min: f32,
    /// Its greatest.
    pub max: f32,
    /// The bits of a code; 0 where the numbers are held as they are.
    pub bits: u8,
}

impl Quantiser {
    /// Read a range and its number of bits.
    ///
    /// # Errors
    ///
    /// [`Damage::Quantiser`] for more than 32 bits, or a range that is not one where there are
    /// codes in it.
    pub fn read(input: &mut Input<'_>) -> Result<Self, CodingError> {
        let q = Self {
            min: input.f32()?,
            max: input.f32()?,
            bits: input.u8()?,
        };
        let range = q.min.is_finite() && q.max.is_finite() && q.min <= q.max;
        if q.bits > 32 || (q.bits > 0 && !range) {
            return Err(Damage::Quantiser.into());
        }
        Ok(q)
    }

    /// The greatest code.
    const fn last(self) -> u32 {
        match self.bits {
            0 => 0,
            bits @ 1..32 => (1 << bits) - 1,
            _ => u32::MAX,
        }
    }

    /// The step's size: a number and the one its code gives differ by half of it at the most.
    #[must_use]
    pub fn step(self) -> f64 {
        if self.bits == 0 {
            return 0.0;
        }
        (f64::from(self.max) - f64::from(self.min)) / f64::from(self.last())
    }

    /// The number a code stands for.
    ///
    /// # Errors
    ///
    /// [`Damage::Code`] for a code past the range.
    pub fn value(self, code: u32) -> Result<f64, CodingError> {
        if code > self.last() {
            return Err(Damage::Code.into());
        }
        if code == self.last() && code > 0 {
            // The end itself, not the end within a rounding.
            return Ok(f64::from(self.max));
        }
        Ok(f64::from(self.min) + f64::from(code) * self.step())
    }
}

/// How colours are cut into codes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourQuantiser {
    /// Red, green, blue and alpha.
    Rgba([Quantiser; 4]),
    /// Hue from 0 to 6, saturation, value and alpha from 0 to 1.
    Hsva([Quantiser; 4]),
}

impl ColourQuantiser {
    /// Read a colour's ranges.
    ///
    /// # Errors
    ///
    /// [`Damage::Quantiser`] for a flag that is neither 0 nor 1, a range that is not one, or
    /// fields of more than 32 bits together.
    pub fn read(input: &mut Input<'_>) -> Result<Self, CodingError> {
        let fault = || CodingError::from(Damage::Quantiser);
        let hsv = match input.u8()? {
            0 => false,
            1 => true,
            _ => return Err(fault()),
        };
        let mut all = [Quantiser {
            min: 0.0,
            max: 1.0,
            bits: 0,
        }; 4];
        for (i, q) in all.iter_mut().enumerate() {
            if hsv {
                q.max = if i == 0 { 6.0 } else { 1.0 };
                q.bits = input.u8()?;
            } else {
                *q = Quantiser::read(input)?;
            }
        }
        if all.iter().map(|q| u32::from(q.bits)).sum::<u32>() > 32 {
            return Err(fault());
        }
        Ok(if hsv {
            Self::Hsva(all)
        } else {
            Self::Rgba(all)
        })
    }

    /// The red, green, blue and alpha of a code, whose lowest bits are the alpha's.
    ///
    /// # Errors
    ///
    /// [`Damage::Code`] for a code with bits past its fields.
    pub fn value(self, code: u32) -> Result<[f64; 4], CodingError> {
        let (Self::Rgba(all) | Self::Hsva(all)) = self;
        let mut rest = u64::from(code);
        let mut out = [0.0; 4];
        for (v, q) in out.iter_mut().zip(all).rev() {
            *v = q.value((rest & u64::from(q.last())) as u32)?;
            rest >>= q.bits;
        }
        if rest != 0 {
            return Err(Damage::Code.into());
        }
        Ok(match self {
            Self::Rgba(_) => out,
            Self::Hsva(_) => rgba_of_hsva(out),
        })
    }
}

/// Red, green, blue and alpha of a hue from 0 to 6, a saturation, a value and an alpha.
#[must_use]
pub fn rgba_of_hsva([h, s, v, alpha]: [f64; 4]) -> [f64; 4] {
    let h = if h >= 6.0 { 0.0 } else { h.max(0.0) };
    let sector = h.floor();
    let f = h - sector;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let [r, g, b] = match sector as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    };
    [r, g, b, alpha]
}

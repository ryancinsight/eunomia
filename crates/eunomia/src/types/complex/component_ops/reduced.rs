//! Direct destination rounding for the reduced storage formats, with the
//! widened binary32 fallback for nonfinite and zero divisors.

use crate::F32;

use super::super::Complex;
use super::smith::quotient_or_naive;

/// The product of two shipped reduced significands is exact in binary64,
/// and its exponent cannot overflow or underflow that carrier. `TwoSum`
/// certifies exact addition of the products. A destination midpoint or a
/// non-normal destination result is delegated to the exact integer kernel:
/// rounding the binary64 quotient via f32 cannot cross a reduced midpoint
/// without landing on that representable midpoint.
#[inline]
pub(super) fn reduced_fast<T: Copy, const E: u32, const M: u32>(
    num: Complex<T>,
    den: Complex<T>,
    widen: impl Fn(T) -> f32,
    narrow: impl Fn(f32) -> T,
) -> Option<Complex<T>> {
    let [a, b, c, d] = [num.re, num.im, den.re, den.im].map(|x| f64::from(widen(x)));
    if ![a, b, c, d].iter().all(|x| x.is_finite()) {
        return None;
    }
    let exact_add = |x: f64, y: f64| {
        let sum = x + y;
        let part = sum - x;
        let error = (x - (sum - part)) + (y - part);
        (error == 0.0).then_some(sum)
    };
    let denominator = exact_add(c * c, d * d)?;
    if denominator == 0.0 {
        return None;
    }
    let re = exact_add(a * c, b * d)?;
    let im = exact_add(b * c, -(a * d))?;
    let finish = |numerator: f64| {
        let quotient = F32::from_float(numerator / denominator).0;
        let bits = quotient.to_bits();
        let exponent = (bits >> 23) & 0xff;
        let bias = (1_u32 << (E - 1)) - 1;
        let drop = 23 - M;
        let midpoint = 1_u32 << (drop - 1);
        let mask = (1_u32 << drop) - 1;
        if exponent < 128 - bias || exponent > 127 + bias || bits & mask == midpoint {
            None
        } else {
            Some(narrow(quotient))
        }
    };
    Some(Complex::new(finish(re)?, finish(im)?))
}

/// Historical widened fallback for reduced-format nonfinite and zero divisors.
#[inline]
pub(super) fn narrow_quotient<T: Copy>(
    num: Complex<T>,
    den: Complex<T>,
    widen: impl Fn(T) -> f32,
    narrow: impl Fn(f32) -> T,
) -> Complex<T> {
    let widened = |z: Complex<T>| Complex::new(widen(z.re), widen(z.im));
    let quotient = quotient_or_naive(widened(num), widened(den), libm::ilogbf, libm::scalbnf);
    Complex::new(narrow(quotient.re), narrow(quotient.im))
}

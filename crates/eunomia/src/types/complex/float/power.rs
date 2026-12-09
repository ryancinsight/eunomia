//! Range-carrying exponentiation when an ordinary complex product overflows.

use core::ops::Neg;

use crate::{traits::private::ComplexComponent, Complex, FloatElement};

#[inline]
pub(super) fn powi<T: FloatElement + Neg<Output = T>>(base: Complex<T>, n: i32) -> Complex<T> {
    if n == 0 {
        return Complex::ONE;
    }
    let exponent = n.unsigned_abs();
    // Reciprocate first: forming the positive power and dividing afterward
    // cannot recover once the power overflows (e.g. `(2 + 0i)^-1024` is a
    // nonzero subnormal), while the reciprocal-first order keeps the
    // logarithmic work and the exact integer semantics of the squaring.
    let base = if n < 0 {
        Complex::<T>::ONE / base
    } else {
        base
    };
    let mut range_loss = false;
    // A final overflow can be legitimate. Replay only when the rounded
    // product leaves the format's range and is used by another multiply.
    let (result, _) = positive_power(
        (base, false),
        exponent,
        |(left, left_loss), (right, right_loss)| {
            range_loss |= left_loss || right_loss;
            let product = left * right;
            let product_loss = !product.is_finite()
                || (T::INFINITY.is_finite()
                    && (product.re.abs() == T::MAX_VALUE || product.im.abs() == T::MAX_VALUE));
            (product, product_loss)
        },
    );
    if range_loss && base.is_finite() {
        carried_power(base, exponent)
    } else {
        result
    }
}

/// Exponentiation by squaring for a nonzero exponent. Start with the first
/// selected square to avoid multiplying by a complex identity with zero lanes.
#[inline]
fn positive_power<T: Copy>(
    mut square: T,
    mut exponent: u32,
    mut multiply: impl FnMut(T, T) -> T,
) -> T {
    debug_assert!(exponent != 0);
    for _ in 0..exponent.trailing_zeros() {
        square = multiply(square, square);
    }
    exponent >>= exponent.trailing_zeros();
    let mut result = square;
    while exponent > 1 {
        exponent >>= 1;
        square = multiply(square, square);
        if exponent & 1 != 0 {
            result = multiply(result, square);
        }
    }
    result
}

/// A finite binary64 significand with an independent exponent. Carry these per
/// component, since even a shared binary64 scale could flush a tiny transverse
/// component to zero when the two inputs are thousands of exponents apart.
#[derive(Clone, Copy)]
struct Carried {
    significand: f64,
    exponent: i64,
}

impl Carried {
    #[inline]
    fn normalize(significand: f64, exponent: i64) -> Self {
        let adjustment = significand.binary_exponent().unwrap_or(0);
        Self {
            significand: libm::scalbn(significand, -adjustment),
            exponent: exponent + i64::from(adjustment),
        }
    }

    #[inline]
    fn finish<T: FloatElement>(self) -> T {
        let exponent = self
            .exponent
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        T::from_f64(libm::scalbn(self.significand, exponent))
    }

    #[inline]
    fn sum_products<const SUBTRACT: bool>(a: Self, b: Self, c: Self, d: Self) -> Self {
        let first_exponent = a.exponent + b.exponent;
        let second_exponent = c.exponent + d.exponent;
        let exponent = if a.significand == 0.0 || b.significand == 0.0 {
            second_exponent
        } else if c.significand == 0.0 || d.significand == 0.0 {
            first_exponent
        } else {
            first_exponent.max(second_exponent)
        };
        // Each exact product has at most 106 bits. Beyond a gap of 128,
        // retaining a tiny term with its sign is enough to resolve an exact
        // midpoint, and the term cannot cancel the dominant product.
        let align =
            |value, source: i64| libm::scalbn(value, (source - exponent).clamp(-128, 0) as i32);
        let sum = f64::component_fmadd::<SUBTRACT>(
            [
                align(a.significand, first_exponent),
                align(c.significand, second_exponent),
            ],
            [b.significand, d.significand],
            -0.0,
        );
        Self::normalize(sum, exponent)
    }
}

#[cold]
fn carried_power<T: FloatElement>(base: Complex<T>, exponent: u32) -> Complex<T> {
    let base = Complex::new(
        Carried::normalize(base.re.to_f64(), 0),
        Carried::normalize(base.im.to_f64(), 0),
    );
    let product = positive_power(base, exponent, |a, b| {
        Complex::new(
            Carried::sum_products::<true>(a.re, b.re, a.im, b.im),
            Carried::sum_products::<false>(a.re, b.im, a.im, b.re),
        )
    });
    Complex::new(product.re.finish(), product.im.finish())
}

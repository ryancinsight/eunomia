//! Range-safe kernels for the component types owned by the scalar provider.

use core::{
    any::Any,
    ops::{Add, Mul, Neg, Sub},
};

use crate::{
    impls::complex_integer, Bf16, Bf4, Bf8, FloatElement, NumericElement, RealElement, F16, F32,
    F4, F64, F8, I16, I32, I8,
};

use crate::convert::{Finite, Ieee};
use crate::ops::{finite_complex_quotient, fused_limbs};

use super::{ops::scalar_product, Complex};

/// Safe dispatch for the generic operators. Each type check is a constant
/// comparison after monomorphization. Unknown components keep scalar arithmetic.
///
/// The upcasts to `&dyn Any` use coercion sites rather than `as`: the cast
/// gate counts every `as`, and an unsized coercion expresses the same
/// erasable conversion with no rounding or wrapping semantics to audit.
#[inline(always)]
fn for_component<T: Any + Clone, C: Any + Copy>(
    left: &Complex<T>,
    right: &Complex<T>,
    op: impl FnOnce(Complex<C>, Complex<C>) -> Complex<C>,
) -> Option<Complex<T>> {
    let left_any: &dyn Any = left;
    let right_any: &dyn Any = right;
    let left = *left_any.downcast_ref::<Complex<C>>()?;
    let right = *right_any.downcast_ref::<Complex<C>>()?;
    let result = op(left, right);
    let result_any: &dyn Any = &result;
    result_any.downcast_ref::<Complex<T>>().cloned()
}

#[inline]
fn exact_product<T: FloatElement + Neg<Output = T>>(a: Complex<T>, b: Complex<T>) -> Complex<T> {
    // Adding negative zero preserves the sign of an exact sum of two
    // negative-zero products without changing any nonzero result.
    let negative_zero = T::from_f32(-0.0);
    a.scalar_fmadd(b, Complex::new(negative_zero, negative_zero))
}

#[inline]
fn signed_product<T: NumericElement>(left: Complex<T>, right: Complex<T>) -> Complex<T> {
    complex_integer::checked_mul(left, right).unwrap_or_else(|| scalar_product(left, right))
}

#[inline]
fn unsigned_product<T>(left: Complex<T>, right: Complex<T>) -> Complex<T>
where
    T: Copy + TryInto<u128> + TryFrom<u128> + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    complex_integer::checked_mul_unsigned(left, right)
        .unwrap_or_else(|| scalar_product(left, right))
}

#[inline]
pub(super) fn product<T: Any + Clone>(left: &Complex<T>, right: &Complex<T>) -> Option<Complex<T>> {
    for_component(left, right, exact_product::<f32>)
        .or_else(|| for_component(left, right, exact_product::<f64>))
        .or_else(|| for_component(left, right, exact_product::<F32>))
        .or_else(|| for_component(left, right, exact_product::<F64>))
        .or_else(|| for_component(left, right, exact_product::<F16>))
        .or_else(|| for_component(left, right, exact_product::<Bf16>))
        .or_else(|| for_component(left, right, exact_product::<Bf8>))
        .or_else(|| for_component(left, right, exact_product::<F8>))
        .or_else(|| for_component(left, right, exact_product::<Bf4>))
        .or_else(|| for_component(left, right, exact_product::<F4>))
        .or_else(|| for_component(left, right, signed_product::<i8>))
        .or_else(|| for_component(left, right, signed_product::<i16>))
        .or_else(|| for_component(left, right, signed_product::<i32>))
        .or_else(|| for_component(left, right, signed_product::<i64>))
        .or_else(|| for_component(left, right, signed_product::<isize>))
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::checked_mul_i128(a, b).unwrap_or_else(|| scalar_product(a, b))
            })
        })
        .or_else(|| for_component(left, right, unsigned_product::<u8>))
        .or_else(|| for_component(left, right, unsigned_product::<u16>))
        .or_else(|| for_component(left, right, unsigned_product::<u32>))
        .or_else(|| for_component(left, right, unsigned_product::<u64>))
        .or_else(|| for_component(left, right, unsigned_product::<u128>))
        .or_else(|| for_component(left, right, unsigned_product::<usize>))
}

/// Reduced formats round directly to their own encoding; nonfinite and
/// zero-divisor operands retain the historical widened fallback.
macro_rules! reduced_quotient {
    ($num:expr, $den:expr, $ty:ident, $policy:ty, $e:literal, $m:literal) => {{
        let (num, den) = ($num, $den);
        reduced_fast::<$ty, $e, $m>(num, den, $ty::to_f32, $ty::from_f32).unwrap_or_else(|| {
            finite_complex_quotient::<$policy, $e, $m, { fused_limbs($e, $m) + 1 }, _>([
                num.re.0, num.im.0, den.re.0, den.im.0,
            ])
            .map_or_else(
                || narrow_quotient(num, den, $ty::to_f32, $ty::from_f32),
                |[re, im]| Complex::new($ty(re), $ty(im)),
            )
        })
    }};
}

/// Shared component-preserving quotient dispatch. The native ordinary-range
/// path uses bounded cross products; mixed scales and cancellation use exact cross products
/// and a remainder-aware final rounding. Reduced formats round directly.
#[inline]
pub(super) fn float_quotient<T: Any + Clone>(
    left: &Complex<T>,
    right: &Complex<T>,
) -> Option<Complex<T>> {
    for_component(left, right, quotient32)
        .or_else(|| for_component(left, right, quotient64))
        .or_else(|| {
            for_component(left, right, |num: Complex<F32>, den: Complex<F32>| {
                let q = quotient32(
                    Complex::new(num.re.0, num.im.0),
                    Complex::new(den.re.0, den.im.0),
                );
                Complex::new(F32(q.re), F32(q.im))
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F64>, den: Complex<F64>| {
                let q = quotient64(
                    Complex::new(num.re.0, num.im.0),
                    Complex::new(den.re.0, den.im.0),
                );
                Complex::new(F64(q.re), F64(q.im))
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F16>, den: Complex<F16>| {
                reduced_quotient!(num, den, F16, Ieee, 5, 10)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf16>, den: Complex<Bf16>| {
                reduced_quotient!(num, den, Bf16, Ieee, 8, 7)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf8>, den: Complex<Bf8>| {
                reduced_quotient!(num, den, Bf8, Ieee, 5, 2)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F8>, den: Complex<F8>| {
                reduced_quotient!(num, den, F8, Finite, 4, 3)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf4>, den: Complex<Bf4>| {
                reduced_quotient!(num, den, Bf4, Finite, 2, 1)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F4>, den: Complex<F4>| {
                reduced_quotient!(num, den, F4, Finite, 3, 0)
            })
        })
}

/// Conservative native fast-path domain. Bounds ensure that even the
/// smallest nonzero cross product remains normal. The cancellation check
/// sends nearly cancelling product pairs to the exact accumulator.
#[inline]
fn ordinary<T: NumericElement + Neg<Output = T>>(
    num: Complex<T>,
    den: Complex<T>,
    minimum: T,
    maximum: T,
    threshold: T,
) -> Option<Complex<T>> {
    let components = [num.re, num.im, den.re, den.im];
    if !components.iter().all(|x| {
        let magnitude = x.abs();
        magnitude == T::ZERO || (magnitude >= minimum && magnitude <= maximum)
    }) {
        return None;
    }
    let real = (num.re * den.re, num.im * den.im);
    let imag = (num.im * den.re, -(num.re * den.im));
    let real_sum = real.0 + real.1;
    let imag_sum = imag.0 + imag.1;
    let cancellation = |(x, y): (T, T), sum: T| {
        x != T::ZERO && y != T::ZERO && sum.abs() <= (x.abs() + y.abs()) * threshold
    };
    let denominator = den.re * den.re + den.im * den.im;
    if denominator == T::ZERO || cancellation(real, real_sum) || cancellation(imag, imag_sum) {
        return None;
    }
    Some(Complex::new(real_sum / denominator, imag_sum / denominator))
}

#[inline]
fn quotient32(num: Complex<f32>, den: Complex<f32>) -> Complex<f32> {
    if let Some(q) = ordinary(num, den, 1e-6, 1e6, 1e-3) {
        return q;
    }
    if let Some(q) = axis_quotient(num, den) {
        return q;
    }
    if let Some([re, im]) = finite_complex_quotient::<Ieee, 8, 23, { fused_limbs(8, 23) + 1 }, _>([
        num.re.to_bits(),
        num.im.to_bits(),
        den.re.to_bits(),
        den.im.to_bits(),
    ]) {
        return Complex::new(f32::from_bits(re), f32::from_bits(im));
    }
    quotient_or_naive(num, den, libm::ilogbf, libm::scalbnf)
}

#[inline]
fn quotient64(num: Complex<f64>, den: Complex<f64>) -> Complex<f64> {
    if let Some(q) = ordinary(num, den, 1e-30, 1e30, 1e-6) {
        return q;
    }
    if let Some(q) = axis_quotient(num, den) {
        return q;
    }
    if let Some([re, im]) =
        finite_complex_quotient::<Ieee, 11, 52, { fused_limbs(11, 52) + 1 }, _>([
            num.re.to_bits(),
            num.im.to_bits(),
            den.re.to_bits(),
            den.im.to_bits(),
        ])
    {
        return Complex::new(f64::from_bits(re), f64::from_bits(im));
    }
    quotient_or_naive(num, den, libm::ilogb, libm::scalbn)
}

/// A finite nonzero numerator on both axes and an axis-aligned divisor
/// need only two correctly rounded scalar divisions. Zero components use the
/// general kernel to retain the cross-product signed-zero contract.
#[inline]
fn axis_quotient<T: NumericElement + Neg<Output = T>>(
    num: Complex<T>,
    den: Complex<T>,
) -> Option<Complex<T>> {
    if num.re == T::ZERO || num.im == T::ZERO || !num.re.is_finite() || !num.im.is_finite() {
        return None;
    }
    if den.im == T::ZERO && den.re != T::ZERO && den.re.is_finite() {
        Some(Complex::new(num.re / den.re, num.im / den.re))
    } else if den.re == T::ZERO && den.im != T::ZERO && den.im.is_finite() {
        Some(Complex::new(num.im / den.im, -(num.re / den.im)))
    } else {
        None
    }
}

/// The product of two shipped reduced significands is exact in binary64,
/// and its exponent cannot overflow or underflow that carrier. `TwoSum`
/// certifies exact addition of the products. A destination midpoint or a
/// non-normal destination result is delegated to the exact integer kernel:
/// rounding the binary64 quotient via f32 cannot cross a reduced midpoint
/// without landing on that representable midpoint.
#[inline]
fn reduced_fast<T: Copy, const E: u32, const M: u32>(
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
fn narrow_quotient<T: Copy>(
    num: Complex<T>,
    den: Complex<T>,
    widen: impl Fn(T) -> f32,
    narrow: impl Fn(f32) -> T,
) -> Complex<T> {
    let widened = |z: Complex<T>| Complex::new(widen(z.re), widen(z.im));
    let quotient = quotient_or_naive(widened(num), widened(den), libm::ilogbf, libm::scalbnf);
    Complex::new(narrow(quotient.re), narrow(quotient.im))
}

/// Smith's ratio method unless an operand is non-finite or the denominator is
/// zero, in which case the naive formula preserves the historical classes.
#[inline]
fn quotient_or_naive<T, F, G>(num: Complex<T>, den: Complex<T>, ilogb: F, scalbn: G) -> Complex<T>
where
    T: NumericElement + Neg<Output = T>,
    F: Fn(T) -> i32,
    G: Fn(T, i32) -> T,
{
    if !num.re.is_finite() || !num.im.is_finite() || !den.re.is_finite() || !den.im.is_finite() {
        return naive_quotient(num, den);
    }
    if den.re == T::ZERO && den.im == T::ZERO {
        return naive_quotient(num, den);
    }
    smith(num, den, ilogb, scalbn)
}

/// The historical quotient formula, kept for the non-finite and zero-divisor
/// classes.
#[inline]
fn naive_quotient<T: NumericElement>(num: Complex<T>, den: Complex<T>) -> Complex<T> {
    let denom = den.re * den.re + den.im * den.im;
    Complex::new(
        (num.re * den.re + num.im * den.im) / denom,
        (num.im * den.re - num.re * den.im) / denom,
    )
}

/// Smith's ratio method over pre-checked finite operands with a nonzero
/// denominator. Each side is scaled by its own binary exponent
/// (`ilogb`/`scalbn` are the component's native decomposition and exact
/// power-of-two scaling), so the larger component of each side lands in
/// `[0.5, 1)`: with `|r| <= 1` the denominator `big + small·r` stays in
/// `[0.5, 2)` and no intermediate exceeds a few units. The numerator is
/// assembled grouped with its `TwoSum` error folded back into the division, so
/// a large-but-representable numerator needs no second pass. Rescaling by
/// the exponent difference is exact unless the true quotient itself
/// overflows or underflows.
#[inline]
fn smith<T, F, G>(num: Complex<T>, den: Complex<T>, ilogb: F, scalbn: G) -> Complex<T>
where
    T: NumericElement + Neg<Output = T>,
    F: Fn(T) -> i32,
    G: Fn(T, i32) -> T,
{
    let (a, b) = (num.re, num.im);
    let (c, d) = (den.re, den.im);
    let (abs_a, abs_b) = (a.abs(), b.abs());
    let (abs_c, abs_d) = (c.abs(), d.abs());
    // The denominator is nonzero, so its larger component has a defined
    // exponent. A zero numerator (`ilogb` is undefined at zero) skips scaling.
    // Both scales land the larger component in `[0.5, 1)`: the scaled sums
    // then stay exactly representable on the overflow boundary itself, where
    // `[1, 2)` would round a unit in the last place that the rescale below
    // amplifies past `MAX`.
    let den_max = if abs_d > abs_c { abs_d } else { abs_c };
    let den_exponent = ilogb(den_max) + 1;
    let (c, d) = (
        scalbn(c, den_exponent.saturating_neg()),
        scalbn(d, den_exponent.saturating_neg()),
    );
    let num_max = if abs_b > abs_a { abs_b } else { abs_a };
    let num_exponent = if num_max == T::ZERO {
        0
    } else {
        ilogb(num_max) + 1
    };
    let (a, b) = (
        scalbn(a, num_exponent.saturating_neg()),
        scalbn(b, num_exponent.saturating_neg()),
    );
    // `(x + y)/denom` with the summation error folded back in (Knuth's
    // `TwoSum` needs no branch and is exact here): the rescale below amplifies
    // any scaled-space rounding, so the assembly must not lose a unit in the
    // last place when the true quotient sits on the overflow boundary.
    let divide_sum = |x: T, y: T, denom: T| {
        let sum = x + y;
        let correction = sum - x;
        let error = (x - (sum - correction)) + (y - correction);
        sum / denom + error / denom
    };
    let (re, im) = if abs_d > abs_c {
        // `|d| > |c|`: divide through by `d` (`r = c/d`, `|r| < 1`).
        let r = c / d;
        let denom = d + c * r;
        (divide_sum(a * r, b, denom), divide_sum(b * r, -a, denom))
    } else {
        // `|c| >= |d|`: divide through by `c` (`r = d/c`, `|r| <= 1`).
        let r = d / c;
        let denom = c + d * r;
        (divide_sum(a, b * r, denom), divide_sum(b, -(a * r), denom))
    };
    let rescale = num_exponent - den_exponent;
    Complex::new(scalbn(re, rescale), scalbn(im, rescale))
}

/// Single principal-square-root strategy shared by the inherent,
/// `ComplexField`, and `NumericElement` routes: the scaled rectangular form
/// with an explicit signed-zero branch on the imaginary component's sign bit.
///
/// Both components are loop-scaled by exact powers of two into `[1, 2)` (an
/// extra halving keeps the count even so the rescaling is exact), so neither
/// the squared magnitude nor the rectangular assembly can overflow or
/// underflow. The `(mag ± re)` arguments are mathematically non-negative; a
/// rounding step that pushes one below zero is clamped so a borderline
/// cancellation yields `+0`, never `NaN`. Non-finite inputs follow the C99
/// Annex G classes.
/// Halve an exact power-of-two step down. A named step rather than inline
/// division: `RealElement` provides no `DivAssign`, so the scaling loops
/// below cannot use the compound form.
#[inline]
fn halve<T: NumericElement>(x: T, two: T) -> T {
    x / two
}

/// Double an exact power-of-two step up; see [`halve`].
#[inline]
fn double<T: NumericElement>(x: T, two: T) -> T {
    x * two
}

#[inline]
pub(crate) fn principal_sqrt<T>(z: Complex<T>) -> Complex<T>
where
    T: RealElement + Neg<Output = T>,
{
    // The mask keeps only the sign bit, so a nonzero population count means
    // a negative sign — a plain `==` comparison cannot do this, since
    // `+0 == -0` in every component format.
    let im_negative = z.im.bitand(T::SIGN_MASK).count_ones() != 0;
    if z.re.is_nan() || z.im.is_nan() {
        return Complex::new(T::NAN, T::NAN);
    }
    if !z.im.is_finite() {
        // `x ± i∞` → `+∞ ± i∞`.
        return Complex::new(
            T::INFINITY,
            if im_negative {
                -T::INFINITY
            } else {
                T::INFINITY
            },
        );
    }
    if !z.re.is_finite() {
        if z.re < T::ZERO {
            // `-∞ ± iy` → `+0 ± i∞`.
            return Complex::new(
                T::ZERO,
                if im_negative {
                    -T::INFINITY
                } else {
                    T::INFINITY
                },
            );
        }
        // `+∞ ± iy` → `+∞ ± i0`.
        return Complex::new(T::INFINITY, if im_negative { -T::ZERO } else { T::ZERO });
    }
    if z.re == T::ZERO && z.im == T::ZERO {
        // `±0 ± i0` → `+0 ± i0`, keeping the imaginary zero's sign.
        return Complex::new(T::ZERO, if im_negative { -T::ZERO } else { T::ZERO });
    }
    let two = T::ONE + T::ONE;
    let mut re = z.re;
    let mut im = z.im;
    let abs_re = re.abs();
    let abs_im = im.abs();
    let mut magnitude = if abs_re > abs_im { abs_re } else { abs_im };
    let mut scale = 0i32;
    while magnitude >= two {
        re = halve(re, two);
        im = halve(im, two);
        magnitude = halve(magnitude, two);
        scale += 1;
    }
    while magnitude < T::ONE {
        re = double(re, two);
        im = double(im, two);
        magnitude = double(magnitude, two);
        scale -= 1;
    }
    if scale % 2 != 0 {
        re = halve(re, two);
        im = halve(im, two);
        scale += 1;
    }
    let mag = (re * re + im * im).sqrt();
    let half = T::ONE / two;
    let up = mag + re;
    let down = mag - re;
    let up = if up < T::ZERO { T::ZERO } else { up };
    let down = if down < T::ZERO { T::ZERO } else { down };
    let u = (up * half).sqrt();
    let v_mag = (down * half).sqrt();
    let v = if im_negative { -v_mag } else { v_mag };
    let mut result = Complex::new(u, v);
    let mut shift = scale / 2;
    while shift > 0 {
        result.re = double(result.re, two);
        result.im = double(result.im, two);
        shift -= 1;
    }
    while shift < 0 {
        result.re = halve(result.re, two);
        result.im = halve(result.im, two);
        shift += 1;
    }
    result
}

#[inline]
pub(super) fn integer_quotient<T: Any + Clone>(
    left: &Complex<T>,
    right: &Complex<T>,
) -> Option<Complex<T>> {
    for_component(left, right, complex_integer::signed_div::<i8>)
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i16>))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i32>))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i64>))
        .or_else(|| for_component(left, right, complex_integer::signed_div_i128))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<isize>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u8>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u16>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u32>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u64>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u128>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<usize>))
        .or_else(|| {
            // Narrow each `i128` quotient lane with two's-complement wrapping:
            // `rem_euclid` keeps the same low bits exactly, so the narrowed
            // value fits by construction. Closures, not suffixed helpers.
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| {
                    let low = q.rem_euclid(256);
                    I8(i8::try_from(if low < 128 { low } else { low - 256 })
                        .expect("invariant: value reduced modulo 256 into i8 range"))
                })
            })
        })
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| {
                    let low = q.rem_euclid(65_536);
                    I16(i16::try_from(if low < 32_768 { low } else { low - 65_536 })
                        .expect("invariant: value reduced modulo 65536 into i16 range"))
                })
            })
        })
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| {
                    let low = q.rem_euclid(4_294_967_296);
                    I32(i32::try_from(if low < 2_147_483_648 {
                        low
                    } else {
                        low - 4_294_967_296
                    })
                    .expect("invariant: value reduced modulo 2^32 into i32 range"))
                })
            })
        })
}

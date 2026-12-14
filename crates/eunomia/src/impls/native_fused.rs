//! Certified native fast path for the complex component kernel
//! `a₀·b₀ ± a₁·b₁ + c`, rounded once to nearest-even (#349).
//!
//! `Complex::mul_correctly_rounded`, `mul_add` and `norm_sqr` on
//! `Complex<f32>` and `Complex<f64>`, the carried complex power, and their
//! `F32` and `F64` counterparts reach `ComplexComponent::component_fmadd`.
//! Its exact wide-accumulator kernel is
//! correct for every input but pays for the worst case on every call: up to
//! 66 limbs for binary64 when the two products are far apart in magnitude.
//! This module evaluates the same exact sum in native arithmetic and returns a
//! result only when it can prove that the result is the correctly rounded
//! one, and therefore the exact kernel's, bit for bit. Otherwise it returns
//! `None` and the caller runs the exact kernel.
//!
//! Write `p` for the precision (53 or 24), `u = 2^-p`, `emin` and `emax` for
//! the normal exponent range, and `Q = 2^(emin-p+1)` for the least subnormal.
//!
//! # Exact products
//!
//! `h = fl(a·b)` and `l = a·b - h` by Dekker's product on Veltkamp halves. It
//! is exact when no step overflows and `eₐ + e_b ≥ emin + p - 1`. The guards
//! `|a|, |b| ≤ 2^(emax-⌈p/2⌉-1)` keep the splits finite, and `|h| ≤ HIGH =
//! 2^(emax-3)` keeps the partial products finite. `|h| ≥ LOW = 2^(emin+p+1)`
//! gives the exponent condition: the exact product is `A·B·2^(qₐ+q_b)` with
//! integer significands `A·B < 2^(2p)`, so `2^(qₐ+q_b) > LOW·2^(-2p)/2 = Q/2`,
//! that is `2^(qₐ+q_b) ≥ Q`. A zero `h` is accepted only when a factor is
//! zero: the term is then an exact signed zero, not an underflow.
//!
//! Every term below is therefore an integer multiple of `Q`, and so is every
//! sum and two-sum error formed from them. An addition of such values rounds
//! with relative error at most `u` in every range, since one whose result is
//! subnormal is exact.
//!
//! # First certificate
//!
//! Knuth's two-sum is exact for finite operands whose sum does not overflow,
//! and every term is at most `3·HIGH`. So `h₁ + h₂ = s₀ + e₀` and
//! `s₀ + c = s + e₁` exactly, and the exact value is `x = s + τ` with
//! `τ = e₀ + e₁ + l₁ + l₂`. With `t = fl(fl(e₀ + e₁) + fl(l₁ + l₂))`, the
//! candidate is `r = fl(s + t)`.
//!
//! `r` is the correctly rounded `x` whenever `w = x - r` lies strictly inside
//! `r`'s rounding interval. Let `gap` be the distance from `|r|` down to its
//! predecessor; it is never larger than the distance up, so `|w| < gap/2`
//! suffices and excludes every tie. Requiring `|r| ≥ LOW` makes `r` and `gap`
//! normal, `gap ≤ 2u·|r|`, and every scaled `gap` below exact.
//!
//! Let `S = fl(fl(|e₀| + |e₁|) + fl(|l₁| + |l₂|))`; the exact sum of the four
//! magnitudes is at most `1.01·S`. The test accepts only `S ≤ 64·gap` and
//! `|z| ≤ gap·(1/2 - 2^8·u)` for `z = fl(fl(s - r) + t)`. Then
//! `|t - τ| ≤ 2.01u·1.01·S ≤ 131u·gap`, and `|t| < 2^(9-p)·|r|`, so `s` is
//! within a factor two of `r` and `s - r` is exact (Sterbenz). Hence
//! `w = (s - r) + τ`, `|z - w| ≤ 131u·gap + u·|z|/(1 - u) < 132u·gap`, and
//! `|w| < gap/2`.
//!
//! # Second certificate
//!
//! When the leading terms cancel, `τ` is too large for the first test. The
//! remaining two-sums rewrite `x = r + d + g + f + f₂` exactly, with
//! `l₁ + l₂ = m + f`, `e₀ + e₁ = n + f₂`, `m + n = t + g` and `s + t = r + d`.
//! With `y = fl(fl(g + f) + f₂)` and `z = fl(d + y)`, the error
//! `|z - w|` is at most `u·|z|/(1-u) + 2.01u·G`, where `G = |g| + |f| + |f₂|`
//! is at most `1.01` times its computed value. The test accepts only
//! `|z| ≤ gap·(1/2 - 8u)` and a computed `G ≤ gap`, which bounds
//! `|w| < gap·(1/2 - 8u + 2.6u) < gap/2`. If `r` is zero, `s + t` cancelled
//! exactly, `d` is zero, and `x = g + f + f₂`: it is certified only when that
//! is zero too.
//!
//! # What falls back
//!
//! A non-finite input or product; a factor beyond the split guard; a product
//! whose magnitude is outside `[LOW, HIGH]` (its residual may be inexact, or a
//! sum may overflow); an addend larger than `HIGH`; a result below `LOW` (the
//! subnormal range, where the exact kernel rounds to fewer bits); an exact
//! cancellation with a nonzero remainder; and a result within `gap·2^(3-p)` of
//! a midpoint or with tails too wide to bound, which covers every tie.
//!
//! # Signed zeros
//!
//! When all three terms are zero, the exact kernel returns `-0` only if every
//! term is negative, which is the IEEE sum `(h₁ + h₂) + c` of the signed
//! zeros. An exact cancellation of nonzero terms is `+0` in both. A nonzero
//! `r` carries the sign of `x`. The subtraction negates the factor `b₁`, so it
//! reaches the sign of a zero product exactly as the exact kernel's does.
//!
//! # Unoptimized builds
//!
//! The kernel is written once per concrete format, by a macro over `f64` and
//! `f32`, not over a generic `T`. On a generic `T` every `+`, `*`, `abs` and
//! comparison is a trait-method call, and every `?` and `Option` combinator
//! another, that an unoptimized build does not inline: a debug-built
//! `Complex<f64>` product took about twice the instructions it takes here,
//! enough to time out debug test suites whose reference transforms multiply
//! complex numbers in a loop. On the concrete type each arithmetic operator
//! and comparison is a primitive instruction in every build; optimized builds
//! see no material change.

use core::ops::{Add, Mul, Neg, Sub};

use crate::traits::NumericElement;

/// The native binary formats with a certified fast path.
pub(crate) trait NativeBinary:
    NumericElement
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Neg<Output = Self>
{
    /// `2^(emin + p + 1)`: smallest product magnitude with an exact residual,
    /// and the smallest certified result.
    const LOW: Self;
    /// `2^(emax - 3)`: largest term magnitude for which no two-sum overflows.
    const HIGH: Self;
    /// `2^(emax - ⌈p/2⌉ - 1)`: largest factor whose Veltkamp split is finite.
    const SPLIT_MAX: Self;
    /// `1/2 - 2^-(p-3)`: the fraction of the gap below the result that the
    /// exact expansion certifies.
    const MARGIN: Self;
    /// `1/2 - 2^-(p-8)`: the fraction the first, shorter certificate allows.
    const NEAR: Self;
    /// `2^6`: the largest tail spread, in gaps, of the first certificate.
    const SPREAD: Self;

    /// Dekker's product `a·b = h + l`, exact when no step overflows and
    /// `eₐ + e_b ≥ emin + p - 1` (see the module documentation).
    fn dekker_product(a: Self, b: Self) -> (Self, Self);

    /// `left[0]·right[0] ± left[1]·right[1] + addend` rounded once to nearest
    /// even, or `None` when the module's certificate does not hold.
    fn certified_fmadd<const SUBTRACT: bool>(
        left: [Self; 2],
        right: [Self; 2],
        addend: Self,
    ) -> Option<Self>;

    /// The whole complex product `left·right`: each component rounded once
    /// to nearest even and bit for bit the exact kernel's, or NaN where the
    /// format's product kernel cannot certify it (see [`product`]). A certified
    /// component is never NaN.
    fn certified_product(left: [Self; 2], right: [Self; 2]) -> [Self; 2];
}

macro_rules! native_binary {
    (
        $module:ident,
        $float:ty,
        $bits:ty,
        $fraction:literal,
        $low:literal,
        $high:literal,
        $split_max:literal,
        $splitter:literal,
        $product:path
    ) => {
        impl NativeBinary for $float {
            const LOW: Self = power_of_two!($float, $bits, $fraction, $low);
            const HIGH: Self = power_of_two!($float, $bits, $fraction, $high);
            const SPLIT_MAX: Self = power_of_two!($float, $bits, $fraction, $split_max);
            const MARGIN: Self = 0.5 - power_of_two!($float, $bits, $fraction, -($fraction - 2));
            const NEAR: Self = 0.5 - power_of_two!($float, $bits, $fraction, -($fraction - 7));
            const SPREAD: Self = 64.0;

            #[inline(always)]
            fn dekker_product(a: Self, b: Self) -> (Self, Self) {
                let h = a * b;
                (h, $module::dekker_residual(a, b, h))
            }

            #[inline(always)]
            fn certified_fmadd<const SUBTRACT: bool>(
                left: [Self; 2],
                right: [Self; 2],
                addend: Self,
            ) -> Option<Self> {
                $module::certified_fmadd::<SUBTRACT>(left, right, addend)
            }

            #[inline(always)]
            fn certified_product(left: [Self; 2], right: [Self; 2]) -> [Self; 2] {
                $product(left, right)
            }
        }

        /// The kernel on the concrete format: every arithmetic operator and
        /// comparison below is a primitive float instruction in every build
        /// (see "Unoptimized builds" in the module documentation).
        pub(super) mod $module {
            use super::NativeBinary;

            type T = $float;

            /// Distance from a positive normal value down to its predecessor.
            #[inline(always)]
            pub(in crate::impls::native_fused) fn gap_below(value: T) -> T {
                // `value` is normal and positive: the predecessor is one
                // encoding below, and the difference is exact (Sterbenz).
                value - <T>::from_bits(value.to_bits() - 1)
            }

            /// Veltkamp's split into two halves of at most `⌊p/2⌋` bits each.
            #[inline(always)]
            pub(in crate::impls::native_fused) fn split(value: T) -> (T, T) {
                // `2^⌈p/2⌉ + 1`.
                let scaled = $splitter * value;
                let hi = scaled - (scaled - value);
                (hi, value - hi)
            }

            /// Knuth's two-sum: `a + b = s + e` exactly, for finite `a`, `b`
            /// whose sum does not overflow.
            #[inline(always)]
            pub(in crate::impls::native_fused) fn two_sum(a: T, b: T) -> (T, T) {
                let s = a + b;
                let b_virtual = s - a;
                let a_virtual = s - b_virtual;
                (s, (a - a_virtual) + (b - b_virtual))
            }

            /// `a·b = h + l` exactly, or `None` when the residual may be
            /// inexact or a later sum may overflow. Rejects NaN and infinite
            /// products.
            #[inline(always)]
            fn two_product(a: T, b: T) -> Option<(T, T)> {
                let h = a * b;
                if h == 0.0 {
                    // Exact only when a factor is zero; otherwise the product
                    // underflowed.
                    return if a == 0.0 || b == 0.0 {
                        Some((h, 0.0))
                    } else {
                        None
                    };
                }
                let product = h.abs();
                // Written so that a NaN fails every comparison, and not as
                // `RangeInclusive::contains`, which is calls when unoptimized.
                let above_low = product >= T::LOW;
                if above_low
                    && product <= T::HIGH
                    && a.abs() <= T::SPLIT_MAX
                    && b.abs() <= T::SPLIT_MAX
                {
                    Some((h, dekker_residual(a, b, h)))
                } else {
                    None
                }
            }

            /// The residual `a·b - h` from Veltkamp halves of at most `⌊p/2⌋`
            /// bits each, whose four partial products are exact. A fused
            /// multiply-add would be a library call on targets compiled
            /// without one.
            #[inline(always)]
            pub(super) fn dekker_residual(a: T, b: T, h: T) -> T {
                let (a_hi, a_lo) = split(a);
                let (b_hi, b_lo) = split(b);
                (((a_hi * b_hi - h) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo
            }

            /// Both certificates for the exact value `s + e₀ + e₁ + l₁ + l₂`.
            #[inline(always)]
            fn certify(s: T, e0: T, e1: T, l1: T, l2: T) -> Option<T> {
                // First certificate: `x = s + τ` exactly, with
                // `τ = e₀ + e₁ + l₁ + l₂`.
                let tail = (e0 + e1) + (l1 + l2);
                let r = s + tail;
                let result = r.abs();
                if result >= T::LOW {
                    let gap = gap_below(result);
                    let remainder = (s - r) + tail;
                    let spread = (e0.abs() + e1.abs()) + (l1.abs() + l2.abs());
                    if remainder.abs() <= gap * T::NEAR && spread <= gap * T::SPREAD {
                        return Some(r);
                    }
                }
                expansion(s, [e0, e1], [l1, l2])
            }

            /// The second certificate, for results the first cannot place:
            /// the exact expansion `x = r + d + g + f + f₂` of the module
            /// documentation. Out of line, so the first certificate stays
            /// small at every call site.
            #[inline(never)]
            fn expansion(s: T, [e0, e1]: [T; 2], [l1, l2]: [T; 2]) -> Option<T> {
                let (m, f) = two_sum(l1, l2);
                let (n, f2) = two_sum(e0, e1);
                let (t, g) = two_sum(m, n);
                let (r, d) = two_sum(s, t);

                let result = r.abs();
                if result == 0.0 {
                    // `s + t` cancelled exactly, so `d` is zero and
                    // `x = g + f + f₂`.
                    return if g == 0.0 && f == 0.0 && f2 == 0.0 {
                        Some(0.0)
                    } else {
                        None
                    };
                }
                if result < T::LOW {
                    return None;
                }
                let gap = gap_below(result);
                let remainder = d + ((g + f) + f2);
                let spread = (g.abs() + f.abs()) + f2.abs();
                if remainder.abs() <= gap * T::MARGIN && spread <= gap {
                    Some(r)
                } else {
                    None
                }
            }

            #[allow(
                clippy::question_mark,
                reason = "`?` is a `Try::branch` call in an unoptimized build"
            )]
            #[inline(always)]
            pub(super) fn certified_fmadd<const SUBTRACT: bool>(
                [a0, a1]: [T; 2],
                [b0, b1]: [T; 2],
                addend: T,
            ) -> Option<T> {
                // Negating the factor carries the subtraction into the sign of
                // a zero product as well, as the exact kernel does.
                let b1 = if SUBTRACT { -b1 } else { b1 };
                let Some((h1, l1)) = two_product(a0, b0) else {
                    return None;
                };
                let Some((h2, l2)) = two_product(a1, b1) else {
                    return None;
                };
                // A NaN addend fails the comparison too.
                let addend_fits = addend.abs() <= T::HIGH;
                if !addend_fits {
                    return None;
                }
                if h1 == 0.0 && h2 == 0.0 && addend == 0.0 {
                    return Some((h1 + h2) + addend);
                }
                let (s0, e0) = two_sum(h1, h2);
                // A zero addend (`mul_correctly_rounded`, `norm_sqr`) leaves `s0` exact.
                let (s, e1) = if addend == 0.0 {
                    (s0, 0.0)
                } else {
                    two_sum(s0, addend)
                };
                certify(s, e0, e1, l1, l2)
            }
        }
    };
}

/// The normal power of two `2^exponent` of a binary format with `fraction`
/// stored significand bits.
macro_rules! power_of_two {
    ($float:ty, $bits:ty, $fraction:literal, $exponent:expr) => {
        <$float>::from_bits(((($exponent) + <$float>::MAX_EXP - 1) as $bits) << $fraction)
    };
}

// binary64: p = 53, emin = -1022, emax = 1023.
native_binary!(
    binary64,
    f64,
    u64,
    52,
    -968,
    1020,
    995,
    134_217_729.0,
    product::binary64
);
// binary32: p = 24, emin = -126, emax = 127.
native_binary!(
    binary32,
    f32,
    u32,
    23,
    -101,
    124,
    114,
    4097.0,
    product::binary32
);

/// `a·b = h + l` by Dekker's product, exact when no step overflows and
/// `eₐ + e_b ≥ emin + p - 1` (see the module documentation).
#[inline(always)]
pub(crate) fn dekker_product<T: NativeBinary>(a: T, b: T) -> (T, T) {
    T::dekker_product(a, b)
}

/// `left[0]·right[0] ± left[1]·right[1] + addend` rounded once to nearest
/// even, or `None` when the module's certificate does not hold.
#[inline(always)]
pub(crate) fn certified_fmadd<T: NativeBinary, const SUBTRACT: bool>(
    left: [T; 2],
    right: [T; 2],
    addend: T,
) -> Option<T> {
    T::certified_fmadd::<SUBTRACT>(left, right, addend)
}

/// The whole complex product `left·right`: each component rounded once to
/// nearest even, or `None` where the format's product kernel cannot certify
/// it and the caller must take the per-component path for that component.
#[inline(always)]
pub(crate) fn certified_product<T: NativeBinary>(left: [T; 2], right: [T; 2]) -> [Option<T>; 2] {
    // Unrolled rather than `map`ped: a closure is a call per component in an
    // unoptimized build.
    let [re, im] = T::certified_product(left, right);
    [certified(re), certified(im)]
}

/// A kernel component, or `None` for the NaN that marks it uncertified.
#[inline(always)]
#[expect(clippy::eq_op, reason = "NaN is the one value unequal to itself")]
fn certified<T: NativeBinary>(component: T) -> Option<T> {
    if component == component {
        Some(component)
    } else {
        None
    }
}

mod product;

#[cfg(test)]
mod tests;

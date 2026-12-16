//! Certified native fast path for the complex component kernel
//! `a₀·b₀ ± a₁·b₁ + c`, rounded once to nearest-even (#349).
//!
//! `Complex::mul_correctly_rounded`, `mul_add` and `norm_sqr` on
//! `Complex<f32>` and `Complex<f64>`, the carried complex power, and their
//! `F32` and `F64` counterparts reach `ComplexComponent::component_fmadd`, or
//! for a correctly rounded product `ComplexComponent::component_product`, its
//! two components at once. Its exact wide-accumulator kernel is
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
//! # Complex products
//!
//! A complex product `(a₀ + a₁i)(b₀ + b₁i)` is two such sums with a signed-zero
//! addend, `a₀·b₀ - a₁·b₁` and `a₀·b₁ + a₁·b₀`, over four products of the
//! same four factors. `certified_product` splits and range-checks each factor
//! once for both of its products and forms `a₁·(-b₁)` as `-(a₁·b₁)`; each
//! component is then certified exactly as above, and either one that is not
//! falls back alone.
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
//! see no material change. For the same reason magnitudes are a comparison
//! and a negation rather than `abs`, a call when unoptimized, and the small
//! steps (splits, two-sums, exact products) are statement macros rather than
//! functions, whose arguments and returned tuples an unoptimized build copies
//! through the stack even when it inlines them.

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
}

/// `|$value|` for comparisons and sums of magnitudes: a primitive comparison
/// and negation in every build, where `abs` is a call in an unoptimized one.
/// It differs from `abs` only on `-0`, which it keeps: every use compares the
/// magnitude or adds it to other magnitudes, where the sign of a zero changes
/// nothing. A NaN stays NaN and fails every comparison.
macro_rules! magnitude {
    ($value:ident) => {
        if $value < 0.0 {
            -$value
        } else {
            $value
        }
    };
}

/// Binds `$hi + $lo = $value`, Veltkamp's split into halves of at most
/// `⌊p/2⌋` bits each, finite when `|value| ≤ SPLIT_MAX`.
///
/// The kernel's small steps are statement macros rather than functions:
/// an unoptimized build copies every argument and returned tuple of even an
/// `#[inline(always)]` function through the stack, which was a third of the
/// kernel's instructions there.
macro_rules! split {
    ($hi:ident, $lo:ident = $value:ident) => {
        let scaled = SPLITTER * $value;
        let $hi = scaled - (scaled - $value);
        let $lo = $value - $hi;
    };
}

/// Binds `$s + $e = $a + $b` exactly by Knuth's two-sum, for finite `a`, `b`
/// whose sum does not overflow.
macro_rules! two_sum {
    ($s:ident, $e:ident = $a:ident + $b:ident) => {
        let $s = $a + $b;
        let b_virtual = $s - $a;
        let a_virtual = $s - b_virtual;
        let $e = ($a - a_virtual) + ($b - b_virtual);
    };
}

/// Binds `$h + $l = a·b` exactly and `$exact`, whether it is: `false` when
/// the residual may be inexact or a later sum may overflow, and for a NaN or
/// infinite product. Each factor is `(value, hi, lo, fits)`: its halves and
/// whether `|value| ≤ SPLIT_MAX`, so a factor in two products is split once.
macro_rules! exact_product {
    (
        $h:ident, $l:ident, $exact:ident =
        ($a:ident, $a_hi:ident, $a_lo:ident, $a_fits:ident) *
        ($b:ident, $b_hi:ident, $b_lo:ident, $b_fits:ident)
    ) => {
        let $h = $a * $b;
        let mut $l = 0.0;
        let $exact = if $h == 0.0 {
            // Exact only when a factor is zero; otherwise the product
            // underflowed.
            $a == 0.0 || $b == 0.0
        } else {
            // `LOW ≤ |h| ≤ HIGH`, written so that a NaN fails every
            // comparison, and not as `RangeInclusive::contains`, which is
            // calls when unoptimized.
            let product = magnitude!($h);
            let above_low = product >= T::LOW;
            if above_low && product <= T::HIGH && $a_fits && $b_fits {
                $l = ((($a_hi * $b_hi - $h) + $a_hi * $b_lo) + $a_lo * $b_hi) + $a_lo * $b_lo;
                true
            } else {
                false
            }
        };
    };
}

/// Binds a factor's halves and whether its split is finite.
macro_rules! factor {
    ($value:ident => $hi:ident, $lo:ident, $fits:ident) => {
        split!($hi, $lo = $value);
        let $fits = magnitude!($value) <= T::SPLIT_MAX;
    };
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
        $splitter:literal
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
                $module::dekker_product(a, b)
            }
        }

        /// The kernel on the concrete format: every arithmetic operator and
        /// comparison below is a primitive float instruction in every build
        /// (see "Unoptimized builds" in the module documentation). The
        /// format's `ComplexComponent` impl calls it directly: each further
        /// layer of `#[inline(always)]` call copies the operand arrays through
        /// the stack once more in an unoptimized build.
        pub(super) mod $module {
            use super::NativeBinary;

            type T = $float;

            /// `2^⌈p/2⌉ + 1`, Veltkamp's splitting constant.
            const SPLITTER: T = $splitter;

            /// Distance from a positive normal value down to its predecessor.
            #[inline(always)]
            fn gap_below(value: T) -> T {
                // `value` is normal and positive: the predecessor is one
                // encoding below, and the difference is exact (Sterbenz).
                value - <T>::from_bits(value.to_bits() - 1)
            }

            /// Dekker's product `a·b = h + l` from Veltkamp halves of at most
            /// `⌊p/2⌋` bits each, whose four partial products are exact. A
            /// fused multiply-add would be a library call on targets compiled
            /// without one.
            #[inline(always)]
            pub(super) fn dekker_product(a: T, b: T) -> (T, T) {
                split!(a_hi, a_lo = a);
                split!(b_hi, b_lo = b);
                let h = a * b;
                (h, (((a_hi * b_hi - h) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo)
            }

            /// Both certificates for the exact value `s + e₀ + e₁ + l₁ + l₂`.
            ///
            /// Without an addend, `e₁` is `+0` and is left out of the first
            /// certificate's sums. That changes only the sign of a zero
            /// `e₀ + e₁`, which the sums carry into a zero `r` at most; a
            /// zero `r` fails `|r| ≥ LOW` and goes to the expansion, which
            /// takes `e₁` as it is.
            #[inline(always)]
            fn certify<const ADDEND: bool>(s: T, e0: T, e1: T, l1: T, l2: T) -> Option<T> {
                // First certificate: `x = s + τ` exactly, with
                // `τ = e₀ + e₁ + l₁ + l₂`.
                let products = l1 + l2;
                let tail = if ADDEND { (e0 + e1) + products } else { e0 + products };
                let r = s + tail;
                let result = magnitude!(r);
                if result >= T::LOW {
                    let gap = gap_below(result);
                    let remainder = (s - r) + tail;
                    let residuals = magnitude!(l1) + magnitude!(l2);
                    let spread = if ADDEND {
                        (magnitude!(e0) + magnitude!(e1)) + residuals
                    } else {
                        magnitude!(e0) + residuals
                    };
                    if magnitude!(remainder) <= gap * T::NEAR && spread <= gap * T::SPREAD {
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
                two_sum!(m, f = l1 + l2);
                two_sum!(n, f2 = e0 + e1);
                two_sum!(t, g = m + n);
                two_sum!(r, d = s + t);

                let result = magnitude!(r);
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
                let spread = (magnitude!(g) + magnitude!(f)) + magnitude!(f2);
                if magnitude!(remainder) <= gap * T::MARGIN && spread <= gap {
                    Some(r)
                } else {
                    None
                }
            }

            /// The rounded `h₁ + h₂ + addend` from two exact products
            /// `hᵢ + lᵢ` and an addend that fits, or `None`.
            #[inline(always)]
            fn sum_of_products(h1: T, l1: T, h2: T, l2: T, addend: T) -> Option<T> {
                if addend == 0.0 {
                    // Every product and `norm_sqr`.
                    return zero_addend_sum(h1, l1, h2, l2, addend);
                }
                two_sum!(s0, e0 = h1 + h2);
                two_sum!(s, e1 = s0 + addend);
                certify::<true>(s, e0, e1, l1, l2)
            }

            /// `sum_of_products` with a signed-zero addend, which leaves
            /// `s₀ = h₁ + h₂` and its error `e₀` the whole exact sum.
            #[inline(always)]
            fn zero_addend_sum(h1: T, l1: T, h2: T, l2: T, zero: T) -> Option<T> {
                if h1 == 0.0 && h2 == 0.0 {
                    return Some((h1 + h2) + zero);
                }
                two_sum!(s0, e0 = h1 + h2);
                certify::<false>(s0, e0, 0.0, l1, l2)
            }

            #[inline(always)]
            pub(in crate::impls) fn certified_fmadd<const SUBTRACT: bool>(
                [a0, a1]: [T; 2],
                [b0, b1]: [T; 2],
                addend: T,
            ) -> Option<T> {
                // Negating the factor carries the subtraction into the sign of
                // a zero product as well, as the exact kernel does.
                let b1 = if SUBTRACT { -b1 } else { b1 };
                factor!(a0 => a0_hi, a0_lo, a0_fits);
                factor!(a1 => a1_hi, a1_lo, a1_fits);
                factor!(b0 => b0_hi, b0_lo, b0_fits);
                factor!(b1 => b1_hi, b1_lo, b1_fits);
                exact_product!(
                    h1, l1, first =
                    (a0, a0_hi, a0_lo, a0_fits) * (b0, b0_hi, b0_lo, b0_fits)
                );
                exact_product!(
                    h2, l2, second =
                    (a1, a1_hi, a1_lo, a1_fits) * (b1, b1_hi, b1_lo, b1_fits)
                );
                // A NaN addend fails the comparison too.
                if first && second && magnitude!(addend) <= T::HIGH {
                    sum_of_products(h1, l1, h2, l2, addend)
                } else {
                    None
                }
            }

            /// Both components of the complex product, each equal bit for
            /// bit to `certified_fmadd` with the signed-zero addend `zero`
            /// (`SUBTRACT` for the real part, the swapped right factor for
            /// the imaginary part).
            ///
            /// Each factor is split and range-checked once for its two
            /// products. The real part's second product `a₁·(-b₁)` is formed
            /// as the negation of `a₁·b₁`: rounding to nearest is symmetric,
            /// so the product, its acceptance and its residual are the same up
            /// to the sign of a zero residual, which the certificates only add
            /// to other terms, compare in magnitude or test against zero, so
            /// it never reaches a result.
            #[inline(always)]
            pub(in crate::impls) fn certified_product(
                [a0, a1]: [T; 2],
                [b0, b1]: [T; 2],
                zero: T,
            ) -> [Option<T>; 2] {
                factor!(a0 => a0_hi, a0_lo, a0_fits);
                factor!(a1 => a1_hi, a1_lo, a1_fits);
                factor!(b0 => b0_hi, b0_lo, b0_fits);
                factor!(b1 => b1_hi, b1_lo, b1_fits);
                exact_product!(
                    h00, l00, re_first =
                    (a0, a0_hi, a0_lo, a0_fits) * (b0, b0_hi, b0_lo, b0_fits)
                );
                exact_product!(
                    h11, l11, re_second =
                    (a1, a1_hi, a1_lo, a1_fits) * (b1, b1_hi, b1_lo, b1_fits)
                );
                // Each component is certified before the next one's products
                // are formed, which keeps fewer values live at once.
                let re = if re_first && re_second {
                    zero_addend_sum(h00, l00, -h11, -l11, zero)
                } else {
                    None
                };
                exact_product!(
                    h01, l01, im_first =
                    (a0, a0_hi, a0_lo, a0_fits) * (b1, b1_hi, b1_lo, b1_fits)
                );
                exact_product!(
                    h10, l10, im_second =
                    (a1, a1_hi, a1_lo, a1_fits) * (b0, b0_hi, b0_lo, b0_fits)
                );
                let im = if im_first && im_second {
                    zero_addend_sum(h01, l01, h10, l10, zero)
                } else {
                    None
                };
                [re, im]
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
native_binary!(binary64, f64, u64, 52, -968, 1020, 995, 134_217_729.0);
// binary32: p = 24, emin = -126, emax = 127.
native_binary!(binary32, f32, u32, 23, -101, 124, 114, 4097.0);

/// `a·b = h + l` by Dekker's product, exact when no step overflows and
/// `eₐ + e_b ≥ emin + p - 1` (see the module documentation).
#[inline(always)]
pub(crate) fn dekker_product<T: NativeBinary>(a: T, b: T) -> (T, T) {
    T::dekker_product(a, b)
}

/// The whole-product kernels behind `mul_correctly_rounded` (#353), tried
/// before `certified_product` for the negative-zero addend of a product.
pub(super) mod product;

#[cfg(test)]
mod tests;

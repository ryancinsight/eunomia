//! Certified native fast path for the complex component kernel
//! `a₀·b₀ ± a₁·b₁ + c`, rounded once to nearest-even (#349).
//!
//! Every `Complex<f32>` and `Complex<f64>` product, `mul_add` and `norm_sqr`,
//! the carried complex power, and their `F32` and `F64` counterparts reach
//! `ComplexComponent::component_fmadd`. Its exact wide-accumulator kernel is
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

    /// Distance from a positive normal value down to its predecessor.
    fn gap_below(self) -> Self;

    /// Veltkamp's split into two halves of at most `⌊p/2⌋` bits each.
    fn split(self) -> (Self, Self);
}

macro_rules! native_binary {
    (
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
            fn gap_below(self) -> Self {
                // `self` is normal and positive: the predecessor is one
                // encoding below, and the difference is exact (Sterbenz).
                self - <$float>::from_bits(self.to_bits() - 1)
            }

            #[inline(always)]
            fn split(self) -> (Self, Self) {
                // `2^⌈p/2⌉ + 1`.
                let scaled = $splitter * self;
                let hi = scaled - (scaled - self);
                (hi, self - hi)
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
native_binary!(f64, u64, 52, -968, 1020, 995, 134_217_729.0);
// binary32: p = 24, emin = -126, emax = 127.
native_binary!(f32, u32, 23, -101, 124, 114, 4097.0);

/// Knuth's two-sum: `a + b = s + e` exactly, for finite `a`, `b` whose sum
/// does not overflow.
#[inline(always)]
fn two_sum<T: NativeBinary>(a: T, b: T) -> (T, T) {
    let s = a + b;
    let b_virtual = s - a;
    let a_virtual = s - b_virtual;
    (s, (a - a_virtual) + (b - b_virtual))
}

/// `a·b = h + l` exactly, or `None` when the residual may be inexact or a
/// later sum may overflow. Rejects NaN and infinite products.
#[inline(always)]
fn two_product<T: NativeBinary>(a: T, b: T) -> Option<(T, T)> {
    let h = a * b;
    if h == T::ZERO {
        // Exact only when a factor is zero; otherwise the product underflowed.
        return (a == T::ZERO || b == T::ZERO).then_some((h, T::ZERO));
    }
    let magnitude = h.abs();
    // Written so that a NaN fails every comparison.
    let in_range = magnitude >= T::LOW
        && magnitude <= T::HIGH
        && a.abs() <= T::SPLIT_MAX
        && b.abs() <= T::SPLIT_MAX;
    in_range.then(|| (h, dekker_residual(a, b, h)))
}

/// Dekker's product `a·b = h + l`, exact when no step overflows and
/// `eₐ + e_b ≥ emin + p - 1` (see the module documentation).
#[inline(always)]
pub(crate) fn dekker_product<T: NativeBinary>(a: T, b: T) -> (T, T) {
    let h = a * b;
    (h, dekker_residual(a, b, h))
}

/// The residual `a·b - h` from Veltkamp halves of at most `⌊p/2⌋` bits each,
/// whose four partial products are exact. A fused multiply-add would be a
/// library call on targets compiled without one.
#[inline(always)]
fn dekker_residual<T: NativeBinary>(a: T, b: T, h: T) -> T {
    let (a_hi, a_lo) = a.split();
    let (b_hi, b_lo) = b.split();
    (((a_hi * b_hi - h) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo
}

/// `left[0]·right[0] ± left[1]·right[1] + addend` rounded once to nearest
/// even, or `None` when the module's certificate does not hold.
#[inline(always)]
pub(crate) fn certified_fmadd<T: NativeBinary, const SUBTRACT: bool>(
    [a0, a1]: [T; 2],
    [b0, b1]: [T; 2],
    addend: T,
) -> Option<T> {
    // Negating the factor carries the subtraction into the sign of a zero
    // product as well, as the exact kernel does.
    let b1 = if SUBTRACT { -b1 } else { b1 };
    let (h1, l1) = two_product(a0, b0)?;
    let (h2, l2) = two_product(a1, b1)?;
    // A NaN addend fails the comparison too.
    if addend.abs().partial_cmp(&T::HIGH)?.is_gt() {
        return None;
    }
    if h1 == T::ZERO && h2 == T::ZERO && addend == T::ZERO {
        return Some((h1 + h2) + addend);
    }
    let (s0, e0) = two_sum(h1, h2);
    // A zero addend (every product, `norm_sqr`) leaves `s0` exact.
    let (s, e1) = if addend == T::ZERO {
        (s0, T::ZERO)
    } else {
        two_sum(s0, addend)
    };

    // First certificate: `x = s + τ` exactly, with `τ = e₀ + e₁ + l₁ + l₂`.
    let tail = (e0 + e1) + (l1 + l2);
    let r = s + tail;
    let magnitude = r.abs();
    if magnitude >= T::LOW {
        let gap = magnitude.gap_below();
        let remainder = (s - r) + tail;
        let spread = (e0.abs() + e1.abs()) + (l1.abs() + l2.abs());
        if remainder.abs() <= gap * T::NEAR && spread <= gap * T::SPREAD {
            return Some(r);
        }
    }
    expansion(s, [e0, e1], [l1, l2])
}

/// The second certificate, for results the first cannot place: the exact
/// expansion `x = r + d + g + f + f₂` of the module documentation. Out of
/// line, so the first certificate stays small at every call site.
#[inline(never)]
fn expansion<T: NativeBinary>(s: T, [e0, e1]: [T; 2], [l1, l2]: [T; 2]) -> Option<T> {
    let (m, f) = two_sum(l1, l2);
    let (n, f2) = two_sum(e0, e1);
    let (t, g) = two_sum(m, n);
    let (r, d) = two_sum(s, t);

    let magnitude = r.abs();
    if magnitude == T::ZERO {
        // `s + t` cancelled exactly, so `d` is zero and `x = g + f + f₂`.
        return (g == T::ZERO && f == T::ZERO && f2 == T::ZERO).then_some(T::ZERO);
    }
    if magnitude < T::LOW {
        return None;
    }
    let gap = magnitude.gap_below();
    let remainder = d + ((g + f) + f2);
    let spread = (g.abs() + f.abs()) + f2.abs();
    (remainder.abs() <= gap * T::MARGIN && spread <= gap).then_some(r)
}

#[cfg(test)]
mod tests;

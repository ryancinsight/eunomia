//! Whole complex products for the native formats (#353).
//!
//! A complex product is two component kernels, `a₀·b₀ - a₁·b₁` and
//! `a₀·b₁ + a₁·b₀`, each rounded once. Run one component at a time, as
//! `component_fmadd` does, the product pays for two dispatches, two sets of
//! Veltkamp splits of the same four factors, and two branchy certificates.
//! These kernels evaluate the whole product at once, monomorphized per format,
//! and return each component as exactly the per-component path's bits, or
//! NaN, which sends that component alone back to the path. A certified
//! component is always finite, so NaN is free to mark the others, and the pair
//! comes back in registers where `[Option<f64>; 2]` would go through memory.
//!
//! # `f32`: exact in `f64`
//!
//! Every product of two `f32` values is exact in `f64`: its significand has at
//! most 48 bits and its magnitude lies in `[2^-298, 2^256]`. Their sum is
//! therefore an exact `f64` sum, which [`odd_sum`] rounds to odd at 53 bits,
//! and narrowing that to `f32` rounds the exact component once, including in
//! the subnormal range and on overflow. Adding `-0` first gives the per-
//! component path's signed zeros: `-0` only when both products are negative
//! zeros, `+0` for an exact cancellation. No input needs the exact kernel;
//! only non-finite operands and results go back to the per-component path, so
//! NaN payloads and infinities keep its rules.
//!
//! # `f64`: one certificate for both components
//!
//! Each component is the module's first certificate with a zero addend
//! (`e₁ = 0`, see the module documentation), evaluated without branches. The
//! range conditions on the four products are checked once on the four factors
//! (see `factors_fit`), and the factors are split once and shared by the four
//! products. A zero residual's sign never reaches a certified result: a
//! nonzero `s` absorbs it, and both zero cases below set the sign themselves.
//! Where the target has hardware fused multiply-add the residual `a·b - h` is
//! one fused operation instead of a Veltkamp product: it is exact under the
//! same conditions, `LOW ≤ |h| ≤ HIGH`. On `x86_64` without a compile-time
//! `fma` feature, `std` builds detect it at run time.
//! An exact cancellation (`z·conj(z)`) is certified too: `s = 0` and a zero
//! tail make every term of the exact sum cancel. A product outside the
//! certified range, or a component the first certificate cannot place (a
//! partial cancellation, a near-tie), returns NaN, and
//! the per-component path runs both certificates and the exact kernel as
//! before. The result is the correctly rounded product either way, so it is
//! the same bits on every target and with or without fused multiply-add.

use crate::convert::odd_sum;

use super::NativeBinary;

/// Distance from a positive normal value down to its predecessor, exact by
/// Sterbenz's lemma.
#[inline(always)]
fn gap_below(value: f64) -> f64 {
    value - f64::from_bits(value.to_bits() - 1)
}

/// Veltkamp's split into two halves of at most 26 bits each.
#[inline(always)]
fn split(value: f64) -> (f64, f64) {
    let scaled = 134_217_729.0 * value;
    let hi = scaled - (scaled - value);
    (hi, value - hi)
}

/// Knuth's two-sum: `a + b = s + e` exactly, for finite `a`, `b` whose sum
/// does not overflow.
#[inline(always)]
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let b_virtual = s - a;
    let a_virtual = s - b_virtual;
    (s, (a - a_virtual) + (b - b_virtual))
}

/// `f32` products: exact in `f64`, rounded to odd, narrowed once.
#[inline(always)]
pub(in crate::impls) fn binary32([a0, a1]: [f32; 2], [b0, b1]: [f32; 2]) -> [f32; 2] {
    let (wide_a0, wide_a1) = (f64::from(a0), f64::from(a1));
    let (wide_b0, wide_b1) = (f64::from(b0), f64::from(b1));
    let re = narrow(wide_a0 * wide_b0, wide_a1 * -wide_b1);
    let im = narrow(wide_a0 * wide_b1, wide_a1 * wide_b0);
    let finite = a0.is_finite() & a1.is_finite() & b0.is_finite() & b1.is_finite();
    // A non-finite component, or any component of non-finite operands, goes
    // back to the per-component path, which keeps the NaN and infinity rules.
    [
        if finite & re.is_finite() {
            re
        } else {
            f32::NAN
        },
        if finite & im.is_finite() {
            im
        } else {
            f32::NAN
        },
    ]
}

/// The exact `f64` sum of two exact `f32` products, rounded once to `f32`.
#[inline(always)]
fn narrow(first: f64, second: f64) -> f32 {
    // Round to odd at 53 bits, then to nearest even at 24 (the conversion);
    // the `-0` addend is the product's, for the sign of an all-zero sum.
    (odd_sum(first, second) + -0.0) as f32
}

/// `f64` products: the residual strategy the target supports.
#[cfg(all(feature = "std", any(target_feature = "fma", target_arch = "aarch64")))]
#[inline(always)]
pub(in crate::impls) fn binary64(left: [f64; 2], right: [f64; 2]) -> [f64; 2] {
    fused_pair(left, right)
}

/// `f64` products: hardware fused multiply-add when the running CPU has it.
#[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
#[inline(always)]
pub(in crate::impls) fn binary64(left: [f64; 2], right: [f64; 2]) -> [f64; 2] {
    if std::is_x86_feature_detected!("fma") {
        let ([a0, a1], [b0, b1]) = (left, right);
        // SAFETY: the running CPU supports FMA, the only feature enabled.
        let (re, im) = unsafe { fused_pair_x86(a0, a1, b0, b1) };
        [re, im]
    } else {
        split_pair(left, right)
    }
}

/// `f64` products: Veltkamp splits where no fused multiply-add is known.
#[cfg(not(all(
    feature = "std",
    any(
        target_feature = "fma",
        target_arch = "aarch64",
        target_arch = "x86_64"
    )
)))]
#[inline(always)]
pub(in crate::impls) fn binary64(left: [f64; 2], right: [f64; 2]) -> [f64; 2] {
    split_pair(left, right)
}

/// [`fused_pair`] compiled with FMA. This call cannot be inlined into its
/// non-FMA caller, so it takes and returns scalars, which travel in
/// registers: as arrays they went through memory, and the kernel's 16-byte
/// loads of the caller's 8-byte stores missed store forwarding, which tripled
/// the product's time in some builds.
///
/// # Safety
/// The running CPU must support FMA.
#[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
#[target_feature(enable = "fma")]
unsafe fn fused_pair_x86(a0: f64, a1: f64, b0: f64, b1: f64) -> (f64, f64) {
    let [re, im] = fused_pair([a0, a1], [b0, b1]);
    (re, im)
}

/// Both components with fused residuals `a·b - h`.
#[cfg(feature = "std")]
#[cfg_attr(
    not(any(
        target_feature = "fma",
        target_arch = "aarch64",
        target_arch = "x86_64"
    )),
    allow(
        dead_code,
        reason = "only these targets select it; the tests still run it everywhere"
    )
)]
#[inline(always)]
pub(super) fn fused_pair([a0, a1]: [f64; 2], [b0, b1]: [f64; 2]) -> [f64; 2] {
    // Negating the factor carries the subtraction into the sign of a zero
    // product, as the per-component path does.
    let minus_b1 = -b1;
    let (h00, h11, h01, h10) = (a0 * b0, a1 * minus_b1, a0 * b1, a1 * b0);
    let valid = factors_fit([a0, a1, b0, b1]);
    let l00 = a0.mul_add(b0, -h00);
    let l11 = a1.mul_add(minus_b1, -h11);
    let l01 = a0.mul_add(b1, -h01);
    let l10 = a1.mul_add(b0, -h10);
    [
        certify_component(valid, [h00, l00, h11, l11]),
        certify_component(valid, [h01, l01, h10, l10]),
    ]
}

/// Both components with Veltkamp residuals, each factor split once.
#[cfg_attr(
    all(feature = "std", any(target_feature = "fma", target_arch = "aarch64")),
    allow(
        dead_code,
        reason = "the fused residual replaces it here; the tests still run it"
    )
)]
#[inline(always)]
pub(super) fn split_pair([a0, a1]: [f64; 2], [b0, b1]: [f64; 2]) -> [f64; 2] {
    let minus_b1 = -b1;
    let (h00, h11, h01, h10) = (a0 * b0, a1 * minus_b1, a0 * b1, a1 * b0);
    // `FACTOR_MAX` is far below the split guard `SPLIT_MAX`.
    let valid = factors_fit([a0, a1, b0, b1]);
    let (a0_hi, a0_lo) = split(a0);
    let (a1_hi, a1_lo) = split(a1);
    let (b0_hi, b0_lo) = split(b0);
    let (b1_hi, b1_lo) = split(b1);
    let l00 = residual(a0_hi, a0_lo, b0_hi, b0_lo, h00);
    let l11 = residual(a1_hi, a1_lo, -b1_hi, -b1_lo, h11);
    let l01 = residual(a0_hi, a0_lo, b1_hi, b1_lo, h01);
    let l10 = residual(a1_hi, a1_lo, b0_hi, b0_lo, h10);
    [
        certify_component(valid, [h00, l00, h11, l11]),
        certify_component(valid, [h01, l01, h10, l10]),
    ]
}

/// `a·b - h` from Veltkamp halves, as the module's `dekker_residual`.
#[inline(always)]
fn residual(a_hi: f64, a_lo: f64, b_hi: f64, b_lo: f64, h: f64) -> f64 {
    (((a_hi * b_hi - h) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo
}

/// `2^-484 = √LOW`: the smallest nonzero factor magnitude the kernel takes.
const FACTOR_MIN: f64 = f64::from_bits((1023 - 484) << 52);
/// `2^510 = √HIGH`: the largest factor magnitude the kernel takes.
const FACTOR_MAX: f64 = f64::from_bits((1023 + 510) << 52);

/// Whether every product of two of these factors has an exact residual and
/// keeps every later sum finite. A zero factor makes its products exact zeros
/// with zero residuals. Nonzero factors in `[√LOW, √HIGH]` make every exact
/// product lie in `[LOW, HIGH]`, both powers of two, so its rounding `h` does
/// too: the conditions of the module documentation, checked once per factor
/// instead of once per product. NaN and infinity fail every comparison. A
/// factor outside the range only sends the product to the per-component path,
/// which checks each product on its own.
#[inline(always)]
fn factors_fit([a0, a1, b0, b1]: [f64; 4]) -> bool {
    factor_fits(a0) & factor_fits(a1) & factor_fits(b0) & factor_fits(b1)
}

/// One factor's condition for `factors_fit`.
#[expect(
    clippy::needless_bitwise_bool,
    reason = "the certificate combines comparisons without branches: a lazy `&&` or `||` \
              is a conditional jump per test, which measured about 30% slower on the \
              product benchmark"
)]
#[inline(always)]
fn factor_fits(value: f64) -> bool {
    const MIN: u64 = FACTOR_MIN.to_bits();
    const SPAN: u64 = FACTOR_MAX.to_bits() - MIN;
    // The magnitude's bits order like the magnitude, NaN above infinity.
    let magnitude = value.to_bits() & !(1 << 63);
    (magnitude.wrapping_sub(MIN) <= SPAN) | (magnitude == 0)
}

/// One component `h₁ + l₁ + h₂ + l₂ - 0` by the module's first certificate
/// with `e₁ = 0`, or NaN when it does not hold or a residual may be
/// inexact (`valid`). Every value is computed whether or not it is used, so
/// the certificate is a few comparisons and one branch.
#[expect(
    clippy::needless_bitwise_bool,
    reason = "the certificate combines comparisons without branches: a lazy `&&` or `||` \
              is a conditional jump per test, which measured about 30% slower on the \
              product benchmark"
)]
#[inline(always)]
fn certify_component(valid: bool, [h1, l1, h2, l2]: [f64; 4]) -> f64 {
    let (s, e0) = two_sum(h1, h2);
    let tail = e0 + (l1 + l2);
    let r = s + tail;
    let magnitude = r.abs();
    // `gap_below` needs a positive normal: below `LOW` the certificate fails
    // anyway, so measure the gap at `LOW` instead.
    let gap = gap_below(if magnitude >= f64::LOW {
        magnitude
    } else {
        f64::LOW
    });
    let remainder = (s - r) + tail;
    let spread = e0.abs() + (l1.abs() + l2.abs());
    let certified = (magnitude >= f64::LOW)
        & (remainder.abs() <= gap * f64::NEAR)
        & (spread <= gap * f64::SPREAD);
    // An exact cancellation, as in `z·conj(z)`: `s = 0` makes `h₁ + h₂`
    // exact, so `e₀ = 0` and `tail = fl(l₁ + l₂)`, which is zero only when
    // `l₁ + l₂` is. The exact value is then zero, and the exact kernel's
    // result for a cancellation of nonzero terms is `+0`.
    let cancelled = (s == 0.0) & (tail == 0.0);
    // Two zero products: the IEEE sum of the signed zeros and the `-0`
    // addend, which is the exact kernel's rule.
    let zero = (h1 == 0.0) & (h2 == 0.0);
    let value = if zero {
        (h1 + h2) + -0.0
    } else if cancelled {
        0.0
    } else {
        r
    };
    if valid & (certified | cancelled | zero) {
        value
    } else {
        f64::NAN
    }
}

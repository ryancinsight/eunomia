//! Certified native fast paths for the correctly rounded dot product and sum
//! (#316).
//!
//! [`RealElement::fused_dot`](crate::RealElement::fused_dot) and
//! [`RealElement::fused_sum`](crate::RealElement::fused_sum) round the exact
//! value once. The exact long accumulator (`ops::exact_dot`) is correct for
//! every input; these kernels evaluate the same value in native arithmetic and
//! return it only when an a-posteriori bound proves that it is the correctly
//! rounded one, and therefore the accumulator's, bit for bit. Otherwise they
//! return `None` and the caller runs the accumulator. Results never depend on
//! which path ran, the order of the terms, or the target.
//!
//! Write `u` for the unit roundoff of `f64` (`2^-53`), `n` for the number of
//! terms, `γ_k = k·u/(1 - k·u)`, and `P = Σ|hᵢ|`.
//!
//! # `f64`: Dot2 with a rigorous certificate
//!
//! Ogita, Rump and Oishi's `Dot2` ("Accurate sum and dot product", SIAM J. Sci.
//! Comput. 26(6), 2005): each product is split exactly, `aᵢ·bᵢ = hᵢ + lᵢ`
//! (Dekker's product on Veltkamp halves, or one fused multiply-add where the
//! CPU has it), and the `hᵢ` are summed by Knuth's two-sum in [`LANES`]
//! interleaved lanes, `sₖ + hᵢ = s'ₖ + eᵢ` exactly; the lanes are then combined
//! by two-sum as well. So the exact value is `x = S + τ` with `τ = Σeᵢ + Σlᵢ`,
//! and `q = fl(τ)` is accumulated alongside.
//!
//! The identity needs every step exact: the residual `lᵢ` is exact when
//! `|hᵢ| ≥ LOW = 2^-968` (the exponent condition of the product kernel's
//! documentation) or a factor is zero, and no two-sum overflows when the
//! computed `P̃ = fl(Σ|hᵢ|)` is at most `HIGH = 2^1020`, since every partial sum
//! is at most `(1 + γ_n)·P`. Any overflow in a split or residual is an
//! infinity or NaN that reaches `q` and fails the test below.
//!
//! ## Residuals below `LOW`
//!
//! A fused multiply-add rounds `a·b - h` once, so its residual is exact when
//! `|h| ≥ LOW` and otherwise wrong by at most `Q = 2^-1074` (the real value
//! is then below `2^-1021` in magnitude, where a rounding errs by at most
//! `Q`); an underflowed `h = 0` gives `l = fl(a·b)`, also within `Q`. With a
//! fused residual the per-term range test is therefore dropped, and the `n·Q
//! ≤ 2^-1042` this can add to `|x - r|` is less than the slack between `B`
//! below and the bound it majorizes, which is at least
//! `0.99·(n + 16)²·u²·P̃ ≥ 2^-1019` once `|r| ≥ 2^-920`. Dekker's residual,
//! whose partial products can each round, keeps the test.
//!
//! Bounds: `|lᵢ| ≤ u·|hᵢ|`, `|eᵢ| ≤ u·|sᵢ| ≤ u(1 + γ_n)·P`, so the `2n + 3`
//! tail terms sum in magnitude to at most `(n + 4)·u·(1 + γ_n)·P`. They are
//! summed in a tree of height at most `n/4 + 7 ≤ n + 16`, so (Higham, *Accuracy
//! and Stability of Numerical Algorithms*, 2nd ed., §4.2)
//! `|q - τ| ≤ γ_(n+16)·(n + 4)·u·(1 + γ_n)·P ≤ (n + 16)²·u²·(1 + 2^-16)·P̃`
//! for `n ≤ 2^32`. The kernel then forms `r + d = S + q` exactly by a final
//! two-sum, so `x - r = d + (τ - q)` and
//!
//! ```text
//! |x - r| ≤ |d| + B,   B = 2·(n + 16)²·u²·P̃ computed upward-safe.
//! ```
//!
//! `r` is the correctly rounded `x` when `|x - r|` is less than half the gap
//! from `|r|` down to its predecessor, which is never larger than the gap up.
//! The test `fl(|d| + B) ≤ gap·(1/2 - 2^-52)` gives `|d| + B < gap/2` despite
//! its own rounding, and excludes every tie. It requires `|r| ≥ 2^-920` so
//! that `gap` and `B` are computed without underflow (`P ≥ |r|/1.01`). For
//! well-conditioned data the bound is about `2^-30` of a gap at `n = 1024`, so
//! the certificate fails essentially only when `x` lies within that distance
//! of a midpoint, or when cancellation makes `P/|x|` larger than about
//! `2^20` at that length.
//!
//! # `f32`: exact products, one `f64` sum
//!
//! A product of two `f32` values is exact in `f64` (at most 48 significant
//! bits, magnitude in `[2^-298, 2^256]`), so no residual is needed: the lanes
//! sum the exact products in `f64`, and `|S - x| ≤ γ_(n+8)·P ≤ 2·(n + 8)·u·P̃`.
//! `r = S as f32` is one rounding of `S`; it is the correctly rounded `x` when
//! `fl(|S - r| + E) ≤ g·(1/2 - 2^-52)`, with `g` the `f32` gap below `|r|`
//! (the least subnormal for a subnormal `r`) and `E` that bound. `S - r` is
//! exact by Sterbenz's lemma. Nothing underflows (every nonzero term is at
//! least `2^-298`) or overflows in `f64`, so subnormal `f32` results are
//! certified too; a zero or infinite `r`, or a non-finite `P̃`, falls back.
//!
//! # Zeros
//!
//! A sum whose terms are all exact zeros (`P̃ = 0`, with exact residuals) is
//! the IEEE sum of the signed zeros: the lanes start at `-0`, so it is `-0`
//! only when every term is. With fused residuals `P̃ = 0` may hide products
//! that underflowed, whose sign decides the result, so it falls back. An
//! empty input never reaches these kernels.
//!
//! # What falls back
//!
//! More than `2^32` terms; any NaN or infinity; with Dekker's residuals, a
//! product below `LOW` that is not an exact zero; `P̃ > HIGH` (`f64`); a
//! result below `2^-920` or exactly zero (`f64`), zero or overflowing
//! (`f32`); and a result too close to a midpoint for the bound, which covers
//! every tie.

/// Interleaved accumulation lanes: four independent two-sum chains hide the
/// latency of the dependent additions.
const LANES: usize = 4;

/// Longest input either certificate takes (`n·u ≤ 2^-21`).
const MAX_TERMS: usize = 1 << 32;

/// Knuth's two-sum: `a + b = s + e` exactly, for finite `a`, `b` whose sum
/// does not overflow.
#[inline(always)]
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let b_virtual = s - a;
    let a_virtual = s - b_virtual;
    (s, (a - a_virtual) + (b - b_virtual))
}

pub(super) mod binary64 {
    //! `f64` dot products and sums.

    use super::{two_sum, LANES, MAX_TERMS};

    /// `2^-968`: least product magnitude with an exact residual.
    const LOW: f64 = f64::from_bits((1023 - 968) << 52);
    /// `2^1020`: greatest `P̃` for which no two-sum overflows.
    const HIGH: f64 = f64::from_bits((1023 + 1020) << 52);
    /// `2^-920`: least certified result, so the bound does not underflow.
    const RESULT_MIN: f64 = f64::from_bits((1023 - 920) << 52);
    /// `2·u² = 2^-105`.
    const BOUND_SCALE: f64 = f64::from_bits((1023 - 105) << 52);
    /// `1/2 - 2^-52`.
    const NEAR: f64 = 0.5 - f64::EPSILON;

    /// Veltkamp's splitting constant `2^27 + 1`.
    const SPLITTER: f64 = 134_217_729.0;

    /// `a·b - h` for `h = fl(a·b)`: one fused multiply-add when `FUSED`,
    /// Dekker's product on Veltkamp halves otherwise. Exact under the
    /// conditions of the module documentation; an overflowing split is NaN.
    #[inline(always)]
    fn residual<const FUSED: bool>(a: f64, b: f64, h: f64) -> f64 {
        // A fused residual needs `mul_add`, which only exists with `std`;
        // without it Dekker's split would run but `products` would skip its
        // exactness test, so refuse to build that combination at all.
        const {
            assert!(
                !FUSED || cfg!(feature = "std"),
                "fused residuals require the std feature"
            );
        };
        #[cfg(feature = "std")]
        if FUSED {
            return a.mul_add(b, -h);
        }
        let scaled = SPLITTER * a;
        let a_hi = scaled - (scaled - a);
        let a_lo = a - a_hi;
        let scaled = SPLITTER * b;
        let b_hi = scaled - (scaled - b);
        let b_lo = b - b_hi;
        (((a_hi * b_hi - h) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo
    }

    /// The lanes of the error-free accumulation.
    struct Lanes {
        sums: [f64; LANES],
        tails: [f64; LANES],
        magnitudes: [f64; LANES],
        exact: [bool; LANES],
    }

    impl Lanes {
        const fn new() -> Self {
            Self {
                // `-0` is the identity of IEEE addition, signed zeros included.
                sums: [-0.0; LANES],
                tails: [0.0; LANES],
                magnitudes: [0.0; LANES],
                exact: [true; LANES],
            }
        }

        /// Add the terms `hₖ + lₖ` (`lₖ = 0` without `RESIDUAL`), one per
        /// lane. The lanes are written as whole arrays so that the compiler
        /// can keep them in vector registers.
        #[inline(always)]
        fn push<const RESIDUAL: bool>(&mut self, h: [f64; LANES], l: [f64; LANES]) {
            for lane in 0..LANES {
                let (sum, error) = two_sum(self.sums[lane], h[lane]);
                self.sums[lane] = sum;
                self.tails[lane] += if RESIDUAL { error + l[lane] } else { error };
                self.magnitudes[lane] += h[lane].abs();
            }
        }

        /// Add the products `aₖ·bₖ`, one per lane.
        #[inline(always)]
        #[expect(
            clippy::needless_bitwise_bool,
            reason = "the per-term range test combines comparisons without branches, \
                      so the lanes stay straight-line code"
        )]
        fn products<const FUSED: bool>(&mut self, a: [f64; LANES], b: [f64; LANES]) {
            let mut h = [0.0; LANES];
            let mut l = [0.0; LANES];
            for lane in 0..LANES {
                h[lane] = a[lane] * b[lane];
            }
            for lane in 0..LANES {
                l[lane] = residual::<FUSED>(a[lane], b[lane], h[lane]);
            }
            // A fused residual is within `Q` of exact for every product (see
            // "Residuals below LOW"); only Dekker's needs the range test.
            if !FUSED {
                for lane in 0..LANES {
                    let (a, b, h) = (a[lane], b[lane], h[lane]);
                    self.exact[lane] &= (h.abs() >= LOW) | (a == 0.0) | (b == 0.0);
                }
            }
            self.push::<true>(h, l);
        }

        /// The certified rounding of the exact sum, or `None`.
        #[inline(always)]
        fn finish<const FUSED: bool>(self, terms: usize) -> Option<f64> {
            let Self {
                sums,
                tails,
                magnitudes,
                exact,
            } = self;
            let magnitude = (magnitudes[0] + magnitudes[1]) + (magnitudes[2] + magnitudes[3]);
            let exact = exact[0] & exact[1] & exact[2] & exact[3];
            // NaN fails the comparison.
            let valid = (magnitude <= HIGH) & exact;
            if !valid {
                return None;
            }
            if magnitude == 0.0 {
                // Every term is zero. With exact residuals (a sum, or
                // Dekker's tested products) each is an exact zero and the
                // result is the IEEE sum of the signed zeros; a fused residual
                // does not say whether a product underflowed, so its sign
                // goes to the accumulator.
                return (!FUSED).then(|| (sums[0] + sums[1]) + (sums[2] + sums[3]));
            }
            let mut tail = (tails[0] + tails[1]) + (tails[2] + tails[3]);
            let mut sum = sums[0];
            for &lane in &sums[1..] {
                let (next, error) = two_sum(sum, lane);
                sum = next;
                tail += error;
            }
            let finite = tail.abs() <= HIGH;
            if !finite {
                return None;
            }
            let (rounded, remainder) = two_sum(sum, tail);
            let result = rounded.abs();
            let normal = result >= RESULT_MIN;
            if !normal {
                return None;
            }
            // `result` is positive and normal: one encoding below is its
            // predecessor, and the difference is exact (Sterbenz).
            let gap = result - f64::from_bits(result.to_bits() - 1);
            let count = terms as f64 + 16.0;
            let bound = ((count * count) * BOUND_SCALE) * magnitude;
            (remainder.abs() + bound <= gap * NEAR).then_some(rounded)
        }
    }

    /// The certified `Σ left[i]·right[i]`, or `None`. Equal, nonzero lengths.
    #[inline(always)]
    fn dot<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<f64> {
        if left.len() > MAX_TERMS {
            return None;
        }
        let mut lanes = Lanes::new();
        let (left_chunks, left_rest) = left.as_chunks::<LANES>();
        let (right_chunks, right_rest) = right.as_chunks::<LANES>();
        for (&a, &b) in left_chunks.iter().zip(right_chunks) {
            lanes.products::<FUSED>(a, b);
        }
        // The rest padded with `-0·+0 = -0`, the identity of IEEE addition:
        // an exact zero term that changes neither the sum, its signed zero,
        // nor any bound.
        if !left_rest.is_empty() {
            let mut a = [-0.0; LANES];
            let mut b = [0.0; LANES];
            a[..left_rest.len()].copy_from_slice(left_rest);
            b[..right_rest.len()].copy_from_slice(right_rest);
            lanes.products::<FUSED>(a, b);
        }
        lanes.finish::<FUSED>(left.len())
    }

    /// The certified `Σ values[i]`, or `None`. A nonzero length.
    #[inline]
    pub(in crate::impls) fn sum(values: &[f64]) -> Option<f64> {
        if values.len() > MAX_TERMS {
            return None;
        }
        let mut lanes = Lanes::new();
        let (chunks, rest) = values.as_chunks::<LANES>();
        for &chunk in chunks {
            lanes.push::<false>(chunk, [0.0; LANES]);
        }
        if !rest.is_empty() {
            // Padded with `-0`, the identity of IEEE addition.
            let mut chunk = [-0.0; LANES];
            chunk[..rest.len()].copy_from_slice(rest);
            lanes.push::<false>(chunk, [0.0; LANES]);
        }
        lanes.finish::<false>(values.len())
    }

    /// The certified dot product with hardware fused multiply-add residuals.
    #[cfg(all(feature = "std", any(target_feature = "fma", target_arch = "aarch64")))]
    #[inline]
    pub(in crate::impls) fn certified_dot(left: &[f64], right: &[f64]) -> Option<f64> {
        dot::<true>(left, right)
    }

    /// The certified dot product, with fused multiply-add residuals when the
    /// running CPU has them.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
    #[inline]
    pub(in crate::impls) fn certified_dot(left: &[f64], right: &[f64]) -> Option<f64> {
        if std::is_x86_feature_detected!("fma") {
            // SAFETY: the running CPU supports FMA, the only feature enabled.
            unsafe { fused_dot_x86(left, right) }
        } else {
            dot::<false>(left, right)
        }
    }

    /// [`dot`] compiled with FMA.
    ///
    /// # Safety
    /// The running CPU must support FMA.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
    #[target_feature(enable = "fma")]
    unsafe fn fused_dot_x86(left: &[f64], right: &[f64]) -> Option<f64> {
        dot::<true>(left, right)
    }

    /// The certified dot product with Veltkamp residuals.
    #[cfg(not(all(
        feature = "std",
        any(
            target_feature = "fma",
            target_arch = "aarch64",
            target_arch = "x86_64"
        )
    )))]
    #[inline]
    pub(in crate::impls) fn certified_dot(left: &[f64], right: &[f64]) -> Option<f64> {
        dot::<false>(left, right)
    }

    /// Both residual strategies, for the tests: each must certify the same
    /// results.
    #[cfg(test)]
    pub(in crate::impls) fn certified_dot_with<const FUSED: bool>(
        left: &[f64],
        right: &[f64],
    ) -> Option<f64> {
        dot::<FUSED>(left, right)
    }
}

pub(super) mod binary32 {
    //! `f32` dot products and sums, through exact `f64` products.

    use super::{LANES, MAX_TERMS};

    /// `2·u = 2^-52`, the `f64` sum's bound per term.
    const BOUND_SCALE: f64 = f64::EPSILON;
    /// `1/2 - 2^-52`.
    const NEAR: f64 = 0.5 - f64::EPSILON;

    /// Twice the lanes of the `f64` kernel: each step is one addition.
    const WIDE: usize = 2 * LANES;

    /// Sum the exact `f64` terms in lanes, then certify the `f32` rounding.
    #[inline(always)]
    #[expect(
        clippy::needless_bitwise_bool,
        reason = "both range comparisons are cheap and evaluated without a branch"
    )]
    fn certify(terms: usize, sums: [f64; WIDE], magnitudes: [f64; WIDE]) -> Option<f32> {
        let total = |lanes: [f64; WIDE]| {
            ((lanes[0] + lanes[1]) + (lanes[2] + lanes[3]))
                + ((lanes[4] + lanes[5]) + (lanes[6] + lanes[7]))
        };
        let (sum, magnitude) = (total(sums), total(magnitudes));
        // NaN fails the comparison; finite `f32` terms never overflow `f64`.
        let finite = magnitude <= f64::MAX;
        if !finite {
            return None;
        }
        if magnitude == 0.0 {
            // Every term is an exact zero: the IEEE sum of signed zeros.
            return Some(sum as f32);
        }
        let rounded = sum as f32;
        let result = rounded.abs();
        let placed = (result > 0.0) & (result <= f32::MAX);
        if !placed {
            return None;
        }
        // The gap below `result` in `f32`, the least subnormal for a
        // subnormal `result`; both values and their difference are exact in
        // `f64`.
        let gap = f64::from(result) - f64::from(f32::from_bits(result.to_bits() - 1));
        let distance = (sum - f64::from(rounded)).abs();
        let bound = ((terms as f64 + 8.0) * BOUND_SCALE) * magnitude;
        (distance + bound <= gap * NEAR).then_some(rounded)
    }

    /// The certified `Σ left[i]·right[i]`, or `None`. Equal, nonzero lengths.
    #[inline]
    pub(in crate::impls) fn certified_dot(left: &[f32], right: &[f32]) -> Option<f32> {
        if left.len() > MAX_TERMS {
            return None;
        }
        let mut sums = [-0.0; WIDE];
        let mut magnitudes = [0.0; WIDE];
        let (left_chunks, left_rest) = left.as_chunks::<WIDE>();
        let (right_chunks, right_rest) = right.as_chunks::<WIDE>();
        for (a, b) in left_chunks.iter().zip(right_chunks) {
            for lane in 0..WIDE {
                let product = f64::from(a[lane]) * f64::from(b[lane]);
                sums[lane] += product;
                magnitudes[lane] += product.abs();
            }
        }
        for (lane, (&a, &b)) in left_rest.iter().zip(right_rest).enumerate() {
            let product = f64::from(a) * f64::from(b);
            sums[lane] += product;
            magnitudes[lane] += product.abs();
        }
        certify(left.len(), sums, magnitudes)
    }

    /// The certified `Σ values[i]`, or `None`. A nonzero length.
    #[inline]
    pub(in crate::impls) fn sum(values: &[f32]) -> Option<f32> {
        if values.len() > MAX_TERMS {
            return None;
        }
        let mut sums = [-0.0; WIDE];
        let mut magnitudes = [0.0; WIDE];
        let (chunks, rest) = values.as_chunks::<WIDE>();
        for chunk in chunks {
            for lane in 0..WIDE {
                let value = f64::from(chunk[lane]);
                sums[lane] += value;
                magnitudes[lane] += value.abs();
            }
        }
        for (lane, &value) in rest.iter().enumerate() {
            let value = f64::from(value);
            sums[lane] += value;
            magnitudes[lane] += value.abs();
        }
        certify(values.len(), sums, magnitudes)
    }
}

#[cfg(test)]
mod tests;

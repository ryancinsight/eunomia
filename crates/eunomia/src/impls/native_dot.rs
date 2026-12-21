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
//! certified too.
//!
//! When `r` is a zero, `|S| > E` makes `x` nonzero with the sign of `S`, and
//! `|S| + E ≤ 2^-150` (half the least subnormal) makes it round to the zero of
//! that sign, which is `r`. The tests are `|S| > fl(E)·(1 + 2^-51)` and
//! `fl(|S| + fl(E)) ≤ 2^-150·(1 - 2^-50)`: the margins exceed the at most two
//! roundings of `u` each in the computed values.
//!
//! # The error-free replay
//!
//! When the bound cannot place the rounding, the sum may still be exact:
//! integer-like data, exact zeros and exact cancellations such as
//! `[2^53, 1, -2^53]·[1, 1, 1]`, where every certificate has to fail (an exact
//! zero has no neighbourhood the bound could fit in). The replay runs the same
//! lanes again with every error tracked:
//!
//! - `f64`: the products' residuals must be exact (the range test,
//!   `|hᵢ| ≥ LOW` or a zero factor, now for the fused residual too, which
//!   below `LOW` is only within `Q` of exact), and the tails are summed by
//!   two-sum, each lane's error `eᵢ` and then `lᵢ`, and at the lane
//!   combination each combining error, with every two-sum error required to
//!   be zero. Then each tail addition was exact, the computed tail `q` is
//!   the exact `τ`, and `x = S + q` exactly: `fl(S + q)` is `x` rounded once,
//!   to nearest-even, subnormal results and ties included. No two-sum
//!   overflows, by the first pass's `P̃ ≤ HIGH`; an infinity or NaN from a
//!   split or residual makes an error unequal to zero.
//! - `f32`: every lane two-sum and every addition of the combining tree must
//!   have a zero error. Then `S = x` exactly and `S as f32` is its one
//!   rounding. An input of at most 8 terms holds one term per lane, each
//!   exactly, so the test needs no second pass: the errors of the tree's
//!   seven additions follow from the node values the first pass computed.
//!
//! The replay costs about one more pass of the first, against the long
//! accumulator's fixed cost of tens of nanoseconds and several nanoseconds a
//! term. It runs when the certificate fails on an input of at most 8 terms,
//! where even a failed replay costs a fraction of that; on longer inputs only when it is likely to succeed and the test is free: a zero `q`
//! for `f64` (what every exact sum leaves), a zero `r` for `f32`.
//!
//! # Zeros
//!
//! A sum whose terms are all exact zeros is the IEEE sum of the signed zeros:
//! the lanes start at `-0`, and IEEE addition gives `-0` only for two negative
//! zeros, so the sum is `-0` only when every term is. With exact residuals the
//! first pass returns it when `P̃ = 0`; with fused residuals `P̃ = 0` may hide
//! products that underflowed, so the replay's range test decides. The replay
//! keeps the rule for an exact zero total: `S` is `-0` exactly when every
//! term is, and any other exact cancellation gives `fl(S + q) = +0`. An empty
//! input never reaches these kernels.
//!
//! # What falls back
//!
//! More than `2^32` terms; any NaN or infinity; with Dekker's residuals, a
//! product below `LOW` that is not an exact zero; `P̃ > HIGH` (`f64`); an
//! overflowing result (`f32`); and a result the bound cannot place (too close
//! to a midpoint, every tie among them, heavy cancellation, a total below
//! `2^-920` for `f64` or one too close to zero to round for `f32`) whose
//! replay fails or does not run: a sum that is not exact in the lanes' order,
//! or a product that underflows with nonzero factors.

/// Interleaved accumulation lanes: four independent two-sum chains hide the
/// latency of the dependent additions.
const LANES: usize = 4;

/// Longest input either certificate takes (`n·u ≤ 2^-21`).
///
/// A `u64`, not a `usize`: `2^32` does not fit a 32-bit `usize`, where no
/// slice can be that long anyway.
const MAX_TERMS: u64 = 1 << 32;

/// Whether a `len`-term input is beyond either certificate.
#[inline(always)]
fn too_long(len: usize) -> bool {
    u64::try_from(len).is_ok_and(|terms| terms > MAX_TERMS)
}

/// Inputs up to this length replay whenever the bound cannot place the
/// rounding: the replay costs about one more pass of the kernel, a fraction of
/// the long accumulator's fixed cost at these lengths even when it fails. At
/// 16 terms a failed replay (ill-conditioned data) already cost a quarter of
/// the accumulator, so longer inputs replay only on the free tests.
const SHORT: usize = 2 * LANES;

/// What a first pass concluded.
enum Verdict<T> {
    /// The correctly rounded result.
    Certified(T),
    /// The bound could not place the rounding, but the sum may be exact:
    /// replay with every error tracked.
    Replay,
    /// The long accumulator decides.
    Fallback,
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

/// The first `rest.len() < N` lanes from `rest`, the others `fill`.
///
/// Built lane by lane rather than by copying `rest` over a filled array: a
/// short copy followed by one wide load of the array stalls on store
/// forwarding, which cost more than the whole kernel on 1- and 3-term inputs.
#[inline(always)]
fn padded<T: Copy, const N: usize>(rest: &[T], fill: T) -> [T; N] {
    core::array::from_fn(|lane| rest.get(lane).copied().unwrap_or(fill))
}

pub(super) mod binary64 {
    //! `f64` dot products and sums.

    use super::{padded, too_long, two_sum, Verdict, LANES, SHORT};

    /// `2^-968`: least product magnitude with an exact residual.
    const LOW: f64 = f64::from_bits((1023 - 968) << 52);
    /// `2^1020`: greatest `P̃` for which no two-sum overflows.
    const HIGH: f64 = f64::from_bits((1023 + 1020) << 52);
    /// `2^-920`: least certified result, so the bound does not underflow.
    const RESULT_MIN: f64 = f64::from_bits((1023 - 920) << 52);
    /// `2^-1000`: a normal number above `n·Q` for every `n ≤ 2^32`.
    const FUSED_SLACK: f64 = f64::from_bits((1023 - 1000) << 52);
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

        /// The certified rounding of the exact sum, or what to try next.
        #[inline(always)]
        fn finish<const FUSED: bool>(self, terms: usize) -> Verdict<f64> {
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
                return Verdict::Fallback;
            }
            if magnitude == 0.0 {
                // Every term is zero. With exact residuals (a sum, or
                // Dekker's tested products) each is an exact zero and the
                // result is the IEEE sum of the signed zeros; a fused residual
                // does not say whether a product underflowed, which the
                // replay's range test decides.
                return if FUSED {
                    Verdict::Replay
                } else {
                    Verdict::Certified((sums[0] + sums[1]) + (sums[2] + sums[3]))
                };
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
                return Verdict::Fallback;
            }
            let (rounded, remainder) = two_sum(sum, tail);
            let result = rounded.abs();
            // `result` is positive and normal: one encoding below is its
            // predecessor, and the difference is exact (Sterbenz).
            let normal = result >= RESULT_MIN;
            if normal {
                let gap = result - f64::from_bits(result.to_bits() - 1);
                let count = terms as f64 + 16.0;
                let bound = ((count * count) * BOUND_SCALE) * magnitude;
                if remainder.abs() + bound <= gap * NEAR {
                    return Verdict::Certified(rounded);
                }
            }
            // A zero tail is what an exact sum leaves (every error zero), and
            // costs nothing to test; short inputs replay regardless.
            if tail == 0.0 || terms <= SHORT {
                Verdict::Replay
            } else {
                Verdict::Fallback
            }
        }
    }

    impl Lanes {
        /// The lanes' total as `value + tail` with a bound on its distance
        /// from the exact sum, or `None` under the first pass's fallback
        /// conditions (a NaN or infinity, `P̃ > HIGH`, an inexact Dekker
        /// residual, or a tail beyond `HIGH`). `value + tail = S + q` exactly,
        /// so the distance is `|τ - q| ≤ (n + 16)²·u²·(1 + 2^-16)·P̃`, plus
        /// `n·Q` for fused residuals (see "Residuals below LOW"); the bound
        /// returned is `2·(n + 16)²·u²·P̃`, whose factor two covers the
        /// roundings of computing it, plus `2^-1000 ≥ n·Q` for fused
        /// residuals.
        #[inline(always)]
        fn parts<const FUSED: bool>(self, terms: usize) -> Option<(f64, f64, f64)> {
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
            let mut tail = (tails[0] + tails[1]) + (tails[2] + tails[3]);
            let mut sum = sums[0];
            for &lane in &sums[1..] {
                let (next, error) = two_sum(sum, lane);
                sum = next;
                tail += error;
            }
            // NaN fails the comparison.
            let finite = tail.abs() <= HIGH;
            if !finite {
                return None;
            }
            let (mut value, remainder) = two_sum(sum, tail);
            if value == 0.0 && sum == 0.0 {
                // Both zero, so the tail is too: an exact zero, where `sum`
                // keeps the IEEE sign of the lanes (`-0` only when every term
                // is a negative zero) that a `+0` tail would overwrite. The
                // rule of `Replay::finish`.
                value = sum;
            }
            let count = terms as f64 + 16.0;
            let mut bound = ((count * count) * BOUND_SCALE) * magnitude;
            if FUSED {
                // `n·Q ≤ 2^-1042` for `n ≤ 2^32`, covered by a normal
                // constant: arithmetic on subnormals costs a microcode assist
                // on x86.
                bound += FUSED_SLACK;
            }
            Some((value, remainder, bound))
        }
    }

    /// The error-free replay: the same lanes and two-sums as [`Lanes`], with
    /// the tails summed by two-sum as well and every error tracked.
    ///
    /// When every product's residual is exact (the range test, for both
    /// residuals) and every two-sum of the tails is exact, the computed tail
    /// `q` is the exact `τ`, so `x = S + q` exactly and `fl(S + q)` is `x`
    /// rounded once, correctly, subnormal results and ties included. Otherwise
    /// it returns `None`. No two-sum overflows under the first pass's
    /// `P̃ ≤ HIGH`; a NaN or infinity in a split or residual fails `== 0`.
    struct Replay {
        sums: [f64; LANES],
        tails: [f64; LANES],
        exact: [bool; LANES],
    }

    impl Replay {
        const fn new() -> Self {
            Self {
                sums: [-0.0; LANES],
                tails: [0.0; LANES],
                exact: [true; LANES],
            }
        }

        /// Add the terms `hₖ + lₖ`, one per lane, `exact` saying whether each
        /// residual `lₖ` is exact. The lane's error `e` and then `lₖ` enter
        /// its tail by two-sum; any nonzero error of those clears the lane's
        /// flag (a NaN or infinity compares unequal to zero).
        #[inline(always)]
        #[expect(
            clippy::needless_bitwise_bool,
            reason = "the lanes' exactness tests combine without branches"
        )]
        fn push(&mut self, h: [f64; LANES], l: [f64; LANES], exact: [bool; LANES]) {
            for lane in 0..LANES {
                let (sum, error) = two_sum(self.sums[lane], h[lane]);
                self.sums[lane] = sum;
                let (tail, first) = two_sum(self.tails[lane], error);
                let (tail, second) = two_sum(tail, l[lane]);
                self.tails[lane] = tail;
                self.exact[lane] &= exact[lane] & (first == 0.0) & (second == 0.0);
            }
        }

        /// Add the products `aₖ·bₖ`, one per lane. Both residuals take the
        /// range test here: a fused residual within `Q` of exact is not exact.
        #[inline(always)]
        #[expect(
            clippy::needless_bitwise_bool,
            reason = "the range test combines comparisons without branches"
        )]
        fn products<const FUSED: bool>(&mut self, a: [f64; LANES], b: [f64; LANES]) {
            let h: [f64; LANES] = core::array::from_fn(|lane| a[lane] * b[lane]);
            let l = core::array::from_fn(|lane| residual::<FUSED>(a[lane], b[lane], h[lane]));
            let exact = core::array::from_fn(|lane| {
                (h[lane].abs() >= LOW) | (a[lane] == 0.0) | (b[lane] == 0.0)
            });
            self.push(h, l, exact);
        }

        /// `fl(S + q)` when every error was tracked exactly, else `None`. The
        /// lanes combine as in [`Lanes::finish`], each combining two-sum's
        /// error entering the tail by two-sum as well.
        #[inline(always)]
        #[expect(
            clippy::needless_bitwise_bool,
            reason = "the exactness tests combine without branches"
        )]
        fn finish(self) -> Option<f64> {
            let Self { sums, tails, exact } = self;
            let mut exact = exact[0] & exact[1] & exact[2] & exact[3];
            let (mut sum, mut tail) = (sums[0], tails[0]);
            for lane in 1..LANES {
                let (next, error) = two_sum(sum, sums[lane]);
                sum = next;
                let (next, first) = two_sum(tail, tails[lane]);
                let (next, second) = two_sum(next, error);
                tail = next;
                exact &= (first == 0.0) & (second == 0.0);
            }
            if !exact {
                return None;
            }
            let rounded = sum + tail;
            // An exact zero total: `S` is `-0` exactly when every term is a
            // negative zero (the lanes start at `-0`, and IEEE addition gives
            // `-0` only for two of them), which is the accumulator's rule;
            // any other exact cancellation is `+0`, as `S + q` gives it.
            Some(if rounded == 0.0 && sum == 0.0 {
                sum
            } else {
                rounded
            })
        }
    }

    /// Whether `a·b`, both factors nonzero, lies below `LOW`, decided from the
    /// exponent fields alone: `|a| < 2^(max(eₐ, 1) - 1022)` for the biased
    /// field `eₐ` (subnormals included), so `max(eₐ, 1) + max(e_b, 1) ≤ 1076`
    /// gives `|a·b| < 2^-968`. Such a product fails the replay's range test;
    /// testing it in integers first skips the replay's multiplications, whose
    /// underflowing results cost a microcode assist each on x86.
    #[inline(always)]
    fn underflows(a: f64, b: f64) -> bool {
        let field = |value: f64| ((value.to_bits() >> 52) & 0x7FF).max(1);
        a != 0.0 && b != 0.0 && field(a) + field(b) <= 1076
    }

    /// The replayed `Σ left[i]·right[i]`, exact, or `None`.
    ///
    /// Out of line, so that the first pass stays small; on `x86_64` without
    /// a compile-time FMA, fused residuals run in a copy compiled with FMA,
    /// after the same runtime detection as [`certified_dot`].
    #[inline(always)]
    fn replay_dot<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<f64> {
        #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
        if FUSED && std::is_x86_feature_detected!("fma") {
            // SAFETY: the running CPU supports FMA, the only feature enabled.
            return unsafe { replay_fused_x86(left, right) };
        }
        replay_out_of_line::<FUSED>(left, right)
    }

    /// [`replay`] compiled with FMA.
    ///
    /// # Safety
    /// The running CPU must support FMA.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
    #[target_feature(enable = "fma")]
    #[inline(never)]
    unsafe fn replay_fused_x86(left: &[f64], right: &[f64]) -> Option<f64> {
        replay::<true>(left, right)
    }

    /// [`replay`] with the crate's own target features.
    #[inline(never)]
    fn replay_out_of_line<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<f64> {
        replay::<FUSED>(left, right)
    }

    /// The error-free replay of `Σ left[i]·right[i]`.
    #[inline(always)]
    fn replay<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<f64> {
        if FUSED && left.iter().zip(right).any(|(&a, &b)| underflows(a, b)) {
            return None;
        }
        let mut replay = Replay::new();
        let (left_chunks, left_rest) = left.as_chunks::<LANES>();
        let (right_chunks, right_rest) = right.as_chunks::<LANES>();
        for (&a, &b) in left_chunks.iter().zip(right_chunks) {
            replay.products::<FUSED>(a, b);
        }
        if !left_rest.is_empty() {
            replay.products::<FUSED>(padded(left_rest, -0.0), padded(right_rest, 0.0));
        }
        replay.finish()
    }

    /// The replayed `Σ values[i]`, exact, or `None`.
    #[inline(never)]
    fn replay_sum(values: &[f64]) -> Option<f64> {
        let mut replay = Replay::new();
        let (chunks, rest) = values.as_chunks::<LANES>();
        for &chunk in chunks {
            replay.push(chunk, [0.0; LANES], [true; LANES]);
        }
        if !rest.is_empty() {
            replay.push(padded(rest, -0.0), [0.0; LANES], [true; LANES]);
        }
        replay.finish()
    }

    /// The certified `Σ left[i]·right[i]`, or `None`. Equal, nonzero lengths.
    #[inline(always)]
    fn dot<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<f64> {
        if too_long(left.len()) {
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
            lanes.products::<FUSED>(padded(left_rest, -0.0), padded(right_rest, 0.0));
        }
        match lanes.finish::<FUSED>(left.len()) {
            Verdict::Certified(result) => Some(result),
            Verdict::Replay => replay_dot::<FUSED>(left, right),
            Verdict::Fallback => None,
        }
    }

    /// The certified `Σ values[i]`, or `None`. A nonzero length.
    #[inline]
    pub(in crate::impls) fn sum(values: &[f64]) -> Option<f64> {
        if too_long(values.len()) {
            return None;
        }
        let mut lanes = Lanes::new();
        let (chunks, rest) = values.as_chunks::<LANES>();
        for &chunk in chunks {
            lanes.push::<false>(chunk, [0.0; LANES]);
        }
        if !rest.is_empty() {
            // Padded with `-0`, the identity of IEEE addition.
            lanes.push::<false>(padded(rest, -0.0), [0.0; LANES]);
        }
        match lanes.finish::<false>(values.len()) {
            Verdict::Certified(result) => Some(result),
            Verdict::Replay => replay_sum(values),
            Verdict::Fallback => None,
        }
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

    /// `Σ left[i]·right[i]` as `(value, tail, bound)` from the first pass of
    /// [`dot`], or `None` where that pass falls back. Equal lengths.
    #[inline(always)]
    fn dot_parts<const FUSED: bool>(left: &[f64], right: &[f64]) -> Option<(f64, f64, f64)> {
        if too_long(left.len()) {
            return None;
        }
        let mut lanes = Lanes::new();
        let (left_chunks, left_rest) = left.as_chunks::<LANES>();
        let (right_chunks, right_rest) = right.as_chunks::<LANES>();
        for (&a, &b) in left_chunks.iter().zip(right_chunks) {
            lanes.products::<FUSED>(a, b);
        }
        if !left_rest.is_empty() {
            lanes.products::<FUSED>(padded(left_rest, -0.0), padded(right_rest, 0.0));
        }
        lanes.parts::<FUSED>(left.len())
    }

    /// The compensated dot product with hardware fused multiply-add residuals.
    #[cfg(all(feature = "std", any(target_feature = "fma", target_arch = "aarch64")))]
    #[inline]
    pub(in crate::impls) fn compensated_dot(
        left: &[f64],
        right: &[f64],
    ) -> Option<(f64, f64, f64)> {
        dot_parts::<true>(left, right)
    }

    /// The compensated dot product, with fused multiply-add residuals when
    /// the running CPU has them.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
    #[inline]
    pub(in crate::impls) fn compensated_dot(
        left: &[f64],
        right: &[f64],
    ) -> Option<(f64, f64, f64)> {
        if std::is_x86_feature_detected!("fma") {
            // SAFETY: the running CPU supports FMA, the only feature enabled.
            unsafe { compensated_dot_x86(left, right) }
        } else {
            dot_parts::<false>(left, right)
        }
    }

    /// [`dot_parts`] compiled with FMA.
    ///
    /// # Safety
    /// The running CPU must support FMA.
    #[cfg(all(feature = "std", target_arch = "x86_64", not(target_feature = "fma")))]
    #[target_feature(enable = "fma")]
    unsafe fn compensated_dot_x86(left: &[f64], right: &[f64]) -> Option<(f64, f64, f64)> {
        dot_parts::<true>(left, right)
    }

    /// The compensated dot product with Veltkamp residuals.
    #[cfg(not(all(
        feature = "std",
        any(
            target_feature = "fma",
            target_arch = "aarch64",
            target_arch = "x86_64"
        )
    )))]
    #[inline]
    pub(in crate::impls) fn compensated_dot(
        left: &[f64],
        right: &[f64],
    ) -> Option<(f64, f64, f64)> {
        dot_parts::<false>(left, right)
    }

    /// Both residual strategies, for the tests.
    #[cfg(test)]
    pub(in crate::impls) fn compensated_dot_with<const FUSED: bool>(
        left: &[f64],
        right: &[f64],
    ) -> Option<(f64, f64, f64)> {
        dot_parts::<FUSED>(left, right)
    }
}

pub(super) mod binary32 {
    //! `f32` dot products and sums, through exact `f64` products.

    use super::{padded, too_long, two_sum, Verdict, LANES, SHORT};

    /// `2·u = 2^-52`, the `f64` sum's bound per term.
    const BOUND_SCALE: f64 = f64::EPSILON;
    /// `1/2 - 2^-52`.
    const NEAR: f64 = 0.5 - f64::EPSILON;
    /// `2^-150`, half the least `f32` subnormal: every `|x|` up to it rounds
    /// to a zero.
    const HALF_TINY: f64 = f64::from_bits((1023 - 150) << 52);
    /// `1 + 2^-51` and `1 - 2^-50`: margins that cover the roundings of the
    /// bound and of `|S| + bound` (each at most `u` relative).
    const ABOVE: f64 = 1.0 + 2.0 * f64::EPSILON;
    const BELOW: f64 = 1.0 - 4.0 * f64::EPSILON;

    /// Twice the lanes of the `f64` kernel: each step is one addition.
    const WIDE: usize = 2 * LANES;

    /// Sum the exact `f64` terms in lanes, then certify the `f32` rounding.
    #[inline(always)]
    #[expect(
        clippy::needless_bitwise_bool,
        reason = "both range comparisons are cheap and evaluated without a branch"
    )]
    fn certify(terms: usize, sums: [f64; WIDE], magnitudes: [f64; WIDE]) -> Verdict<f32> {
        let total = |lanes: [f64; WIDE]| {
            ((lanes[0] + lanes[1]) + (lanes[2] + lanes[3]))
                + ((lanes[4] + lanes[5]) + (lanes[6] + lanes[7]))
        };
        let (sum, magnitude) = (total(sums), total(magnitudes));
        // NaN fails the comparison; finite `f32` terms never overflow `f64`.
        let finite = magnitude <= f64::MAX;
        if !finite {
            return Verdict::Fallback;
        }
        if magnitude == 0.0 {
            // Every term is an exact zero: the IEEE sum of signed zeros.
            return Verdict::Certified(sum as f32);
        }
        let rounded = sum as f32;
        let result = rounded.abs();
        let bound = ((terms as f64 + 8.0) * BOUND_SCALE) * magnitude;
        // A short input holds at most one term per lane.
        const { assert!(SHORT <= WIDE) };
        if (result > 0.0) & (result <= f32::MAX) {
            // The gap below `result` in `f32`, the least subnormal for a
            // subnormal `result`; both values and their difference are exact
            // in `f64`.
            let gap = f64::from(result) - f64::from(f32::from_bits(result.to_bits() - 1));
            let distance = (sum - f64::from(rounded)).abs();
            if distance + bound <= gap * NEAR {
                return Verdict::Certified(rounded);
            }
        } else if result == 0.0 {
            // `|x - S| ≤ E` with `E` below the computed `bound·(1 + u)`. When
            // `|S| > E` the total is nonzero with the sign of `S`, and when
            // `|S| + E ≤ 2^-150` it rounds to the zero of that sign, which is
            // `rounded`. The margins absorb the roundings of the tests.
            let magnitude = sum.abs();
            if (magnitude > bound * ABOVE) & (magnitude + bound <= HALF_TINY * BELOW) {
                return Verdict::Certified(rounded);
            }
            // An exact zero total, or too close to call: a short input takes
            // the tree test below, a longer one the replay.
            if terms > SHORT {
                return Verdict::Replay;
            }
        } else {
            return Verdict::Fallback;
        }
        if terms <= SHORT {
            // At most one term per lane: each lane holds its term exactly,
            // so `S = x` when every addition of the tree was exact.
            let exact = tree_is_exact(sums);
            if exact {
                Verdict::Certified(rounded)
            } else {
                Verdict::Fallback
            }
        } else {
            Verdict::Fallback
        }
    }

    /// Whether each addition of the sum's tree was exact: each node's
    /// two-sum error is independent of the others.
    #[inline(always)]
    fn tree_is_exact(sums: [f64; WIDE]) -> bool {
        // The nodes of `certify`'s tree, recomputed: the same additions give
        // the same values.
        let pairs: [f64; 4] = core::array::from_fn(|k| sums[2 * k] + sums[2 * k + 1]);
        let quads = [pairs[0] + pairs[1], pairs[2] + pairs[3]];
        let sum = quads[0] + quads[1];
        let error = |a: f64, b: f64, s: f64| {
            let b_virtual = s - a;
            let a_virtual = s - b_virtual;
            (a - a_virtual) + (b - b_virtual)
        };
        let mut exact = error(quads[0], quads[1], sum) == 0.0;
        for k in 0..2 {
            exact &= error(pairs[2 * k], pairs[2 * k + 1], quads[k]) == 0.0;
        }
        for k in 0..4 {
            exact &= error(sums[2 * k], sums[2 * k + 1], pairs[k]) == 0.0;
        }
        exact
    }

    /// The error-free replay: the same lanes as the first pass, by two-sum.
    /// When every two-sum's error is zero, `S` is the exact `x` and `S as f32`
    /// its one rounding (signed zeros by the IEEE rule, as the lanes start at
    /// `-0`); otherwise `None`. Finite `f32` products never overflow `f64`.
    #[inline(never)]
    fn replay<const DOT: bool>(left: &[f32], right: &[f32]) -> Option<f32> {
        let mut sums = [-0.0; WIDE];
        let mut exact = [true; WIDE];
        let mut add = |terms: [f64; WIDE]| {
            for lane in 0..WIDE {
                let (sum, error) = two_sum(sums[lane], terms[lane]);
                sums[lane] = sum;
                exact[lane] &= error == 0.0;
            }
        };
        // A sum's "products" are its values times one.
        let product = |a: f32, b: f32| {
            if DOT {
                f64::from(a) * f64::from(b)
            } else {
                f64::from(a)
            }
        };
        let (left_chunks, left_rest) = left.as_chunks::<WIDE>();
        let right_chunks = if DOT {
            right.as_chunks::<WIDE>().0
        } else {
            left_chunks
        };
        for (a, b) in left_chunks.iter().zip(right_chunks) {
            add(core::array::from_fn(|lane| product(a[lane], b[lane])));
        }
        if !left_rest.is_empty() {
            // Padded with `-0`, the identity of IEEE addition.
            let a: [f32; WIDE] = padded(left_rest, -0.0);
            let b: [f32; WIDE] = if DOT {
                padded(right.as_chunks::<WIDE>().1, 0.0)
            } else {
                a
            };
            add(core::array::from_fn(|lane| product(a[lane], b[lane])));
        }
        // The first pass's tree, each addition tested.
        let mut exact = exact.iter().all(|&exact| exact);
        let mut width = WIDE;
        while width > 1 {
            width /= 2;
            for lane in 0..width {
                let (sum, error) = two_sum(sums[2 * lane], sums[2 * lane + 1]);
                sums[lane] = sum;
                exact &= error == 0.0;
            }
        }
        exact.then_some(sums[0] as f32)
    }

    /// The certified `Σ left[i]·right[i]`, or `None`. Equal, nonzero lengths.
    #[inline]
    pub(in crate::impls) fn certified_dot(left: &[f32], right: &[f32]) -> Option<f32> {
        if too_long(left.len()) {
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
        match certify(left.len(), sums, magnitudes) {
            Verdict::Certified(result) => Some(result),
            Verdict::Replay => replay::<true>(left, right),
            Verdict::Fallback => None,
        }
    }

    /// `Σ left[i]·right[i]` as `(value, tail, bound)`: the exact `f64`
    /// products summed in lanes to `S` with `|S - x| ≤ 2·(n + 8)·u·P̃`, then
    /// `value = S as f32` and `tail` the `f32` rounding of `S - value` (exact
    /// in `f64`, as `value` lies within a factor two of `S` or is zero). The
    /// bound adds the tail's rounding, at most `2^-24·|tail|` or half the
    /// least subnormal, with margins for its own roundings. `None` when `S`,
    /// `value` or the bound is not finite in `f32`. Equal lengths.
    #[inline]
    pub(in crate::impls) fn compensated_dot(
        left: &[f32],
        right: &[f32],
    ) -> Option<(f32, f32, f32)> {
        if too_long(left.len()) {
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
        let value = sum as f32;
        if !value.is_finite() {
            return None;
        }
        let difference = sum - f64::from(value);
        let tail = difference as f32;
        let bound = ((left.len() as f64 + 9.0) * BOUND_SCALE) * magnitude
            + (difference - f64::from(tail)).abs() * ABOVE;
        // Rounded up to `f32`, so the `f32` bound is never below the `f64` one;
        // one beyond `f32` leaves the row to the exact path.
        let mut rounded = bound as f32;
        if f64::from(rounded) < bound {
            rounded = rounded.next_up();
        }
        rounded.is_finite().then_some((value, tail, rounded))
    }

    /// The certified `Σ values[i]`, or `None`. A nonzero length.
    #[inline]
    pub(in crate::impls) fn sum(values: &[f32]) -> Option<f32> {
        if too_long(values.len()) {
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
        match certify(values.len(), sums, magnitudes) {
            Verdict::Certified(result) => Some(result),
            Verdict::Replay => replay::<false>(values, values),
            Verdict::Fallback => None,
        }
    }
}

#[cfg(test)]
mod tests;

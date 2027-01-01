# Changelog

All notable changes to Eunomia are documented here.

## [Unreleased]

## [0.14.8] - 2027-01-01

### Fixed

- [patch] Round DoubleWord fused product sums, differences, scalar FMAs, dots
  and sums from the exact total, including cancellation across the subnormal
  boundary (#407, leto#684).

## [0.14.7] - 2026-12-31

### Performance

- [patch] Optimize the established exact-zero carried-power-product tail through
  sign and nonfinite classification only, without evaluating additional powers
  or normalizing carried values. Keep the ordinary inlined path unchanged;
  preserve signed zeros, nonfinite and exponent-overflow behavior, iterator
  exhaustion, and existing zero-power normalization (#404; prometheus#130).

## [0.14.6] - 2026-12-31

### Fixed

- [patch] Fixed non-termination in `BigFloat::tanh`, `Complex<BigFloat>::tan`, and `Complex<BigFloat>::tanh` near `EMAX` (`|x| >= 2^(EMAX - 1)`) by guarding non-finite inputs in `exp_raw`/`expm1_small_raw`/`sincos_raw` and avoiding `2x` overflow (#393).
- [patch] Fixed non-termination in `Complex<BigFloat>::pow` and `powi` on exact rounding midpoints (e.g. `(1 + 2^-27 i)^2` at 53 bits, `(3 + 4i)^1.5` at 3 bits) and overflow/underflow scales via scaled integer exponentiation and exact Gaussian-dyadic `BigInt` fallback (#393).
- [patch] Fixed `Complex<BigFloat>::pow` Ziv error certification when `Im(w * ln(z))` is close to a multiple of `π/2` (fixing ~180-bit inaccuracy at 256 bits on `2^(i·π/ln 2)`), and aligned `pow` special-value and signed-zero rules with GNU MPC 1.4.1 (#393).
- [patch] Fixed MPFR round-to-nearest-even underflow rounding at `EMIN - 1`, `BigFloat::asinh` underflow at `EMIN`, unclipped `sum_of_two_products` overflow cancellation in `Complex<BigFloat>` multiplication, C99 Annex G.5.1 `(±∞, ±∞) / finite` division, and extreme-ratio underflow/binade-midpoint rounding in `Complex<BigFloat>` `div` and `sqrt` (#393).

## [0.14.5] - 2026-12-31

### Added

- [minor] Added pure `#![no_std]` + `alloc` arbitrary-precision binary floating-point scalar `BigFloat` (`eunomia::bigfloat`, re-exported as `eunomia::BigFloat`) with runtime significand precision (`p >= 2`), IEEE 754 / GNU MPFR round-to-nearest-even arithmetic (`+`, `-`, `*`, `/`, `sqrt`), hex-float formatting/parsing, and correctly rounded real transcendentals (`pi`, `ln_2`, `exp`, `ln`, `sin`/`cos`/`tan`, `asin`/`acos`/`atan`/`atan2`, `sinh`/`cosh`/`tanh`, `asinh`/`acosh`/`atanh`) (#393).
- [minor] Added GNU MPC / C99 Annex G arbitrary-precision complex arithmetic on `Complex<BigFloat>` with shared runtime precision (`with_precision`, `from_re_im`, `precision`, `parts_precision`, `has_shared_precision`, `to_precision`), correctly rounded `+`, `-`, `*`, `/`, `exp`, `ln`, `sqrt`, `pow`/`powc`/`powf`/`powi`, `sin`/`cos`/`tan` and inverses, `sinh`/`cosh`/`tanh` and inverses, `abs`/`norm`/`norm_sqr`, `arg`, `conj`, and `proj`, verified bit-exact against GNU MPC 1.4.1 at 53, 113, and 256 bits across generic, Annex G signed-zero/branch-cut, and axis-aligned inputs (#393).

## [0.14.4] - 2026-12-31

### Fixed

- [patch] Raised `DoubleWord::is_normal` to `2^-968` (full 106-bit normal
  floor) so `carried_power_product` hands off to `CarriedProduct` before
  `DoubleWord` low-word/residual gradual underflow can silently truncate
  precision (#373).
- [patch] Fixed `DoubleWord::scale_binary` overflow canonicalization (`lo = 0.0`
  instead of `(±inf, ∓inf)` yielding `NaN`), `DoubleWord` multiplication
  signed-zero parity and overflow infinity handling (`(-0.0).powu(3) = -0.0`,
  no `NaN` on FMA overflow), and `DoubleWord::signum` / `binary_exponent`
  detection of non-finite `lo` words (#373).
- [patch] Rejected non-finite mismatches (finite vs `±∞`, `+∞` vs `-∞`) across
  all `Tol` variants in `CloseComparable` / `assert_close!` (fixing
  `Tol::eps_scaled` and `Tol::abs(f64::INFINITY)` falsely accepting `1.0` vs
  `+∞`) (#326).

## [0.14.3] - 2026-12-30

### Added

- [minor] Added `FloatElement::is_normal` across all floating-point formats
  (including exact encoded bit classification for `F16`, `Bf16`, `Bf8`, `Bf4`,
  `F8`, `F4`, and `DoubleWord`) and `FloatElement::powu` exposing the full
  `u32` unsigned integer power schedule (#373).
- [minor] Generalized the private exponent-carried power helper into public
  `CarriedFinite<T>` (checked `i64` binary exponent), `CarriedProduct<T>`
  (explicit zero/sign-parity/nonfinite/exponent-overflow contract), and
  allocation-free `carried_power_product` with normal-range fast-path fallback
  (#373, unblocks `prometheus#131`).

## [0.14.2] - 2026-12-30

### Added

- [minor] Added generic EFT helpers `two_sum_scalar` / `fast_two_sum_scalar`
  over any `FloatElement`, plus `EftScalar` and `two_prod_scalar` for `f32`,
  `f64`, `F32`, `F64`, `F16`, and `Bf16` (#391, unblocks `leto#640`).
- [minor] Added `Complex<T>::proj` implementing C99 Annex G Riemann-sphere
  projection with signed-zero preservation (#394).
- [minor] Added `Complex<T>::powc` for principal-branch complex-exponent
  powers with explicit `0^0` and branch-cut handling (#395).
- [minor] Implemented `FromStr` (`ParseComplexError`) for `Complex<T>` and
  `FromStr` for `F32`, `F64`, `F16`, and `Bf16` (#396).
- [minor] Added unified tolerance vocabulary `Tol`, `CloseTolerance`,
  `CloseComparable`, `CloseMismatch`, `assert_close!`, and
  `assert_slice_close!`, and migrated `tests/float_special/fixtures.rs` (#326).

### Fixed

- [patch] `Display` for `Complex<T>` now emits negative imaginary signs once
  (`3-5i` instead of `3+-5i`), matching `FromStr` (#396).

## [0.14.1] - 2026-12-29

### Added

- [minor] Added algebraic `Field` and `OrderedField` traits (implemented for
  `f32`, `f64`, `F32`, `F64`, `DoubleWord`, `Rational`, and `Field` for
  `Complex32`/`Complex64`), plus `NumericElement`, `RealElement`,
  `FloatElement`, `RealField` (with 106-bit constants), `RelativeEq`,
  `Display`, and `From<f32|f64>` for `DoubleWord` (#381).
- [minor] Added `#![no_std]` + `alloc` arbitrary-precision `BigInt` and
  canonical reduced `Rational` in `eunomia::exact` with zero external
  dependencies, exact float import, correctly rounded `to_f64`/`to_f32`, and
  exact Hilbert H₅/H₈ and 6×6 Vandermonde solve tests (#382).
- [minor] Added `#![no_std]`, zero-allocation, zero-`unsafe` certified
  directed-rounding `Interval<f64|f32>` and explicit non-coercing
  `Uncertified<T>` marker for uncertified transcendentals in
  `eunomia::interval`, verified against exact `Rational` enclosures (#383).

### Fixed

- [patch] Upgraded `DoubleWord::add` to Hida–Li–Bailey's accurate double-word
  add so cancellation retains the full 106-bit residual (#381).

## [0.14.0] - 2026-12-29

### Breaking

- [major] Gated foreign `bytemuck::{Pod, Zeroable}` impls on Eunomia's scalar
  wrappers, `Complex<T>`, and `DoubleWord` behind a new default-on `bytemuck`
  feature (#387, E-026; supersedes #250). Consumers that disable default
  features now receive a runtime graph of only `eunomia` and `libm`.
- [major] Removed `FloatElement::default_epsilon`, which clashed with
  `RelativeEq::default_epsilon` on `f32`/`f64` under `use eunomia::*` and on
  generics bounded by both traits (#342).

### Migration

- `default-features = false` consumers that require foreign
  `bytemuck::{Pod, Zeroable}` impls on Eunomia types must opt in with
  `features = ["bytemuck"]`. Native `eunomia::Pod`, `eunomia::Zeroable`, and
  `eunomia::layout::*` remain available without the feature.
- Replace `FloatElement::default_epsilon()` calls with `RealField::EPSILON`
  (or `RelativeEq::default_epsilon()` when targeting `RelativeEq`).

## [0.13.18] - 2026-12-29

### Added

- [minor] Added `RealField::LN_10` and `RealField::MIN_POSITIVE` constants for
  `f32`, `f64`, `F32`, and `F64`, matching `core::f{32,64}::consts::LN_10` and
  `f{32,64}::MIN_POSITIVE` bit for bit (#386).
- [minor] Exposed public `#![no_std]` error-free transformations
  (`two_sum`, `fast_two_sum`, `two_prod` for `f64` and `*_f32` variants) and
  `#[repr(C)]` `Pod`/`Zeroable` `DoubleWord` in `eunomia::ops::eft`
  (re-exported at the crate root), unifying `traits/special/dw.rs` and
  `traits/float/root.rs` (#346, advances #381).

### Changed

- [patch] Moved `Complex::mul_correctly_rounded` into an
  `impl<T: FloatElement> Complex<T>` block, removing the unnecessary
  `Neg<Output = T>` bound so generic `FloatElement` code can call it directly
  (#368).
- [patch] Used single-instruction hardware FMA inside `native_fused`
  `exact_product!` when `std` and (`fma` or `aarch64`) are enabled, avoiding
  Veltkamp splits (#364). Measured on `aarch64-apple-darwin`:
  `fused_product_sum/f64_ordinary_zero_addend` 3.88 ns,
  `f64_quantile_opposite_sign` 7.51 ns, `f64_cancellation` 7.40 ns,
  `complex_product/exact_f64_ordinary` 5.40 ns.

### Fixed

- [patch] Default `FloatElement` transcendentals now evaluate in `f64` and
  narrow once via `from_f64` (round-to-odd for sub-`f32` formats), preventing
  double-rounding misses on reduced-precision types while preserving native
  `libm::*f` overrides on `f32`/`F32` (#345).
- [patch] Clarified `convert/odd.rs` exact-away-from-underflow docs and removed
  the unreachable `error.is_nan()` check in `odd_adjusted` (#346).

### Verified

- [patch] Executed `neon_f8_unpack_bit_matches_scalar_for_every_byte_and_phase`
  on `aarch64-apple-darwin` (Rust `1.97.0`): `subbyte_convert` passed 11/11
  tests (E-030).

## [0.13.16] - 2026-12-25

### Fixed

- [patch] `Complex::ln`, `log2`, `log10`, `ln_1p` and `powf` keep the relative accuracy of
  `ln|z|` near the unit circle (#327). It was formed by cancellation: `ln(1 + 1e-8i)` had the
  real part 0 in place of 5e-17, and `(1 + 1e-8i)^1e16` the magnitude 1 in place of
  1.6487. One kernel now sums `x² + y² - 1` from exact products. The largest errors found for
  `f64` are 2.2 ulp for `ln` and `log2`, 2.7 for `log10` and 3 for `ln_1p`. The real part of the logarithms in formats
  narrower than `f64` is evaluated there. So is `powf`, whose `f32` form takes 1.3 to
  1.6 times as long as before; `f32` `ln` takes 1.2 to 1.6 times as long.
- [patch] The `f64` and `f32` complex quotients no longer lose accuracy when their cross
  products cancel (#325). The error reached 7e5 ulp for `f64` and 540 ulp for `f32`. The
  `f64` quotient is now within 8 ulp for ordinary operands, with 5.2 the largest found, and
  the `f32` quotient is formed in `f64`. An `f64` quotient of random operands takes 10 to
  13 ns in place of 7 ns, and 18 to 20 ns when the products cancel mildly.

## [0.13.15] - 2026-12-24

### Fixed

- [patch] The complex square root keeps its smaller component. It came from
  `sqrt((|z| - |re|) / 2)`, which cancels: `sqrt(1 + 1e-9i)` had the imaginary
  part 0 in place of 5e-10. It is now `|im|` over twice the larger component.
  Both components are typically within 2 ulp of the `f64` root over the whole
  exponent range; the largest error found is 2.5 ulp. The scaling loops are gone: 13 ns in place of 72 ns
  for each `f64` root on operands between 1e-12 and 1e12. Every format narrower
  than `f64` now rounds an `f64` root once.

## [0.13.14] - 2026-12-23

### Added

- [patch] `scaled_exp(scale, exponent)` evaluates a scaled real exponential
  without prematurely rounding an out-of-range intermediate exponential
  (#374, #375). The monomorphized binary32/64 ordinary paths retain native
  arithmetic; the cold wide path shares the existing double-word,
  exponent-carried kernel. Reduced formats narrow once at the end. This is
  range-preserving approximate evaluation, not a universal correctly rounded
  transcendental. IEEE nonfinite and signed-zero handling and finite-only
  saturation follow the documented scalar contracts.
- [patch] Independent Decimal-oracle regressions cover 131,584 reduced-format
  input pairs, with additional native binary32/64 range and exceptional-value
  tests. Paired optimized allocation measurements recorded zero attempted
  requests and requested bytes in the six sampled profiles.

## [0.13.13] - 2026-12-22

### Added

- [patch] Distribution kernels as provided methods on `FloatElement`, for
  Tyche's distribution functions (every density of the normal, gamma,
  chi-square, exponential, Poisson, beta, Student t, F and binomial
  distributions, the normal quantile and far normal tails); see
  `docs/design/distribution-kernels.md`.
  - `gamma_p_derivative(x)`, `ibeta_derivative(b, x)`: the gamma and beta
    densities `x^(a-1) e^-x / Gamma(a)` and `x^(a-1) (1-x)^(b-1) / B(a, b)`
    (Boost.Math names), from the double-word exponents and prefactors of the
    incomplete functions; nothing overflows or underflows before the result
    does, and a subnormal `x` is as accurate as a normal one.
  - `ln_gamma_p_derivative(x)`, `ln_ibeta_derivative(b, x)`: their
    logarithms, finite where the density itself underflows or overflows.
  - `erfcx()`: `e^(x^2) erfc(x)` for every `x`, from fitted polynomials on
    six pieces of `[0, 4)` and in `1/x^2` beyond (Johnson's Faddeeva
    structure), `2 e^(x^2) - erfcx(-x)` below 0.
  - `erf_inv()`, `erfc_inv()`: fitted polynomials in `p^2` in the central
    region, and AS 241's tail estimate refined by one Halley step written
    through `erfcx` and `ln q + w^2` as a double word, exact down to the
    least subnormal `q`.
  - Measured against 50-digit mpmath references at exact binary inputs (the
    fixtures, 20 000 further random points per function and two review
    sweeps of about 130 000 per family together): the densities within 2.55
    ulps (2.37 with one beta parameter below 10, 1.96 for the gamma density)
    and their logarithms within 2.25 (ulps, or units of `2^-53` absolute
    where the logarithm is below 1); `erfcx` within 0.78 ulps from 0 up and
    1.82 below 0; `erf_inv` and `erfc_inv` within 1.50 ulps (0.81 in the
    tails, 0.50 for subnormal `q`). Timings: densities 164
    to 176 ns (gamma) and 346 to 405 ns (beta), logarithms 118 to 476 ns,
    `erfcx` 6.6 to 19 ns, the inverses 23 to 32 ns centrally and 149 to 223
    ns in the tails. No allocation.

### Changed

- [patch] The incomplete beta function's `basym` expansion takes its
  `erfcx` factor from the new `erfcx` (within 0.78 ulps, was up to about
  2): its fixtures' maxima fell from 2.90 to 2.10 ulps (`ibeta`, both
  parameters above 1000) and from 3.80 to 2.61 (`ibetac`, skewed pairs);
  nothing else changed.

## [0.13.12] - 2026-12-21

### Added

- [patch] Regularized incomplete gamma and beta functions and their inverses
  as provided methods on `FloatElement`, for Tyche's distribution functions
  (normal, gamma and chi-square, Poisson, beta, Student t, F and binomial
  CDFs, survival functions and quantiles); see
  `docs/design/incomplete-gamma-beta.md`.
  - `ln_beta(b)`: `ln B(a, b)`, accurate when one argument is large
    (`ln Gamma(b) - ln Gamma(a + b)` is never formed).
  - `gamma_p(x)`, `gamma_q(x)`: `P(a, x)` and `Q(a, x)`, each accurate in its
    own tail. Power series, Legendre's continued fraction, Temme's small-`a`
    form and Temme's uniform expansion for `a > 20` near the transition, so
    the work stays bounded for `a` up to `1e8` and beyond.
  - `ibeta(b, x)`, `ibetac(b, x)`: `I_x(a, b)` and `1 - I_x(a, b)`, each
    accurate in its own tail, by the `BRATIO` (TOMS 708) expansions with
    Temme's asymptotic expansion for large `a` and `b`.
  - `gamma_p_inv(p)`, `gamma_q_inv(q)`, `ibeta_inv(b, p)`, `ibetac_inv(b, q)`:
    Halley's method on the logarithm of the smaller tail from
    Wilson-Hilferty, power-form and Cephes `incbi` estimates, accurate for
    tail probabilities down to the smallest normal numbers. Where the
    distribution is narrower than the spacing of its root the leading-order
    normal deviate places the root (Newton on the exponent, on its
    logarithm and on the deviate, safeguarded so that skewed pairs converge
    in a few exponent evaluations), and the nearer of two doubles is chosen;
    for vanishing parameters steps of hundreds in `ln x` are taken through
    `exp`, a root below the subnormal range is 0, and a bracket open at 0
    descends by squaring factors, so no input approaches the step cap.
  - The prefactors `x^a e^-x / Gamma(a)` and `x^a y^b / B(a, b)` come from a
    double-word exponent, so deep tails near `1e-300` stay within a few ulps
    rather than losing the hundreds an exponent near 700 would cost; the
    gamma prefactor and the large-parameter beta prefactor are double words
    themselves, rounded once with the sum or fraction they multiply.
    `apser` (a parameter below `2.2e-16` times the other) keeps the second
    order in that parameter, with `ln x + psi(b)` as a double word, and
    parameters whose sum overflows give the distribution's step; the
    error-free products keep an exact residual for factors up to
    `f64::MAX`, so results near the mean of parameters from `1e299` up do
    not depend on the `fma` target feature. `a - (a + b) x` is formed from
    whichever of `x` and `1 - x` is exact, with exact products, so that a
    skewed pair (`b/a` up to `1e250`) keeps its tail near the mean, and the
    side of `(a + b) x` that can be tiny comes from exact products too, so
    deep tails keep full accuracy. A subnormal `x` does as well: its
    products and logarithms (and those of `nu y` in `bgrat`) come from the
    exact input scaled by `2^600`, and `bgrat` folds its prefactor into its
    terms rather than returning early where `b z` underflows (which also
    corrects some normal `x` near the bottom of the range with a small
    parameter). Neither
    tail is formed as `1 -` a value much above 1/2 for `min(a, b) <= 1`, or
    above `1 - 1/e` for `a, b > 1`.
    Measured against 50-digit mpmath references at exact binary inputs, on
    the fixtures and on 72 000 gamma, 96 600 beta, 16 000 `apser` and
    80 000 `ln_beta` random points, 1200 skewed beta points near the mean
    (`b/a` from `1e15` to `1e250`, quadrature references), 2000 with a
    parameter from `1e-300` to `1e-3`, 5550 at subnormal `x`, and 2500
    inverse targets and 240 with subnormal roots: at most 2.73 ulps for `P`
    and 3.70 for `Q`, 6.45 for `I_x` and 6.07 for `1 - I_x` (worst with a
    parameter below 1), 5.24 and 5.38 for skewed pairs (`basym`, including
    mirrored points found in review), 1.68 in the `apser` region, 4.58 and
    3.88 at subnormal `x` (subnormal results within 2.99 units of the least
    subnormal), `ln_beta` within 2.44 ulps (1.94 units of `2^-53` near its
    zeros), roots within 3.27 (gamma) and 3.91 (beta) ulps scaled by their
    conditioning (subnormal roots within 2.02 units of the least subnormal
    so scaled) and correctly rounded where the distribution is narrower
    than the spacing of the root (400 skewed narrow targets included);
    `f32` results within 0.495 `f32` ulps (the tests assert half an ulp
    plus `1e-6` for the `f64` error). These are measured maxima, not
    derived bounds; the design note states, in the same order, 4, 5, 8, 8,
    7 and 7, 3, 6 and 5 (4 units for subnormal results), 4 (3 near the
    zeros), 5 and 5 (4 units for subnormal roots) as the values a fresh
    sweep is unlikely to exceed.
  - `f64` and `F64` evaluate natively; `f32`, `F32` and the reduced formats
    widen exactly, evaluate in `f64` and round once.
  - Release `f64` timings (x86-64, no `fma` target feature): forward gamma
    200 to 570 ns, forward beta 140 ns to 1.3 us (`apser` 280 to 540 ns),
    `ln_beta` 88 to 145 ns, inverses 0.26 to 3.3 us (skewed narrow roots
    2.7 to 6.2 us, a parameter near `1e-300` 7.7 to 20 us). No allocation;
    every loop has a cap and a measured worst case (the gamma fraction's
    depth, at most 112, is known in advance; 113 terms for the beta series,
    17 tail evaluations for an inverse on the unit test's sweep and 19 on
    three ten times as large, at most 10 exponent evaluations for one root
    of a distribution narrower than its roots' spacing).

### Changed

- [patch] The exact complex product kernel scopes its `needless_bitwise_bool`
  lint exemption to the two certificate functions that need it, as
  `#[expect]`, instead of a module-wide `#![allow]` that also exempted
  `manual_range_contains`, which nothing there triggers.

### Fixed

- [patch] `native_dot` compiles again on 32-bit targets such as
  `wasm32-unknown-unknown`: its term limit `MAX_TERMS = 2^32` is a `u64`
  checked through `too_long`, so it no longer overflows a 32-bit `usize`
  (broken since 0.13.9). CI now checks eunomia for wasm32.

## [0.13.11] - 2026-12-21

### Added

- [patch] `RealField::compensated_dot` and `CompensatedDot`: a dot product as
  the unevaluated sum `value + tail` with a rigorous bound on its distance
  from the exact value. It is the first pass of `fused_dot`'s certified
  kernel (`Dot2` for `f64` and `F64`, exact `f64` products for `f32` and
  `F32`) handed back instead of certified, so ill-conditioned rows cost one
  pass instead of the long accumulator: about 20 ns at 16 terms and 0.8 µs
  at 1024 for `f64`, where `fused_dot` on `GenDot` data with condition
  number about 2^100 takes 0.13 µs and 5 µs. Where that pass cannot run the
  value and the tail are the correctly rounded dot and remainder, from the
  accumulator directly. Callers can certify a correct rounding from it (when
  `|tail| + bound` is inside half the gap at `value`) or carry the double
  word into a following contraction, which is how Tyche's dense `J C Jᵀ`
  gets correct rounding in `O(m n² + m² n)`. Unlike `fused_dot`, the `f64`
  and `F64` results depend on whether fused multiply-add is used (the CPU
  has it and `std` is enabled); with it the bound
  includes a constant `2^-1000` (a normal number, since subnormal arithmetic
  costs a microcode assist on x86) covering residuals that underflow.

## [0.13.10] - 2026-12-21

### Changed

- [patch] `RealElement::fused_dot` and `fused_sum` no longer pay a fixed cost
  of 50 to 130 ns on short rows, exact zeros and exact cancellations; results
  are unchanged bit for bit and there is no API change.
  - The exact long accumulator first works in a narrow window of 16 limbs for
    `f64` (14 for `f32`, 13 for bfloat16) placed where the terms are. When a
    term does not fit, the window moves, or hands its limbs to the full
    accumulator, which takes the rest. That removes zeroing two 1080-byte
    banks per call. Differentially tested against the full accumulator alone
    on 36,000 random inputs, wide spans, carries into the headroom, rebases
    and spills included.
  - When the a-posteriori bound cannot place the rounding, an error-free
    replay checks whether the lanes' sum was exact. It covers exact zeros
    (with the IEEE signed-zero rule), `[2⁵³, 1, -2⁵³]·[1, 1, 1]`-style
    cancellations and ties, all rounded once as before, without the
    accumulator. It runs for inputs of up to 8 terms, and on longer ones
    only when a free test says the sum may be exact.
  - `f32` totals below half the least subnormal are certified to their signed
    zero by the bound.
  - The short tail of the `f64` kernel no longer stalls on store forwarding,
    which cost about 15 ns on 1- and 3-term inputs.
  - A product that underflows with nonzero factors is detected from its
    exponent fields before the replay.
  Release, x86-64 with FMA detected, `f64`, against 0.13.9:
  - `[1, 2, 3]·[4, 5, 6]`: 28 to 11 ns.
  - An exact zero of 3 terms: 119 to 29 ns; of 8 terms, 143 to 34 ns.
  - `[2⁵³, 1, -2⁵³]·[1, 1, 1]`: 78 to 32 ns.
  - An underflowing product among 3 terms: 97 to 31 ns.
  - `n = 1024`: 0.96 to 0.81 µs well-conditioned, 5.2 to 5.0 µs on `GenDot`
    data of condition 2¹⁰⁰.
  For `f32`, an exact zero of 3 terms goes from 37 to 11 ns.

## [0.13.9] - 2026-12-21

### Added

- [patch] `RealElement::fused_dot` and `RealElement::fused_sum`: the exact
  value of `Σ left[i]·right[i]` (or `Σ values[i]`) over any number of terms,
  rounded once to nearest-even, so the result is independent of term order,
  cancellation keeps its residual (`[2⁵³, 1, -2⁵³]·[1, 1, 1]` is `1`, not `0`),
  and products or partial sums that overflow or underflow alone do not affect
  a representable total. IEEE 754 special values (NaN for a NaN term, `0·∞` or
  opposing infinities), the IEEE signed-zero sum for all-zero terms, `+0` for
  any other exact cancellation and for empty slices; formats without an
  infinity saturate, integers wrap. `fused_dot` panics on slices of different
  lengths. Allocation-free and `no_std`: an exact long (Kulisch) accumulator
  in radix-2³² signed limbs (1080 bytes for `f64`) sized for 2⁶⁴ terms, with
  one final rounding through the existing packer. `f64`/`F64` first try an
  Ogita–Rump–Oishi `Dot2` (fused multiply-add residuals where the CPU has them,
  Veltkamp splits otherwise) with a rigorous a-posteriori bound that certifies
  the correctly rounded result; `f32`/`F32` sum their exact products in `f64`
  and certify the narrowing. Uncertified inputs take the accumulator. Release,
  x86-64 with FMA detected, n = 1024: `f64` about 0.92 µs on well-conditioned
  data against 0.52 µs for the naive sequential sum, 5.2 µs on `GenDot` data of
  condition 2¹⁰⁰; `f32` 0.84 µs against 0.51 µs, 4.3 µs ill-conditioned.
  Provided methods on the sealed trait. Resolves #316 for Tyche's `J·L` and
  Gram products.

## [0.13.8] - 2026-12-21

### Added

- [patch] `RealField::next_up` and `RealField::next_down`: IEEE 754
  `nextUp`/`nextDown` for `f32`, `f64`, `F32` and `F64`, forwarding to
  `core`. First consumer: Tyche's exclusive upper sampling bound (tyche #218),
  which needs the largest `T` below `upper` for a generic scalar. Required
  methods on the sealed trait, so a compatible addition.

## [0.13.7] - 2026-12-21

### Added

- [patch] `RealElement::fused_product_sum` and
  `RealElement::fused_product_difference` expose the correctly rounded
  two-product kernel behind `Complex::mul_correctly_rounded`:
  `a·b ± c·d + e` is summed as if exactly and rounded once, so cancellation
  keeps its residual and sign and an intermediate product may overflow or
  underflow when the sum does not. Provided methods on the sealed trait; no
  implementation changes. First consumer: Tyche's type-7 quantile
  interpolation (tyche #224); covers the two-term case of #316.
- [patch] `positive_scaled_product_ratio` evaluates `scale * A / (A ± B)` for a
  product of three positive finite binary64 factors over a product of four,
  with one final rounding (#323).

## [0.13.6] - 2026-12-16

### Performance

- [patch] `Complex::mul_correctly_rounded` on `f64`, `f32`, `F64` and `F32`
  evaluates the whole product with one branch-free certificate per format in
  optimized builds, with the same bits for every input (#353). `f32`
  products are exact in `f64`, so each component is one round-to-odd sum
  narrowed once, for every finite input. `f64` checks the range conditions
  once on the four factors, computes the four residuals with a fused
  multiply-add where the CPU has one (detected at run time on x86-64) or with
  Veltkamp splits otherwise, and certifies both components without branches;
  a component the certificate cannot place takes the 0.13.3 per-component
  path, out of line. Release, on the baseline x86-64 target with FMA
  detected, against 0.13.5: an ordinary `f64` product from about 17 ns to
  10 ns, `f32` from about 19 ns to 7.5 ns, a 150-point direct-DFT row from
  about 2.6 µs to 1.4 µs; nearly cancelling products cost about the same or
  up to 15% more, and ties the same. Unoptimized builds keep the 0.13.3
  shared-split kernel and its cost.

## [0.13.5] - 2026-12-15

- [patch] Add fourteen complex elementary functions with principal inverse branches, signed cuts and f32 evaluation for reduced formats (#357). Preserve signed imaginary zero in complex exp on the real axis.

## [0.13.4] - 2026-12-15

### Changed

- [patch] The `*` operator (and `*=` and the reference forms) on
  `Complex<f32>`, `Complex<f64>`, `Complex<F32>`, `Complex<F64>` and the
  reduced-precision float components evaluates the ordinary formula
  `(ac − bd) + (ad + bc)i` again, rounding each real product, as 0.12.1,
  `num_complex`, rustfft, FFTW and NumPy do (#351, #353). Since 0.12.2 it
  rounded each component once from its exact value, which cost 12 to 19
  times an ordinary product in release on the baseline x86-64 target without
  a hardware fused multiply-add, and kept Apollo's FFT correctness test near
  its 60-second timeout. Results now differ from 0.12.2 through 0.13.3
  in the last place when a component's two products nearly cancel, and a
  component can overflow or flush to zero when an intermediate product does
  even though the exact component is representable.

### Added

- `Complex::mul_correctly_rounded` keeps the 0.13 product: each component
  rounded once from its exact value, with exact signed zeros and no
  intermediate overflow or underflow. Use it for residuals, determinants and
  reference results. `mul_add` (`scalar_fmadd`) and `norm_sqr` keep their
  single-rounding contracts, and integer components keep their widened
  products. The public API only grows, so this ships as a patch, as 0.12.2
  shipped the opposite change; crates on 0.13 pick it up with a lockfile
  update. Only the `eunomia` crate moves to 0.13.4; `eunomia-derive` stays at
  0.13.0.

## [0.13.3] - 2026-12-14

### Changed

- [patch] Debug-built complex products and quotients cost a third to four
  fifths fewer instructions, the main cost of Apollo's debug FFT tests, whose
  direct-DFT oracles multiply complex numbers in a loop. A `Complex<f64>`
  product took about 1 410 instructions in 0.13.2: two separate component
  kernels, 26 `f64::abs` calls and three `Any` downcasts to reach the `f64`
  kernel. Both components are now certified together, splitting each factor
  once for its two products; magnitudes are a comparison rather than a call;
  and the operator dispatch downcasts the operand pair once, skipping
  component types of another size without one. The native `f32`/`f64`
  quotient fast paths are written per format instead of over a generic
  component. Debug instructions per operation: `Complex<f64>` product 1 410 to
  940, `Complex<f32>` 1 520 to 960, `Complex<F64>` 3 150 to 1 020,
  `Complex<f64>` quotient 2 500 to 550, `Complex<i32>` product 2 340 to
  1 390. Release builds are unchanged. Results are unchanged bit for bit, and
  the differential sweeps now check the product kernel against the exact
  kernel too. Only the `eunomia` crate moves to 0.13.3; `eunomia-derive`
  stays at 0.13.0.

## [0.13.2] - 2026-12-14

### Fixed

- [patch] Unoptimized builds no longer pay a function call per operation in
  `Complex<f32>`/`Complex<f64>` (and `F32`/`F64`) products, `mul_add`,
  `norm_sqr` and carried powers. The certified kernel of 0.13.1 was written
  over a generic `T`, so in a debug build every `+`, `*`, comparison, `?` and
  `Option` combinator was a trait-method call, and the complex operator
  dispatch made one `Option::or_else` call per component type even after a
  match. A debug-built product cost about 2 500 instructions against about 50
  for the unrounded formula of 0.12.1, and Apollo's PFA correctness proptest,
  whose direct-DFT oracle multiplies complex numbers in a loop, went from 13 to
  61 seconds and hit the 60-second test timeout. The kernel is now written once
  per concrete format and the product, float-quotient and integer-quotient
  dispatch returns at its first match. The Apollo test now takes 27 seconds,
  and the new `f64_direct_dft_row` benchmark drops from 37 to 13 µs in the dev
  profile and is unchanged in release. Results are unchanged bit for bit.

## [0.13.1] - 2026-12-14

### Fixed

- [patch] `Complex<f32>`, `Complex<f64>`, `Complex<F32>` and `Complex<F64>`
  products, `mul_add` and `norm_sqr` no longer pay for the exact
  wide-accumulator kernel on every call (#349). Since 0.12.2 each component
  summed its two products in a format-wide integer accumulator, up to 66 limbs
  for binary64 when the products lie far apart in magnitude, and Leto's
  Hermitian QR fixture ran 19 times slower than on 0.12.1. Each component now
  forms its products exactly with Dekker's product, combines them with
  error-free sums, and returns the native result when a proven bound places
  the exact value strictly inside that result's rounding interval. Ties,
  near-ties, subnormal and near-overflow magnitudes and non-finite operands
  still take the exact kernel. Results are unchanged bit for bit, signed zeros
  included, and an ignored release sweep checks them against the exact kernel
  on 134 million generated cases. In the new `complex_product` benchmark a
  `Complex<f64>` product drops from 50 to 27 ns, and from 750 to 27 ns when
  its products are eleven decades apart.
  Only the `eunomia` crate moves to 0.13.1; `eunomia-derive` stays at 0.13.0.

## [0.13.0] - 2026-12-14

### Added

- `I8`, `I16` and `I32` gain `DivAssign`, `Rem` and `RemAssign` with the same
  wrapping contract as `/` (`MIN % -1` is `0`; a zero divisor panics), aligning
  their operator set with the float wrappers (#283).

### Breaking

- [major] `Complex<T>` is a `NumericElement` only for
  `T: RealElement + Neg<Output = T>`, the bound 0.12.2 shipped and 0.12.3
  withdrew from the patch line. `Complex<Complex<T>>` is no longer a
  `NumericElement`: its `min_scalar` and `max_scalar` returned the second
  argument for every pair, so a fold seeded from `MIN_VALUE` or `MAX_VALUE`
  dropped the element, and its `sqrt` was wrong. Every admitted component is
  unchanged. See [ADR 0013](docs/adr/0013-real-complex-components.md).

- [major] `I8`, `I16` and `I32` `/` panics on a zero divisor in every build
  profile, as `i8`, `i16` and `i32` do. It returned `0`, a fabricated quotient
  indistinguishable from a real one. `MIN / -1` still wraps to `MIN`, the same
  modular contract as `+`, `-` and `*` (#283). `Complex<I8>`, `Complex<I16>`
  and `Complex<I32>` division by a zero complex divisor panics the same way;
  it returned `Complex::ZERO`.

- [major] `NumericElement::abs` on signed integers (`I8`, `I16`, `I32`, `i8`
  through `i64`, `isize`) saturates `abs(MIN)` to `MAX` in every build profile.
  It panicked in debug builds and returned the negative `MIN` in release (#333).

- [major] `AbsoluteTolerance::ZERO` is renamed `ZERO_TOLERANCE`. The old name
  collided with `NumericElement::ZERO`, so under `use eunomia::*` the
  expressions `F32::ZERO`, `f64::ZERO`, `I8::ZERO` and the like failed with
  E0034 (#334).

### Migration

- Code that relied on `I8`/`I16`/`I32` `x / 0 == 0` uses
  `NumericElement::checked_div` and handles `None`.

- Implementations of `AbsoluteTolerance` for a custom epsilon type rename
  `const ZERO` to `const ZERO_TOLERANCE`; code that named
  `<T as AbsoluteTolerance>::ZERO` names `ZERO_TOLERANCE`.

- Use a real component, such as `Complex<f64>`, where `Complex<Complex<f64>>`
  was spelled; a pair of complex values is a `[Complex<f64>; 2]` or a domain
  type.
- Generic code that relies on `Complex<T>: NumericElement` under
  `T: NumericElement + Neg<Output = T>` adds `T: RealElement`. Code bounded by
  `FloatElement` needs no change.

- `UnitScalar` conversions no longer round-trip by coincidence when the scaled
  value is subnormal in the storage type. Before #285 both directions used the
  same coefficient pre-rounded into the storage format, so `f32` `1.0` scaled
  by `1e-40` and divided back returned `1.0` exactly. Each direction is now
  rounded once against the exact coefficient: the stored subnormal keeps 17
  significant bits, and dividing it back gives `0.99999...`, the
  correct quotient of the stored value. Tests that pinned an exact round trip
  through such a coefficient compare against the correctly rounded quotient
  or a relative bound of the subnormal spacing instead.

### Fixed

- `F32` and `F64` method calls `sqrt`, `exp`, `ln`, `powf`, `sin` and `cos`
  compile under `use eunomia::*`. They were ambiguous (E0034) because the
  wrappers implement both `ComplexField` and `NumericElement`/`FloatElement`;
  inherent forwarders now resolve them to the same implementation (#340).

- The real `ComplexField::argument` (for `f32`, `f64`, `F32`, `F64`) equals
  `Complex::from_real(x).argument()` for every input: NaN gives NaN (it gave
  `π`, a plausible phase that hid the NaN), and `-0.0` gives `π` (it gave `0`,
  disagreeing with the complex path and C99 `carg`) (#284).
- `Packed4Slice`, `Packed4Vec` and `Packed4Cow` equality is logical: two
  containers are equal when they hold the same length and element encodings,
  like `[T]`. Backing bytes past the logical end, the unused high nibble of an
  odd tail and the `Cow` variant no longer make identical contents compare
  unequal (`cow.into_owned() == cow` now holds) (#286).
- The rkyv `truncated_archive_is_rejected` test passes under `--release`; it
  checks rancor's error wording only where rancor renders it (#287).
- `UnitScalar::scale_by_factor` and `divide_by_factor` round once for every
  real storage type narrower than `f64` and for `Complex32` components: the
  result is the stored value times or divided by the exact `f64` coefficient,
  rounded once into the storage format. The coefficient was converted into
  the storage format first, so an SI prefix outside its range overflowed,
  saturated or underflowed before it was applied (`F16(1000)` divided by
  `1e5` gave `0`, `F8(0.125)` scaled by `1000` gave `30` instead of `128`),
  and `f32` rounded twice. Overflow and saturation now happen only when the
  exact result is out of range (#285).

- `FloatElement::nth_root` is faithfully rounded for every finite input and
  every degree, and exact when the root is representable. It computed
  `pow(|x|, 1/n)` with the rounded exponent `1/n`, which erred by about
  `|ln root|·2^-p`: 118 ulp for `f64` `nth_root(2^1020, 3)` and 15 ulp on the
  `f32` path, and perfect cubes such as `3^39` disagreed with `cbrt`. `f64` and
  `F64` now apply one Newton step on a double-word residual; the default path
  takes the `f64` estimate and rounds it once. `nth_root(x, 3)` is `cbrt(x)`
  for every type (#282).

- The bulk `Bf16::narrow_slice`/`widen_slice` paths (scalar and AVX2) and the
  aarch64 NEON `F8`/`Bf8` unpack kernels now quiet NaNs as the 0.12.2 scalar
  conversions do, so the
  slice and SIMD paths are bit-identical to `from_f32`/`to_f32` for every
  input: `Bf16::narrow_slice` of `f32` sNaN `0x7F800001` gives `0x7FC0`, not
  `0x7F81` (#331, #332).

## [0.12.3] - 2026-12-13

### Fixed

- [patch] Restore the 0.12.1 bound: `Complex<T>` is a `NumericElement` for
  `T: NumericElement + Neg<Output = T>` again. 0.12.2 narrowed it to
  `T: RealElement` in a patch release, so generic code bounded the 0.12.1 way,
  such as `leto-ops` 0.52.0, stopped compiling. `Complex<Complex<T>>` is
  accepted again, though its `min_scalar`, `max_scalar` and `sqrt` are not
  order-correct; the narrower bound ships in 0.13.0
  ([ADR 0013](docs/adr/0013-real-complex-components.md)). Only the `eunomia`
  crate moves to 0.12.3; `eunomia-derive` stays at 0.12.2.

### Known

- 0.12.2's `T: 'static` requirement on complex-by-complex multiplication and
  division stays. It selects the range-safe kernels, every shipped component
  type satisfies it, and lifting it would remove those kernels.

## [0.12.2] - 2026-12-09

0.12.2 carried the two [major] entries below in a patch release. 0.12.3
restores the first.

### Added

- `RealElement`, a sealed marker for every element type that is not `Complex`:
  the primitive floats and integers, `F16`, `Bf16`, `F32`, `F64`, `Bf8`, `Bf4`,
  `F8`, `F4`, `I8`, `I16` and `I32`. `FloatElement` has it as a supertrait.

- `AbsoluteTolerance` lets custom epsilon types supply the typed zero used by
  the absolute-difference macros.

### Breaking

- [major] `Complex<T>` is a `NumericElement` only for
  `T: RealElement + Neg<Output = T>`. `Complex<Complex<T>>` is no longer a
  `NumericElement`: its `min_scalar` and `max_scalar` returned the second
  argument for every pair, so a fold seeded from `MIN_VALUE` or `MAX_VALUE`
  dropped the element, and its `sqrt` was wrong. Every admitted component is
  unchanged. See [ADR 0013](docs/adr/0013-real-complex-components.md).

- [major] Complex-by-complex multiplication and division, including assignment
  and reference forms, now require `T: 'static` for `Complex<T>`.

### Migration

- Use a real component, such as `Complex<f64>`, where `Complex<Complex<f64>>`
  was spelled; a pair of complex values is a `[Complex<f64>; 2]` or a domain
  type.
- Generic code that relies on `Complex<T>: NumericElement` under
  `T: NumericElement + Neg<Output = T>` adds `T: RealElement`. Code bounded by
  `FloatElement` needs no change.

- For complex multiplication or division with a custom component that carries
  a nonstatic borrow, use an owned component or use its scalar operators
  directly. All shipped component types satisfy the new bound.

### Fixed

- Append packed four-bit values at the logical end when a copied view has
  extra backing bytes. Preserve bytes beyond the region being appended.
- Float conversions now quiet signaling NaNs, matching the hardware
  conversion instructions: narrowing sets the target format's quiet bit
  (e.g. `f32` sNaN `0x7F800001` narrows to `F16` `0x7E00`, not the signaling
  `0x7C01`) and widening sets the `f32` quiet bit (e.g. `F16` `0x7C01`
  widens to `0x7FC02000`). Applies to every reduced format through the
  generic conversion kernel, including `Bf16`.

### Performance

- Use native division for exactly representable float counts and 64-bit
  integer division where the intermediate fits. Keep the single-rounding
  fallback and specialize nearest and round-to-odd paths at compile time.
- Copy packed backing bytes once for clone-on-write and archived containers.
  Extending an odd-length packed vector reuses its last byte before reserving
  more storage.

## [0.12.1]

### Fixed

- `Complex<T>::MIN_VALUE` and `MAX_VALUE` are now `(T::MIN_VALUE, T::MIN_VALUE)`
  and `(T::MAX_VALUE, T::MAX_VALUE)`, the least and greatest pairs under the
  `re`-then-`im` order of `max_scalar`/`min_scalar`. The previous
  `(T::MIN_VALUE, 0)` and `(T::MAX_VALUE, 0)` were not fold identities: a Max
  fold dropped an element with `re = MIN_VALUE` and `im < 0`, and a Min fold one
  with `re = MAX_VALUE` and `im > 0`. A fold through `max_scalar`/`min_scalar`
  seeded from the constants now returns the element.
- `FloatElement::powi` with a negative exponent inverted the clamped upward
  power on `Bf4`, `F8` and `F4`: `F8` `powi(2, -9)` returned `2^-8` for the
  correct `2^-9`, and `Bf4` `powi(2, -2)` returned `0.5` for `0`. A saturated
  power now rounds the exact power once into the format; other formats are
  unchanged. The `powi` docs now state the error bound.
- `FloatElement::powi` with a negative exponent now stays within a stated
  bound where the upward power is subnormal, whose rounding the reciprocal
  carried into the result: `Bf8` `powi(7 * 2^-8, -3)` and an `f32` row
  returned `+inf` for finite results near `49152` and `f32::MAX`, and `F16`
  `powi(1031 * 2^-18, -2)` returned 64512 for 64640. A subnormal result adds
  half the least positive value to the bound.
- `RealField::max_value()` and `min_value()` returned `+inf`/`-inf` for
  `f32`, `f64`, `F32` and `F64` although the contract is the largest and
  smallest *finite* value. They now return `MAX` and `MIN` of the format
  (exact value tests in `tests/float_special/finite_extremes.rs`). The
  `NumericElement::{MIN_VALUE, MAX_VALUE}` constants are unchanged: for the
  float formats and integers they are the Min/Max reduction identities
  (`-inf`/`+inf` where the float format has an infinity, the saturated
  extreme finite value for `Bf4`, `F8` and `F4`) that SIMD and tensor
  reductions seed their folds with, and their documentation now says so
  instead of calling them finite.
- Bounded `benches/conversions.rs` to the stack's flat wall-clock budget
  (10 samples, 100 ms warm-up, 500 ms measurement per benchmark, both
  workload sizes kept): the five conversion groups previously ran unbounded
  Criterion defaults (100 samples) and the reduced-arithmetic block ran
  1 s / 3 s at 10 samples. Regimes and workloads are unchanged; the five
  conversion groups drop from 100 samples to 10, the reduced-arithmetic
  block keeps 10; `cargo bench --test` smoke passes.

## [0.12.0] - 2026-10-29

### Added

- [minor] `F32::from_float(f64)` provides const-capable native binary64-to-binary32
  construction over the full input domain. Preserve nearest-even rounding,
  signed zero, overflow/underflow and Rust's NaN conversion semantics.

### Changed

- Primitive and wrapper `FloatElement::from_f64` delegate to the same canonical
  native factory.
- Git and registry consumers requiring 0.10 or 0.11 cannot resolve this
  version; advance the requirement to 0.12 together with the public-provider
  update. See ADR 0010.

### Breaking

- [major] The optional `numpy` feature now implements the NumPy 0.30 element
  contract and depends on PyO3 0.30. These are distinct Rust dependency/trait
  identities from the 0.29 line; old NumPy/PyO3 Rust consumers must migrate
  together. The Python minimum for this optional boundary rises from 3.8 to
  3.9. The core datatype contract and Rust MSRV 1.95 remain unchanged.

### Migration

- Use Eunomia `0.12` with NumPy `0.30` and PyO3 `0.30` throughout a Python
  extension's dependency graph. Rebuild the extension; the old and new PyO3
  native-link families cannot coexist in one Cargo graph. Consumers without
  the `numpy` feature do not acquire a Python dependency.
- Eunomia 0.11.0 predates this boundary and keeps NumPy `0.29` and PyO3
  `0.29`; the const factory and the NumPy 0.30 boundary first ship together in
  0.12.0. See ADR 0011 for the integration decision.

## [0.11.0] - 2026-10-26

### Added

- Real `FloatElement::digamma` with native `f32`/`f64`/`F64` evaluation,
  documented reduced-storage software boundaries, signed pole behavior and
  analytic, identity, high-precision and encoding-boundary tests.
  CPU provider slice for differentiable gamma-log; no device claim.
- Pre-merge release-cohort packaging verification through the existing Atlas
  planner, covering unpublished workspace dependencies without publishing.

### Fixed

- `FloatElement::nth_root`'s `f32`-routed default now forms its exponent as
  the correctly rounded `1/n` (`FloatElement::from_count_reciprocal`) instead
  of `1.0 / n as f32`, which rounded the degree itself for `n > 2^24`. The
  native-`f64` override spells the same value via the exact `f64::from(n)`.
  Results are unchanged within `f32` resolution; the casts are gone.

## [0.10.0] - 2026-10-15

### Breaking

- The merged CastFrom/CastTo retirement now has its required pre-1.0 minor
  version boundary. `eunomia::{CastFrom, CastTo}` and the
  `NumericElement: CastFrom<i32>` supertrait are removed. The published 0.9.2
  maintenance release retains that surface; current default source does not.

### Migration

- Advance Git and registry requirements to `0.10`. Replace former pair-generic
  casts with standard `From`/`TryFrom` or the contract-named conversion APIs:
  `TryFromCount::try_from_count`, `FloatElement::{from_count, from_integer,
  from_f64}`, `NumericElement::to_f64`, and `convert::IntegerTarget`.
  [ADR 0007](docs/adr/0007-retire-castfrom.md) records the complete pair table;
  [ADR 0009](docs/adr/0009-default-release-version.md) records this release
  reconciliation. No compatibility aliases are introduced.

### Changed

- Align both workspace package versions and the internal derive requirement
  at 0.10.0. Preserve the merged native reduced-precision arithmetic and bulk
  conversion implementations and every existing regression test unchanged. Remove six
  redundant terminal ARM dispatch returns required by strict Clippy.

## Earlier changes carried by the default branch

### Added

- `layout::try_cast_vec` — reinterprets an owned `Vec<A: Pod>` as a
  `Vec<B: Pod>` by adopting its allocation, with no copy. It requires equal
  alignments and a byte length and capacity that are whole numbers of `B`s, and
  returns the source vector with the error otherwise so the caller can convert
  by copying. Added because Metis decodes PNG samples into one pixel buffer and
  takes ownership of RGBA byte buffers as pixel storage; the owned-buffer cast
  was the one `bytemuck` entry point this surface lacked.

- `FloatElement::Accumulator` — the associated type naming the format a
  reduction over `T` accumulates in, plus `to_accumulator`/`from_accumulator`
  to move values through it. Identity for `f32`/`f64`/`F32`/`F64`; `f32` for
  `F16`/`Bf16`/`Bf8`/`Bf4`/`F8`/`F4`, for which widening is exact (≤11-bit
  significand into 24) and necessary: the binding limit on a reduced-precision
  reduction is stagnation at `n ≈ 1/ε` (256 elements for `bf16`), not gradual
  accuracy loss. This is the crate's only sanctioned widening route — without
  it every downstream reduced-precision reduction must either lose precision or
  hand-roll a cast-compute-cast body, which is the fake-generic pattern the
  datatype law exists to forbid. Additive and non-breaking: `FloatElement` is
  sealed, so no out-of-crate implementor can exist to be broken.

- `FloatElement::cbrt` — the sign-preserving cube root, defined for all reals
  (`cbrt(-8) == -2`), unlike `powf(x, 1/3)` which is NaN for negative
  operands. The default routes through `libm::cbrtf` (the correct
  reduced-precision path for `F16`/`Bf16`); primitive `f64` and the `F64`
  wrapper override with native `libm::cbrt`. Added because Aequitas'
  `Quantity::cbrt` was rooting through `powf(1/3)` — this is the scalar-math
  SSOT home for the operation.

- `FloatElement::rsqrt` — the reciprocal square root `1 / √x`, computed as
  `sqrt(self).recip()` at native precision (no f32 widen-narrow). `NaN` for
  negative inputs. Consumers previously emulated it as `powf(x, -0.5)`.

- `FloatElement::nth_root(n)` — the real `n`th root, sign-preserving for odd
  `n` (`nth_root(-8, 3) == -2`), `NaN` for negative operands with even `n`.
  libm has no general-root primitive, so the default composes
  `powf(|x|, 1/n)` with `copysign` for the odd case; primitive `f64` and the
  `F64` wrapper override with native double-precision. Consumers previously
  emulated roots as `powf(x, 1/n)` / `powf(x, 0.25)` / `powf(x, 0.2)`.

- `FloatElement::binary_exponent` returns the floor binary exponent of a
  finite nonzero value; `scale_binary` scales by an integer power of two.
  Primitive `f64` and `F64` use native double-precision libm operations, while
  `f32` and reduced-format implementations retain their existing f32 route.
  The exponent contract normalizes to `[1, 2)`, which all shipped formats can
  represent exactly.

- `#[derive(Pod)]` and `#[derive(Zeroable)]` from the new `eunomia-derive`
  crate, re-exported at the crate root, so a C or transparent representation
  can prove the byte-layout marker traits without an `unsafe impl`. The
  derives enforce the same contracts the manual impls do: `Pod` requires
  `Zeroable` plus a padding-free layout, generic C representations are
  rejected (stable Rust cannot prove that arbitrary generic field
  combinations contain no padding), and default and packed representations
  are refused because their layout is not a stable byte contract for GPU or
  FFI transport. This is the crate's first published dependency, which is why
  the manifest version moves to 0.9.0 (a new dependency is a minor change)
  rather than 0.8.1.

### Fixed

- `NumericElement::min_scalar` and `max_scalar` now apply one shared
  real-scalar special-value contract: one NaN is ignored, two NaNs produce
  NaN, `min(-0, +0)` is `-0`, and `max(-0, +0)` is `+0` regardless of operand
  order. The contract is covered across every shipped real scalar and
  inherited by `FieldElement::clamp`; complex ordering remains explicit.

- The `F64` wrapper evaluated `log10`, `log2`, `erf`, `erfc`, and `lgamma` in
  single precision. Its `FloatElement` impl overrode 19 of the trait's 24
  `f32`-routed defaults but not these five, so each ran
  `from_f32(libm::<op>f(self.to_f32()))` — an `f64 → f32 → f64` round trip that
  discarded roughly nine decimal digits on the one type whose entire contract
  is `f64` precision. Measured before the fix: `log10(2.0)` returned
  `0.3010300099849701` against the true `0.3010299956639812` (error `1.4e-8`),
  and `lgamma(5.0)` returned `3.178053855895996` against `3.1780538303479458`
  (error `2.6e-8`). All five now dispatch the native `libm` `f64` entry points,
  matching the primitive `f64` impl, and `tests/float_special.rs` pins them
  against both that impl and closed-form references to `1e-15`.

- `Bf8`, `Bf4`, `F8`, and `F4` compared and ordered by raw bit pattern. They
  carried `#[derive(PartialEq, PartialOrd)]` over their `u8` code while the
  sign bit is that code's most significant bit, so every negative value sorted
  **above** every positive one, `-0` compared unequal to `+0`, and NaN compared
  ordered and reflexive. Because `NumericElement::min_scalar`/`max_scalar` are
  defaults over exactly that `PartialOrd` and are not overridden for these
  types, every Min/Max reduction, `clamp`, and sort over a sub-byte float was
  silently sign-inverted — and a Max reduction seeded with `MIN_VALUE` returned
  its own identity element for all input, since the seed's sign bit dominated
  every finite operand. All six bit-pattern float wrappers now share one
  float-semantic comparison (widening to `f32`, which is exact for each), and
  `tests/float_order.rs` verifies it exhaustively over every encoding against
  an independent sign-magnitude oracle. No `Eq`/`Ord`/`Hash` is added: these
  are floats. Bit-exactness contracts (encoding round trips, rkyv archive
  identity) now assert on the raw code rather than through `PartialEq`.

- ATLAS-EUNOMIA-044: Unsigned primitive `u8`/`u16`/`u32`/`u64`/`usize` and
  the wrapper integer types `I8`/`I16`/`I32` now correctly implement
  `checked_add`/`checked_mul` (returning `None` on overflow) and
  `saturating_add`/`saturating_mul` (capping at `MIN_VALUE`/`MAX_VALUE`) on
  `NumericElement`, matching their primitive `i8`/`i16`/`i32` siblings.
  Before this patch, all of these types inherited the trait's float default
  `Some(self OP self)`, which silently wrapped in release / panicked in debug
  on integer overflow. Wrapper `I32` sqrt (and the corresponding `I8`/`I16`
  wrappers for parity) now route through the exact `i32::isqrt` /
  `i8::isqrt` / `i16::isqrt` primitives instead of the previous
  `(self as f64/f32).sqrt() as Self` path, eliminating precision loss for
  operands near `MAX_VALUE`. New regression tests cover overflow and signed
  underflow; all 76+ existing focused Nextest cases, doctests, and
  `cargo clippy -D warnings` continue to pass.

### Changed

- Added a GitHub Release workflow that validates crate identity and package
  contents before publishing through crates.io Trusted Publishing.

- E-035 adds provider-owned `UnitScalar` conversion and scaling for all
  shipped real storage types plus `Complex32`/`Complex64`, allowing Aequitas to
  convert real quantities and complex phasors through one native seam.

- E-030 vectorizes `neon::unpack_f8_to_f32` as a branchless 16-element
  arithmetic decode, deleting the 1,024-byte scalar gather table. The NEON
  path is bit-exact against the scalar conversion kernel for every byte
  value, verified by an exhaustive phase-and-length differential test on
  aarch64. The `unsafe_intrinsics` re-export now includes aarch64, matching
  the inner module gate.

### Breaking

- `UnitScalar::scale_by_f64` and `divide_by_f64` are renamed
  `scale_by_factor` and `divide_by_factor`. The coefficient's concrete `f64`
  precision is a real ADR-0004 contract, so it stays in the signature
  (`factor: f64`); only the redundant type token in the identifier is
  removed. The old names raised the stack's `type_suffixed_fns` count from
  39 to 43 and blocked its pin sweep.

### Migration

- Call sites and `UnitScalar` impls rename `scale_by_f64` to `scale_by_factor`
  and `divide_by_f64` to `divide_by_factor`. The semantics are unchanged; the
  failure mode is a compile error naming the missing method.

## [0.7.0] - 2026-07-21

### Added

- E-034 adds provider-owned absolute and relative equality assertions for
  primitive, complex, reference, slice, and array values. Combined tolerances
  retain absolute-or-relative semantics, including negative-value scaling.

## [0.6.0] - 2026-07-19

### Breaking

- E-025c removes Eunomia's `NumericElement`, `FloatElement`, sealing, and
  `CastFrom` implementations for `half::f16`/`half::bf16`. Use Eunomia's native
  `F16`/`Bf16` provider types instead. The `half` crate is now a dev-only
  differential oracle and is absent from Eunomia's production dependency graph.

### Migration

- Replace `half::f16`/`half::bf16` trait-bound usage with `F16`/`Bf16`.
  Representation-preserving boundaries use `from_bits`/`to_bits`; numeric
  boundaries use `from_f32`/`to_f32`.

### Added

- Value-semantic `NumericElement`/`FloatElement` contract tests for the native
  float wrappers (`F16`, `Bf16`, `F32`, `F64`) in `tests/float_element.rs` — the
  float analogue of `integer_element.rs`. Pins, across all four types, that the
  reduced-precision wrappers are first-class scalars and not mere storage:
  constants, exact arithmetic, `abs`/`sqrt`/`signum`/`scalar_fmadd`, ordering
  reductions, `powi`, the transcendental defaults at exact points, `CastFrom<i32>`,
  and native-grid rounding (`F16`'s 10-bit grid strictly finer than `Bf16`'s
  7-bit at `0.1`). This is the contract the hermes SIMD kernels bind as
  `SimdKernel<F16>`/`<Bf16>`; every assertion is analytic, no tolerances.

## [0.5.0] - 2026-07-18

### Breaking

- E-025: `F16` and `Bf16` are now native `u16`-backed (`pub struct F16(pub u16)`)
  instead of wrapping `half::f16`/`half::bf16`. Conversions route through the
  native `convert` kernel (bit-exact vs `half`); `PartialEq`/`PartialOrd` are
  float-semantic (±0 equal, NaN unordered), not the `u16` bitwise derive. The
  wrapper and packed-unpack paths no longer use `half` — it remains only for the
  raw `half::f16`/`bf16` trait impls (consumers still on raw half) and the
  differential-oracle tests. Consumers constructing/reading `F16(_).0` as a
  `half::f16` must migrate to the native surface (`F16::from_f32`, `F16(bits)`).

### Added

- E-025b: const, representation-preserving `F16::from_bits`/`to_bits` and
  `Bf16::from_bits`/`to_bits` APIs for SIMD and device kernels. Exhaustive tests
  preserve every `u16` encoding, including signed zero and NaN payloads.
- E-033: bulk `bfloat16`↔`f32` conversion (`Bf16::widen_slice` /
  `Bf16::narrow_slice`) — ~16× (widen) / ~3.5× (narrow) faster than the scalar
  kernel via autovectorized shift/round-and-truncate (no intrinsics), bit-exact
  vs `half` and the kernel. Completes the bulk conversion surface.
- E-031: F16C-accelerated bulk `f16`↔`f32` conversion (`F16::widen_slice` /
  `F16::narrow_slice`) — ~38–49× faster than the scalar kernel on x86-64 with
  F16C (bit-exact vs `half`), scalar fallback elsewhere. Adds eunomia's first
  criterion benchmark suite (`benches/conversions.rs`) with committed baselines.
- E-026: native `layout` byte-layout vocabulary — `Pod`/`Zeroable` unsafe marker
  traits and the safe reinterpretation surface (`bytes_of`, `cast_slice`,
  `from_bytes`, `pod_read_unaligned`, fallible `try_*` variants, `PodCastError`),
  owned natively rather than borrowed from `bytemuck`. Impl'd for the primitives,
  scalar wrappers, and `Complex<T>`; `core`-only. The existing `bytemuck::Pod`
  impls are retained, so eunomia types satisfy both vocabularies.

### Fixed

- E-028: restore the `avx512vl` guard in `packed/unpack/arch.rs`'s no_std
  AVX-512 feature detection, matching the `std` check and the intrinsics'
  `#[target_feature]` requirement.

### Changed

- E-029: remove the blanket `#![allow(clippy::missing_safety_doc)]` and document
  every unsafe site in the packed/unpack SIMD path (`# Safety` docs on the 18
  intrinsic functions, `// SAFETY:` on the 18 dispatch blocks and the `avx512`
  table `transmute`) and the scalar `bytemuck` marker impls.

## [0.4.0] - 2026-07-18

### Changed

- E-023 routes E5M2, E2M1, E4M3, and E3M0 through the native conversion kernel.
  Narrowing now rounds to nearest with ties to even; finite-only formats
  saturate infinity and overflow at their signed maximum finite value.

### Fixed

- Correct E5M2 and E2M1 subnormal scales, E2M1 finite limits, and the sign bits
  of the four-bit minimum-value constants.
- Remove the duplicate scalar and packed-table conversion implementations.

## [0.3.0] - 2026-07-18

### Added

- E-022: `convert` module — `convert::{narrow, widen}`, a generic
  const-parameterized (`<const E, const M>`) IEEE-754 narrowing/widening kernel
  (round-to-nearest-ties-to-even, subnormals, infinity/NaN, `f32`-subnormal
  handling). The native conversion SSOT replacing `half`'s `f16`/`bf16`
  conversions; verified bit-exact against `half`. See ADR 0003.

## [0.2.0] - 2026-07-18

### Breaking

- E-021 removes the foreign `num_traits::Zero` and `num_traits::One`
  implementations from `Complex<T>`.

### Migration

- Use `Complex::ZERO` and `Complex::ONE`, or the generic
  `ComplexField::zero()` and `ComplexField::one()` identities.

### Changed

- Pin `Complex32` and `Complex64` size, alignment, and field offsets at compile
  time for GPU and FFI consumers.
- Align the optional NumPy/PyO3 element boundary with version 0.29.

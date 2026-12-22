# Distribution kernels: densities, `erfcx` and the inverse error functions

`FloatElement` gains `gamma_p_derivative`, `ibeta_derivative` (Boost.Math
names), their logarithms `ln_gamma_p_derivative` and `ln_ibeta_derivative`,
the scaled complementary error function `erfcx`, and the inverse error
functions `erf_inv` and `erfc_inv`. With the incomplete gamma and beta
functions of `docs/design/incomplete-gamma-beta.md` they are the kernels of
Tyche's distribution functions: every density of the normal, gamma and
chi-square, exponential, Poisson, beta, Student t, F and binomial
distributions is one of the two densities up to a change of variable
(the Poisson probability `k` of mean `m` is `gamma_p_derivative(k + 1, m)`,
the binomial one is `ibeta_derivative(k + 1, n - k + 1, p) / (n + 1)`), the
normal quantile is `-sqrt(2) erfc_inv(2 p)`, and `erfcx` gives the
logarithm of a normal tail far beyond the point where the tail underflows
(`ln Phi(-z) = ln(erfcx(z / sqrt 2) / 2) - z^2 / 2`). All are provided
methods, so the surface is additive.

## Contract

| Method | Value | Domain | Edges |
| --- | --- | --- | --- |
| `a.gamma_p_derivative(x)` | `x^(a-1) e^-x / Gamma(a)` | finite `a > 0`, `x >= 0` | `x = 0`: `+inf`, 1, 0 for `a <` , `=`, `> 1`; `x = +inf`: 0 |
| `a.ln_gamma_p_derivative(x)` | its logarithm | same | the logarithms of the edges |
| `a.ibeta_derivative(b, x)` | `x^(a-1) (1-x)^(b-1) / B(a, b)` | finite `a, b > 0`, `0 <= x <= 1` | `x = 0`: `+inf`, `b`, 0 for `a <`, `=`, `> 1`; `x = 1` the same with `a` and `b` exchanged |
| `a.ln_ibeta_derivative(b, x)` | its logarithm | same | the logarithms of the edges |
| `x.erfcx()` | `e^(x^2) erfc(x)` | all `x` | `+inf` for `x < -26.62874` (where `2 e^(x^2)` overflows) and at `-inf`; 0 at `+inf` |
| `p.erf_inv()` | `w` with `erf(w) = p` | `-1 <= p <= 1` | `+-inf` at `+-1`; odd, the sign of zero kept |
| `q.erfc_inv()` | `w` with `erfc(w) = q` | `0 <= q <= 2` | `+inf` at 0, `-inf` at 2, 0 at 1 |

A NaN anywhere or an argument outside its domain gives NaN. An infinite
parameter gives NaN too (the distribution is then a point mass and has no
density; `gamma_p` and `ibeta` define their own limits there). As for the
incomplete functions, the kernels are written once in `f64`; `f32` and the
reduced formats widen exactly, evaluate there and round once.

## Densities

Each density is held as `m e^l 2^k` and rounded once from that form, so
neither a large scale nor a large exponent overflows or underflows before
the result does; the logarithm is `ln m + l + k ln 2` summed in double words,
finite wherever the density is positive, also where the density itself is
out of range (`ln_gamma_p_derivative(1e6, 1)` is about `-1.28e7`).

* **Small parameters** (`a < 10`; both beta parameters below 10): `m = 1`,
  `l = (a - 1) ln x - x - ln Gamma(a)` or `(a - 1) ln x + (b - 1) ln y -
  ln B(a, b)` with `y = 1 - x`, every term a double word: the logarithms are
  double-word logarithms of the exact argument (the smaller of `x` and `y`
  is the exact input; the other is `1 -` it, an exact double word), and
  `ln Gamma(a)` and `ln B(a, b)` are the double-word forms behind `ln_beta`
  (`ln_gamma_small_dw`, `ln_beta_small_dw`), absolute error a few `2^-56`.
  `(a - 1) ln x` is formed as `a ln x - ln x` with the exact `a`: a rounded
  `a - 1` would carry `|ln x| 2^-53 a` into the exponent, thousands of ulps
  at `x = 1e-300`. Below `2^-60`, `ln(1 - s)` of the exact small side is
  taken as `-s` (within `2^-61 s`): the double-word logarithm of `1 - s`
  forms subnormal powers of `s`, a microcode assist each on x86 (0.9 us at
  `s = 1e-300`, 0.4 us after).
* **Larger parameters**: the prefactor of the incomplete function divided by
  `x` (or `x y`): `x^a e^-x / Gamma(a) = sqrt(a / (2 pi)) exp(-(a phi(x/a) +
  D(a)))`, and `x^a y^b / B(a, b)` from `incbeta::central_factor` and the
  double-word beta exponent (its small side formed from exact products,
  subnormal arguments scaled), as in `docs/design/incomplete-gamma-beta.md`.
  The exact small side is normalised to `[1/2, 1)` before the division and
  its power of two kept in `k`, so a subnormal `x` neither overflows the
  quotient nor loses bits; the other side is divided as the exact double
  word `1 -` the first. Where `a + b` overflows, the exponent at a quarter of
  each parameter is multiplied by 4 and the central factor by 2 (the
  exponent is proportional to the parameters at a fixed mean and the factor
  `sqrt(a b / (2 pi (a + b)))` to their square root; the Stirling remainders
  are below `1e-300` there).

## `erfcx`

On `[0, 4)` six pieces (`[0, 0.5)`, `[0.5, 1)`, `[1, 1.5)`, `[1.5, 2)`,
`[2, 3)`, `[3, 4)`) each carry a polynomial in `u = x - mid` of degree 13 to
16, fitted to `erfcx` by `mpmath.chebyfit` with an error below `2^-62` of the
function on the piece; the constant term is a double word and the rest is
added to its low part, so the value rounds about once. From 4 on, `erfcx(x) =
(1 + s G(s)) / (x sqrt(pi))` with `s = 1/x^2` and `G` a degree-16 polynomial
fitted on `[0, 1/16]` (the asymptotic series, which diverges, summed as a
polynomial accurate to the last bit; `G(0) = -1/2` exactly), `1/sqrt(pi) / x`
a double word. Negative arguments use `erfcx(x) = 2 e^(x^2) - erfcx(-x)`
from the exact square (at most a factor 2 cancels, near 0). This is the
structure of Johnson's Faddeeva package (piecewise polynomials, an
asymptotic form for large `x`) with fewer, wider pieces of higher degree.
`scripts/generate_distribution_kernels.py` writes the coefficients
(`traits/special/erf_coefficients.rs`) and checks them after rounding at
2000 points per piece (0.65 ulps unfused).

The previous `erfcx` (`e^(x^2)` from the double-word square times `libm`'s
`erfc` up to 26, an 8-term asymptotic series beyond) served only `basym`,
which now calls this one; the measured effect on the incomplete beta
function is in `docs/design/incomplete-gamma-beta.md`.

## `erf_inv` and `erfc_inv`

* **Central region** (`|p| <= 0.85`, `0.15 <= q <= 1.85`): `erf^-1(p) = p
  R(p^2)` with `R(t) = erf^-1(sqrt t) / sqrt t` from three fitted pieces of
  `t` in `[0, 0.7225]` (degrees 15, 17 and 20, error below `2^-62`), the
  constant term a double word and `p R` one rounding. `erfc_inv(q)` there is
  `erf^-1(1 - q)` from `1 - q` rounded and its exact residual `e`, corrected
  by `e (sqrt(pi)/2) e^(w^2)` (`1 - q` is exact from `q = 1/2` on). Wichura's
  AS 241 central rational, which these replace, was up to 5 ulps here.
* **Tails** (`|p| > 0.85`, `q < 0.15`, and `q > 1.85` through `erfc^-1(2 -
  q) = -erfc^-1(q)`, `2 - q` exact): AS 241's tail estimate (`PPND16`,
  Applied Statistics 37(3), 1988) in `r = sqrt(-ln(q/2))` from the
  double-word logarithm of the exact `q`, then one Halley step on `erfc(w) =
  q`, `w - t/(1 + w t)` with `t = -(sqrt(pi)/2) (erfcx(w) - e^(ln q +
  w^2))`, `ln q + w^2` a double word. Written through `erfcx`, the step
  stays exact down to the least subnormal `q` (`w = 27.2`), where `erfc(w)`
  itself and `q e^(w^2)` are out of range. An error `d` in `erfcx` moves the
  root by `d / (2 w^2)` relatively, below a quarter of `d` here.
* `erf_inv` of a tiny `p` keeps its relative accuracy: `(1 + p)/2` is never
  formed.

## Accuracy

Against 50-digit mpmath 1.4.1 references at exact binary64 inputs. The
fixtures (`tests/float_special/distribution_fixtures.rs`, written by
`scripts/generate_distribution_kernels.py`) hold 2522 gamma density points
(31 shapes from `1e-300` to `1e300` on grids of `x`, around the mean and
1500 seeded random), 6848 beta density points (a 20 by 20 parameter grid
from `1e-300` to `1e300` at fixed and mean-relative `x`, 2000 seeded
random, subnormal `x` and parameters whose sum overflows), 2363 `erfcx`
points (from `-26.64` to `f64::MAX`), 1256 `erf_inv` and 1610 `erfc_inv`
points (subnormal `q` included). A second, independent sweep of 20 000
points per function (other seeds; parameters log-uniform from `1e-8` to
`1e8` and in a fifth of the draws from `1e-300` to `1e300`) gives the random
column, together with an edge sweep of 3000 gamma and 3000 beta points
with a parameter between 9 and 11 (where the small-parameter and prefactor
paths meet; the other parameter or `x` down to the least subnormal), 2000
`erfcx` points within `1e-3` of each piece boundary and near `-26.64`, and
1000 points each within `1e-3` of the inverses' region boundaries. Two
review sweeps (mpmath 1.4.1, other seeds; about 40 000 points per family,
then 90 000 more, denser for `a` from 0.5 to 1.5 and for skewed beta pairs
with `x` near 0 or 1) found larger maxima, and the random column holds the
largest of all the sweeps. The worst points: the gamma density 1.96 at
`(0.52255, 0.92070)` and its logarithm 1.49 at `(0.51281, 0.51119)`; the beta
density 2.55 at `(6.5633, 9.5191, 0.36350)` and its logarithm 2.25 at
`(7.4947, 8.5348, 0.36214)` with both parameters below 10, where the
exponent's terms of size 6 to 8 cancel, and 2.02 at
`(1583.7, 4.5829, 0.99978)` with one; `erfcx` 1.82 at `x = -0.51511`;
`erf_inv` 1.21 at `p = 0.84124`; `erfc_inv` 1.50 at `q = 0.17943`. Logarithms
are measured in ulps where the reference is at least 1 in
magnitude and in units of `2^-53` absolute below. The stated value is the
larger maximum rounded up, plus one; it is a measurement, not a bound.

| Function | Region | fixtures | random points | stated |
| --- | --- | --- | --- | --- |
| `gamma_p_derivative` | `a < 1`; `1 <= a < 10`; `10 <= a <= 1e6`; above | 1.31; 1.17; 1.38; 1.04 | 1.96; 1.93; 1.38; 1.34 | 3; 3; 3; 3 |
| `ln_gamma_p_derivative` | same | 0.81; 0.62; 0.50; 0.50 | 1.49; 1.27; 0.50; 0.50 | 3; 3; 2; 2 |
| `ibeta_derivative` | both below 10; one below 10; both in `[10, 1e6]`; both at least 10, one above `1e6` | 1.38; 2.27; 1.28; 1.07 | 2.55; 2.37; 1.35; 1.33 | 4; 4; 3; 3 |
| `ln_ibeta_derivative` | same | 0.86; 1.49; 0.50; 0.50 | 2.25; 2.02; 0.50; 0.50 | 4; 4; 2; 2 |
| `erfcx` | `x < 0`; `0 <= x < 4`; `x >= 4` | 1.58; 0.66; 0.50 | 1.82; 0.78; 0.51 | 3; 2; 2 |
| `erf_inv` | `|p| <= 0.85`; above | 0.96; 0.73 | 1.21; 0.79 | 3; 2 |
| `erfc_inv` | `q < 0.15` normal; subnormal; `0.15 <= q <= 1.85`; above | 0.61; 0.49; 1.05; 0.70 | 0.79; 0.50; 1.50; 0.81 | 2; 2; 3; 2 |

Densities that overflow are `+inf` where the reference is (no mismatch on
either set), and a density that underflows the normal range is checked to
be below twice the smallest normal number. The test bounds are the
fixtures' maxima rounded up plus one ulp: regression bounds.

## Cost

`f64`, one call, `cargo bench -p eunomia --bench distribution_kernels`
(x86-64 without FMA, this change's environment):

| Function | Case | time |
| --- | --- | --- |
| `gamma_p_derivative` | `a < 10` (`ln Gamma` as a double word); `a >= 10` (prefactor) | 164 to 176 ns; 166 to 173 ns |
| `ln_gamma_p_derivative` | same | 118 to 134 ns; 231 ns |
| `ibeta_derivative` | both parameters below 10 (`ln B` as a double word); larger | 355 to 405 ns; 346 to 352 ns |
| `ln_ibeta_derivative` | same | 330 to 380 ns; 421 to 476 ns |
| `erfcx` | a piece; `x >= 4`; `x < 0` | 6.6 ns; 13 ns; 19 ns |
| `erf_inv` | central; tail | 23 ns; 153 ns |
| `erfc_inv` | central; tail; subnormal `q` | 32 ns; 149 ns; 223 ns |

The densities cost about what `ln_beta` (170 to 200 ns for small
parameters) and the incomplete functions' prefactors cost, which they
share. No allocation.

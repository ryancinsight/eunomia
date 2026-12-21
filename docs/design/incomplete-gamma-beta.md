# Regularized incomplete gamma and beta functions

`FloatElement` gains `ln_beta`, `gamma_p`, `gamma_q`, `ibeta`, `ibetac` and the
inverses `gamma_p_inv`, `gamma_q_inv`, `ibeta_inv`, `ibetac_inv` (Boost.Math
names). They back Tyche's distribution functions: normal, gamma and
chi-square, Poisson, beta, Student t, F and binomial CDFs, survival functions
and quantiles. All are provided methods, so the surface is additive.

## Contract

| Method | Value | Domain | Edges |
| --- | --- | --- | --- |
| `a.ln_beta(b)` | `ln B(a, b)` | `a, b > 0` | `+inf` argument gives `-inf` |
| `a.gamma_p(x)`, `a.gamma_q(x)` | `P(a, x)`, `Q(a, x)` | `a > 0`, `x >= 0` | `x = 0`: `(0, 1)`; `x = +inf`: `(1, 0)`; `a = +inf`, finite `x`: `(0, 1)` |
| `a.ibeta(b, x)`, `a.ibetac(b, x)` | `I_x(a, b)`, `1 - I_x(a, b)` | `a, b > 0`, `0 <= x <= 1` | `x = 0`: `(0, 1)`; `x = 1`: `(1, 0)`; `a = +inf`: `(0, 1)`; `b = +inf`: `(1, 0)` |
| `a.gamma_p_inv(p)`, `a.gamma_q_inv(q)` | `x` | finite `a > 0`, `0 <= p, q <= 1` | `p = 0` or `q = 1`: 0; `p = 1` or `q = 0`: `+inf` |
| `a.ibeta_inv(b, p)`, `a.ibetac_inv(b, q)` | `x` | finite `a, b > 0`, `0 <= p, q <= 1` | `p = 0` or `q = 1`: 0; `p = 1` or `q = 0`: 1 |

A NaN anywhere, a parameter outside its domain, and the indeterminate cases
(`gamma_p(+inf, +inf)`, `ibeta` with both parameters infinite at an interior
`x`) give NaN; `-0.0` counts as zero. Each function is accurate in its own
tail: a small `Q` is never `1 - P`, a small `1 - I_x` never `1 - I_x`, and an
inverse solves against the smaller of its two tails, so `gamma_q_inv(a,
1e-300)` is not limited by `1 - q` rounding to 1.

**Precision boundary.** The kernels (`traits/special`) are written once, in
`f64`. `f64` and `F64` evaluate there natively (the provided method's widening
and narrowing are identities). `f32`, `F32` and the reduced formats widen
exactly to `f64`, evaluate there and round once, the convention of
`nth_root`'s default rather than digamma's native `f32` instantiation: the
double-word exponent arithmetic, the coefficient tables and the region
thresholds below are tuned to binary64, and one rounding of a result within a
few `f64` ulps gives `f32` results within half an `f32` ulp plus a negligible
excess (measured below). For the reduced formats `from_f64` rounds once (odd
rounding to 24 bits first), so there is no double rounding through `f32`.

## The prefactor

Every method ends with a prefactor: `x^a e^-x / Gamma(a)` for the gamma
function, `x^a y^b / B(a, b)` for the beta function. In a deep tail its
logarithm is near -700, and computing it as `a ln x - x - ln Gamma(a)` costs
about 700 ulps however accurate each term is. Instead:

- `x^a e^-x / Gamma(a) = exp(-a phi(x/a)) a^a e^-a / Gamma(a)` with
  `phi(l) = l - 1 - ln l` (Temme), and
  `x^a y^b / B(a, b) = exp(-(a phi(x/x0) + b phi(y/y0))) x0^a y0^b / B(a, b)`,
  `x0 = a/(a + b)`, `y0 = 1 - x0` (`DiDonato` and Morris, `brcomp`).
- The exponent is a double word (`traits/special/dw.rs`): `x - a` and
  `lambda = a - (a + b) x` come from error-free sums and products,
  `t - ln(1 + t)` from `t z - 2 z^3 sum z^(2j)/(2j + 3)`, `z = t/(2 + t)`, for
  `|t| <= 1/2` (leading terms in double words) and from a double-word
  logarithm (`2 atanh` of the reduced argument) elsewhere.
- The gamma prefactor and the beta prefactor for `max(a, b) >= 10` are
  double words too: `m exp(-hi) (1 - lo)` with the scale `m` a double word,
  rounded once together with the sum or fraction they multiply (a rounding
  per factor and product added up to two ulps more). A scale beyond
  `2^±300` is normalised and `k ln 2` is taken out of an exponent beyond
  550, so the double-word products never overflow or form subnormal
  residuals (a microcode assist each on x86, 300 ns measured at `Q(3, 700)`),
  and a deep tail is computed like any other; `2^-k` is applied last.
- The remaining factor never forms `Gamma(a + b)` from the rounded sum
  `a + b` (whose rounding costs `psi(a + b) (a + b)` half-ulps): for a
  parameter of at least 10 it is a Stirling remainder `D(x) = ln Gamma(x) -
  Stirling(x)`, ten Bernoulli terms, whose derivative is below `1/(12 x^2)`;
  below 10, `a^a / Gamma(a)` from exact-argument `pow` and a `Gamma(a)` that
  multiplies its exact factors `a - j` as a double word on top of the Taylor
  series of `1/Gamma(1 + a)` (DLMF 5.7.1). `1/Gamma(a + b)` for small sums is
  corrected by `psi(s) e` for the residual `e` of the rounded sum `s`.
- For `a < 10`, `x < 700` (above `1e-250`) the gamma prefactor is the
  double-word product of exact-argument `pow`, `exp` and a double-word
  `1/Gamma(a)`, which rounds less.
- The argument pair `(x, y)` keeps track of which one is the exact input,
  so `y^b` for a large `b` is `pow` of the rounded `1 - x` times
  `(1 + residual/y)^b`, never the power of a rounded value.

## Incomplete gamma (`incgamma.rs`)

Method selection follows `DiDonato` and Morris (1986) as refined in Boost.Math:

| Region | Method | Returns |
| --- | --- | --- |
| `x < 0.5`, `a > min(-0.75/ln x, x + 0.3)`; `0.5 <= x < 1.1`, `a > x + 0.3`; `x >= 1.1`, `x - 1/(3x) < a` (outside the Temme region) | power series DLMF 8.7.1, nested from the inside out | `P` |
| `x < 1.1` otherwise (`a < 1.4`); `1.1 <= x < 1.5`, `a <= 0.3` | Temme's small-`a` form, `Q = -a (G + S + a G S)` | `Q` |
| `x >= 1.1`, `x - 1/(3x) >= a` otherwise | Legendre's continued fraction DLMF 8.9.2 | `Q` |
| `a > 20`, `abs(x - a) < 0.4 a` | Temme's uniform expansion DLMF 8.12.3-4 | the tail on `x`'s side of `a` |

The other tail is `1 - ` the returned one. Below `x = 1.1` the switch sits
within 0.05 of the median `P(a, x) = 1/2`, so that tail is at least about
0.45 (Boost's `a > -0.4/ln x` and `a > 0.75 x` left a `Q = 1 - P` down to
0.24, 10 ulps measured at `a = 0.4615`, `x = 0.6117`); above it, at least
0.3.

- The series and the fraction were first summed forward. A running product of
  rounded ratios carried about `n/4` ulps into the dominant terms (4.5 ulps
  measured at `a = 5.4`, `x = 4.07`) and Lentz's forward fraction about `n/2`
  (40 ulps at `a = 0.05`, `x = 1.8`). Both are now evaluated backward, where
  each level damps the error of the one inside it. The series still finds its
  length in a forward pass (a pass costs one division per term, without a
  dependence between them). The fraction's backward evaluation has a division
  per level in its dependence chain, so a forward pass doubled its cost; its
  depth is now known in advance: the tail at depth `n` is damped by about
  `exp(-4 sqrt(n x))` on its way up, with a slower start near the transition,
  and `max((1.7 + 9.3/sqrt x)^2, min(24, 13 sqrt(a/(x - a)) + 3))` (the
  second term scaled by `(200/a)^(1/4)`, plus one, above `a = 200`) is fitted
  to the smallest depths with a truncation below `2^-57`, computed at 30
  digits on a grid over the region, with a level to spare
  (`generate_incomplete_gamma_beta.py --fraction-depths` recomputes them).
  The unit tests check on random points that a deeper evaluation changes the
  value by no more than its rounding. `Q(0.05, 1.8)` went from 857 to 400 ns.
- The fraction is slowest for small `a` just above `x = 1.1` (112 levels); for
  `a <= 0.3`, `x < 1.5` the small-`a` form, about 20 terms, takes over and
  measures as accurate (at most 2.1 ulps where the fraction reached 2.8). For
  larger `a` its rounded `O(a)` terms beside a cancelling sum reach 6 ulps
  there, so the fraction stays.
- In the small-`a` form `G + S -> -E_1(x)` as `a -> 0`, which is five times
  smaller than its terms near `x = 1`; Euler's constant, `ln x` and the first
  four terms of `S` are double words (10 ulps measured before, 2 after).
- Temme's coefficients `c_k(eta)`, k = 0..11, are power series in `eta`
  derived by the generator in exact rational arithmetic: `lambda(eta)` by
  series reversion of `lambda - 1 - ln lambda = eta^2/2`, `c_0 = 1/(lambda -
  1) - 1/eta`, `c_k = c_(k-1)'/eta + (-1)^k g_k/(lambda - 1)` with the
  Stirling coefficients `g_k` of `Gamma*`; the `1/eta` poles of the two terms
  must cancel exactly, which the generator asserts. Each series is truncated
  where its tail is below `1e-21 * 20^k` at `abs(eta) <= 0.48`. The truncated
  expansion is checked against mpmath on `a` from 20 to 1e5 and
  `sigma = (x - a)/a` from -0.4 to 0.4: the worst relative error of the
  returned tail is 8.8e-19. The `erfc` argument `sqrt(a phi)` is a double word
  whose low part enters through `erfc'`.

## Incomplete beta (`incbeta.rs`)

The region logic and the expansions are those of `BRATIO` (`DiDonato` and
Morris, ACM TOMS 708, 1992, as maintained in R's `toms708.c`): `bpser`
(power series), `bup` (finite sum shifting `a`), `bfrac` (continued fraction),
`bgrat` (large `a`, `b <= 1`, through incomplete gamma functions), `basym`
(Temme's uniform expansion for `a, b >= 100` near the mean, at most 20 terms),
`apser` and `fpser` (vanishing parameters). Changes from `BRATIO`:

- the prefactor above, for every method;
- `apser` (`a < 2.2e-16 min(1, b)`, `b x <= 1`) keeps the second order in
  `a`. With `c = ln x + psi(b) + gamma + J`, `T_j = (1 - b)_j x^j / j!`,
  `J = sum T_j / j` and `K = sum T_j / j^2`, expanding `x^a`, `1/B(a, b)` and
  `int_0^x t^(a-1) ((1 - t)^(b-1) - 1) dt` in `a` gives `1 - I_x = w - w^2/2 +
  a^2 (J^2/2 + K - (psi'(b) - zeta(2))/2)`, `w = -a c`. `BRATIO` returns `w`,
  whose dropped `a c^2/2` is a relative error of up to 460 ulps at
  `a = 2.2e-16`, `x = 1e-300` (`I_x(a, 1) = x^a`); the next order is below
  `(a c)^2 < 3e-26`. `c` is a double word: `ln x` and `psi(b)` cancel to
  `|c| >= 0.19` near `b x = 1`, where the crate's `f64` `digamma`, the
  rounded `b x` and the first terms of `J` cost up to 78 ulps measured
  (`a = 1e-87`, `b = 7262`). So `psi(b) - ln z` comes from the recurrence to
  `z = b + n >= 10` and the asymptotic series with double-word reciprocals,
  `ln x + ln z` is one double-word logarithm of `x z` (of the exact
  `b x` from 10 on), and the first four terms of `J` are double words;
- where `a + b` overflows (both parameters above `2^970`), every expansion
  would form it; the distribution's width `sqrt(a b/(a + b)^3)` is then below
  `2^-480`, far inside the spacing of `x` near the mean `a/(a + b)`, which no
  representable `x` approaches closer than about `2^-110` unless it equals
  it, so the function is evaluated, and inverted, at `a/4`, `b/4`, which
  keeps the mean and gives the same 0, 1/2 or 1 (`I_(1/2)(9e307, 9e307)` was
  0 and its complement 1);
- `bup` multiplies its growing terms as double words (34 ulps measured before
  at 25 terms) and carries the sum's binary exponent into the prefactor, so a
  prefactor that alone underflows (`b = 51849` far below its mean) still gives
  the representable product;
- `bfrac` evaluates the fraction backward after a forward pass finds its depth
  (9 ulps measured before through the rescaled forward convergents);
- `bgrat` forms `u = x^nu (-ln x)^b / B(a, b)` from the accurate prefactor and
  takes the scaled `Gamma(b, z) e^z z^-b` from the incomplete gamma fraction,
  so the rounding of `z = -nu ln x` does not reach the result through `e^-z`;
- for `a, b <= 1`, `bpser` computes `I_x` directly only while `x^a <= 0.5`,
  not `0.9`: above 0.5 the complement is computed directly, where `BRATIO`
  formed a complement down to 0.1 as `1 - I_x` (26 ulps measured);
- `basym` uses `erfcx` (`exp(x^2) erfc(x)` with a double-word square, and an
  asymptotic series beyond 26), and every term grouping that could overflow
  for parameters near `f64::MAX` is regrouped.

## `ln B(a, b)`

With `a <= b`: both below 10, `ln(a b B) - ln a - ln b` from exact-argument
gammas; `a < 10 <= b`, `ln Gamma(a) - a ln b - ((a + b - 1/2) ln(1 + a/b) - a
+ D(a + b) - D(b))`, so `ln Gamma(b) - ln Gamma(a + b)` never cancels; both at
least 10, `TOMS` 708 `betaln`, every term of one sign.

## Inverses (`inverse.rs`)

Halley's method on `G(u) = ln(T(e^u)/t)` for the tail `T` whose target `t` is
at most 1/2, `u = ln v`. Lower tails behave like `v^a` and the upper gamma
tail like `e^-v`, so `G` is close to linear and Halley converges in a few
steps even for `t = 1e-300`. `G` is formed as `ln(T/t)`, not `ln T - ln t`,
which near a root of a deep tail would carry hundreds of ulps. The derivative
of the lower tail with respect to `u` is the prefactor (over `y` for the beta
function), and its logarithmic derivative `a - x` or `a - (b - 1) x/y`, so a
Halley step costs no more than a Newton step. Steps stay inside a bracket
kept from the function values; a step that leaves it bisects geometrically,
so every input terminates within the cap.

Initial estimates: for `gamma_p_inv` the power form `(t Gamma(a + 1))^(1/a)`
(a lower bound) and, for `a > 1`, Wilson-Hilferty's cube with Abramowitz and
Stegun's 26.2.23 normal quantile; for `gamma_q_inv` deep in the tail the fixed
point of `x = -ln q - ln Gamma(a) + (a - 1) ln x + ln(1 + (a - 1)/x)`. For
the beta function the root is found in `x` when it is at most 1/2 and in
`y = 1 - x` otherwise (comparing the smaller tail with its value at 1/2), so a
root near 0 keeps its relative accuracy; the estimates are
`(t a B(a, b))^(1/a)` and Cephes `incbi`'s normal approximation for `a, b > 1`.

## Accuracy

`scripts/generate_incomplete_gamma_beta.py` writes the coefficient tables and
the fixtures: references at exact binary64 inputs to about 50 digits, stored
as `hi + lo`. `P`/`Q` come from mpmath's `gammainc` for the smaller tail, or
from Kummer's series at a precision that keeps the complement; `I_x` from an
80-digit evaluation of DLMF 8.17.22 (more digits for a parameter below
`1e-10`, whose complement is about that parameter) on the side of
`(a + 1)/(a + b + 2)` where it converges (mpmath's `betainc` takes minutes at
`10^6`), cross-checked against `betainc` on a sample (agreement 1.3e-51) and,
for the `apser` rows, against the closed forms `I_x(a, 1) = x^a` and
`I_x(a, 2) = x^a (1 + a (1 - x))`; inverse roots from bisection in `ln v` at
25 digits and Newton steps at 80. The fixtures cover `a` from 1e-3 to 3e8 for
the gamma function and `a, b` from 1e-300 to 1e6 for the beta function,
centre, transition and tails to about 1e-300: fixed grids, both sides of each
method switch, the `apser` closed forms with `a` from `1e-20` to `2.2e-16`
(and `1e-300`) and `x` down to `1e-300`, pairs whose sum `a + b` is not a
binary64 value (so `1/Gamma(a + b)` needs its correction; removing it fails
the beta test at 25 ulps), and seeded random points off the grids (400 gamma,
600 beta, 150 `ln_beta`): 1109 gamma rows, 2043 beta rows, 255 `ln_beta`
pairs up to `1e300`, 154 gamma and 360 beta inverse targets.

Measured maxima on the fixtures, in ulps of the result (a reference below the
normal range is only required to underflow), and on further random points
not in the fixtures (12 000 gamma, 8 000 beta and 18 000 `ln_beta` points,
6 000 in the `apser` region, 600 inverse targets; the sweeps are the
generator's random draws with other seeds, checked against the same
references):

| Function | Region | fixtures | random points |
| --- | --- | --- | --- |
| `gamma_p` | `a < 1`; `1 <= a <= 20`; Temme region; `a > 20` elsewhere | 1.93; 1.78; 1.47; 1.84 | 2.23; 3.21; 2.21; 1.86 |
| `gamma_q` | same | 3.08; 2.91; 1.79; 1.81 | 2.89; 3.62; 3.42; 2.25 |
| `ibeta` | by parameter size (ten regions in `incomplete.rs`) | 2.31 to 4.41 | 1.68 to 7.15 |
| `ibetac` | same | 1.88 to 4.79 | 1.36 to 6.01 |
| `ibetac` | `apser`, `a < 2.2e-16 min(1, b)` | 1.34 | 1.83 |
| `ln_beta` | `abs(ln B) >= 1`; near a zero (units of `2^-53`) | 1.47; 3.70 | 3.04; 5.42 |
| `gamma_p_inv`, `gamma_q_inv` | ulps of the root over `max(1, conditioning)` | 1.26; 1.24 | 2.25; 1.59 |
| `ibeta_inv`, `ibetac_inv` | same | 2.51; 1.72 | 2.66; 3.92 |
| `f32`, all forward functions | `f32` ulps on 541 binary32-input values | 0.495 | |

The conditioning of a root is `abs(t / (x T'(x)))`; for small `a` the lower
tail is close to `x^a`, so the root is `t^(1/a)` and inherits `1/a` times the
target's error.

The test bounds are the fixtures' maxima rounded up plus one ulp: regression
bounds, not derived error bounds; the single-precision bound is half an
`f32` ulp plus `1e-6` for the `f64` error, which a rounding of a result
within a few `f64` ulps cannot exceed. Nothing here is a proof; the only
analytic bounds are the series truncations (the coefficient tables' checks,
the `2^-61` to `2^-70` remainders stated on the double-word series). The
random points' worst `I_x` errors are at `bpser` with both parameters near 10
and `x` near 0 (7.15 ulps at `a = 9.449`, `b = 10.18`, `x = 3.96e-5`) and at
`bup` and `bgrat` with one parameter below 1 (6.0 ulps).

## Work

No allocation. Each data-dependent loop has a cap; the largest counts measured
over the deterministic pseudo-random grids of `traits/special/tests.rs`
(200 000 gamma, 100 000 beta and 20 000 inverse evaluations over the whole
parameter range) are asserted to stay within a quarter above:

| Loop | Cap | Measured max |
| --- | --- | --- |
| gamma series (forward pass; the backward pass repeats it) | 500 | 74 |
| gamma continued fraction (backward from `fraction_depth`) | 112 by construction | 112 |
| small-`a` series | 500 | 21 |
| beta `bpser`, `apser`, `fpser`, `bfrac` (depth) | 1000; 2000 for `bfrac` | 113 (`bpser` on the complement), 67 for `bfrac` |
| inverse Halley steps | 100 | 14 |

Fixed loops: Temme's gamma expansion 12 terms, `bup` at most 40 terms,
`bgrat` at most 30 terms (O(n^2) coefficient recursion), `basym` at most 20.
Release timings on the development machine (x86-64 without the `fma` target
feature, so double-word products use Dekker's split; `cargo bench -p eunomia
--bench incomplete_gamma_beta`): forward gamma 160 to 550 ns (the fraction at
`a = 0.5`, `x = 1.1`, 112 levels; it was 1.3 us with a forward pass, and
`Q(0.05, 1.8)` went from 857 to 400 ns), forward beta 105 ns (`bpser`) to
1.3 us (`bup` plus `bgrat`), `apser` 250 to 510 ns, `ln_beta` 60 ns, inverses
0.25 to 3.3 us. The double-word prefactors cost the plain series about
15 ns (145 to 160 ns) and the large-parameter beta paths about 5 to 10%.

## Limits

- The accuracy figures are measurements on fixtures and random samples, not
  proofs; regions between the sampled points can be worse.
- The beta function's power series, finite sums and incomplete-gamma
  expansion still multiply several rounded factors: up to 7.15 ulps measured
  at `bpser` with both parameters near 10 and `x` near 0, and 6 ulps at `bup`
  and `bgrat` with one parameter below 1.
- In the `a, b <= 1` and `min(a, b) <= 1` regions where `BRATIO` computes an
  `I_x` up to 0.7 directly (`(x b)^a <= 0.7`), the complement (at least 0.3)
  carries up to about 2.4 times that error (up to 4.8 ulps measured).
- For `max(a, b) < 10` the beta prefactor and `ln_beta` take `a b B(a, b)`
  from a product of rounded gamma factors. As double words they measured up
  to 1.5 ulps better, but cost 75 to 170 ns more (more than the whole of
  `bpser`), so they are not used: `ln_beta` near its zeros reaches 5.4 units
  of `2^-53` (absolute), and 3 ulps elsewhere where `ln Gamma(a) - a ln b`
  cancels against the excess term for a parameter just above 10.
- Results below the normal range lose precision gradually.
- `ln_beta` near its zeros (`B(a, b)` near 1) is accurate absolutely, not
  relatively.
- An inverse's error grows with the conditioning of its root, as any
  inverse's must.
- `apser` (about 1.8 ulps now) costs 250 to 510 ns, where `BRATIO`'s first
  order took 50 to 120 ns: the double-word `psi`, logarithm and series terms
  are what removes its cancellation error.

Sources: DLMF 5.7.1, 5.11, 8.7.1, 8.8.5, 8.9.2, 8.12, 8.17.20, 8.17.22;
A. R. `DiDonato` and A. H. Morris, ACM TOMS 12 (1986) 377 and TOMS 18 (1992)
360 (Algorithm 708); N. M. Temme, SIAM J. Math. Anal. 10 (1979) 757 and
Special Functions (1996); Boost.Math `gamma_incomplete_imp` and
`find_inverse_gamma`; R's `toms708.c`; Cephes `incbi`.

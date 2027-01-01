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
  `lambda = a - (a + b) x` come from error-free sums and products (Dekker's
  product where fused multiply-add is not one instruction; a factor beyond
  `1e299`, which would overflow Veltkamp's split, moves `2^128` to the
  other factor, which is then below `2^31`, so the residual is exact on
  every target and the results do not depend on the `fma` target feature
  there: without it, `lambda` near the mean of parameters from `1e299` on
  was the rounding of `(a + b) x`, about `1e133` widths of the
  distribution, and `I_x` came out 1/2 or the opposite tail),
  `t - ln(1 + t)` from `t z - 2 z^3 sum z^(2j)/(2j + 3)`, `z = t/(2 + t)`, for
  `|t| <= 1/2` (leading terms in double words) and from a double-word
  logarithm (`2 atanh` of the reduced argument) elsewhere.
- `lambda`, `(a + b) x` and `(a + b) y` are formed from whichever of `x`
  and `y = 1 - x` is the exact input (`lambda = (a + b) y - b` when it is
  `y`), never from the double word `1 - y`: the product of `a + b` with
  that double word rounds its cross term, `(a + b) y`, which near the mean
  is the smaller parameter, and `lambda` then cancels at the size of
  `a + b`, an absolute error of about `2^-53 min(a, b)` against a width of
  `sqrt(min(a, b))`. Near the mean of a skewed pair (`b/a` from about
  `1e16`, where `y` holds all its information in the low word) that was
  587 ulps at `1 - I_1.002e-16(1e6, 1e22)` and the wrong tail at
  `I_1e-230(1e60, 1e290)` (1/2 for 1). Of `(a + b) x` and `(a + b) y`, the
  side of the exact input is formed from exact products as well: taken as
  `a - lambda` it kept only `lambda`'s low word, a relative `2^-53` once
  `(a + b) x < 2^-53 a`, which `a ln(px/a)` multiplied by `a` (20 ulps at
  `I_1.39e-20(12.2, 4390)`). With both, ordinary inputs give the outputs of
  the code before this change (bit-identical on 150 000 random beta points
  with parameters from `1e-3` to `1e5`).
- A subnormal exact input (`x` or `y` below `2^-1022`) is scaled by `2^600`
  before its products with the parameters are formed, and `600 ln 2` is
  taken off the logarithm of `(a + b) x`; the ratio `(a + b) x / a` is
  compared with the range scaled by `2^600` too, so it is not formed on the
  subnormal grid unless it is in range (each subnormal operation is a
  microcode assist on x86). Where the scaled ratio overflows or exceeds the
  scaled upper bound (a parameter far below `(a + b) x`, as at
  `(1.96e-160, f64::MAX, 2.2e-308)`), `(a + b) x` is itself normal and the
  unscaled form is used; before that guard an infinite ratio made the
  complement wrong in its leading digit there, a region the random points
  below missed because their large-`b` band stopped at `b x = 0.7`.
  On that grid the products kept only their bits above `2^-1074` (about
  six of `(a + b) x` at `x = 1e-323`, `a + b = 24.25`), and
  `I_1e-323(0.05, 24.2)` came out a relative `5e-4` off (`3.6e12` ulps).
  Normal inputs take the same operations as before.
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
  series of `1/Gamma(1 + a)` (DLMF 5.7.1), with `e^-a` folded into the
  exponent as an exact double word (rounded, that shift put half an ulp of
  `a` into the exponent: up to 4 ulps of the result for a smaller parameter
  just below 10). `1/Gamma(a + b)` for small sums is corrected by
  `psi(s) e` for the residual `e` of the rounded sum `s`.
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
  value only within rounding (at most 2 `f64::EPSILON`, 1.0 measured on
  67 737 points). `Q(0.05, 1.8)` went from 857 to 400 ns.
- The fraction's last step, `1/((x - a) + 1 + t_1)`, cancels just above the
  transition (`t_1` near -0.75): in double precision the rounding of
  `x + 1 - a` made the fraction's own error up to 5.1 ulps for `a <= 20`.
  `x - a` is an exact two-sum, the last sum a double word, and
  `Q = prefactor / denominator` one double-word quotient. Near the
  transition the series' first ratios `x/(a + k)` are close to 1, so the
  roundings of its outer levels added up to 3.4 ulps of the sum at `a`
  near 15; its first two levels are double words and the sum is rounded
  once with the prefactor. Neither Temme's region nor the switch needed
  to move: with these, the fraction just above the transition and the
  series below it measure as accurately as Temme's expansion (which with
  its twelve terms is accurate only from `a` about 15 on: 2.8 ulps of
  truncation at `a = 12`, 26 at `a = 10`).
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
  `b x` from 10 on), and the first four terms of `J` are double words. For
  a subnormal `x`, `x z` and `b x` are formed from `2^600 x` and `600 ln 2`
  is taken off the logarithm: rounded on the subnormal grid, they put `2.0e9`
  ulps into `1 - I_4.4e-322(1e-20, 0.7)`;
- where `a + b` overflows (both parameters above `2^970`), every expansion
  would form it; the distribution's width `sqrt(a b/(a + b)^3)` is then below
  `2^-480`, far inside the spacing of `x` near the mean `a/(a + b)`, which no
  representable `x` approaches closer than about `2^-110` unless it equals
  it, so the function is evaluated, and inverted, at `a/4`, `b/4`, which
  keeps the mean and gives the same 0, 1/2 or 1 (`I_(1/2)(9e307, 9e307)` was
  0 and its complement 1). This holds on every target only because
  `lambda` near the mean keeps the exact residual of `(a + b) x` (see the
  prefactor): without it, on 15 doubles around the mean of random pairs,
  2.5 to 4% were wrong from `1e300` on and with overflowing sums;
- `bup` multiplies its growing terms as double words (34 ulps measured before
  at 25 terms) and carries the sum's binary exponent into the prefactor, so a
  prefactor that alone underflows (`b = 51849` far below its mean) still gives
  the representable product. For a subnormal `y` its `x` is taken as 1 (a
  relative `y`, which its at most 40 factors of `x` leave far below an ulp),
  so the loop's products take no subnormal operands;
- `bfrac` evaluates the fraction backward after a forward pass finds its depth
  (9 ulps measured before through the rescaled forward convergents);
- `bgrat` forms `u = x^nu (-ln x)^b / B(a, b)` from the accurate prefactor and
  takes the scaled `Gamma(b, z) e^z z^-b` from the incomplete gamma fraction,
  so the rounding of `z = -nu ln x` does not reach the result through `e^-z`.
  The exit for `b z == 0` (which returned `w` alone) is gone: `z` enters the
  terms only as a summand and through the scaled gamma term, so nothing is
  skipped (`b z` underflows for both parameters tiny with a normal `x`:
  `1 - I_1.47e-305(7.0e-25, 1.04e-9)` was `5e9` ulps off). For a subnormal
  `y` (a subnormal `x` whose complement is computed directly from the
  exchanged pair), `z = nu y` would be rounded to a multiple of the least
  subnormal, and `u`, which holds `y^b`, can underflow where the scaled
  gamma term, which holds `z^-b`, overflows. With `b z` underflowing too,
  the exit returned `w` (`1 - I_1e-315(1e-12, 20)` was 0 for `7.2e-10`, and
  its inverse 0 for a root near `1e-315`); otherwise the rounded `z` cost
  `1.4e7` ulps at `1 - I_1e-320(1e-4, 2)`. So `u` is folded into the terms:
  the first is `x^a y^b z^-b / B` from the prefactor's exponent with
  `b ln z` added (`ln z = ln(nu y)` from the exact `y`, the two powers
  cancelling in double words) times `Gamma(b, z) e^z`, which below
  `z = 2^-64` is `(1 - z^b/Gamma(1 + b)) Gamma(b)`, computed as
  `-(expm1(b ln z) + h e^(b ln z))/(b (1 + h))` with `h = 1/Gamma(1 + b) -
  1` (the next term of `Q(b, z)` is about `z` times smaller; the two terms
  cancel by at most a factor 1.014), and above it (`nu > 2.4e288`) the
  scaled gamma term of the rounded `z` times `z^b`. The recurrence's `t`
  starts at `u` rather than 1, and `ln x` (whose square underflows) and a
  `z` below `2^-64` (lost beside `b + 2n + 1`) enter it as 0, so it takes
  no subnormal operands;
- for `min(a, b) <= 1` no tail is `1 -` a value much above 1/2. `BRATIO`
  bounds the tail it computes only in some branches: its `x0^a0 <= 0.9`
  formed a complement down to 0.1 as `1 - I_x` (26 ulps measured), its
  `a0 >= min(0.2, b0)` one of 0.15 (17.4 ulps at `I_0.5418(0.8703,
  0.2265)`), and its `b0 > 1` branches left complements of tails up to
  0.72. For `a0, b0 <= 1` with `x0^a0 > 1/2` (below it `I_x0 <= x0^a0`)
  the tail to compute follows from `bpser`'s own factor `x0^a0/(a0 B)`
  and three terms of its series with a geometric bound for the rest, the
  two directions sharing `a0 b0 B(a0, b0)`; elsewhere `BRATIO`'s tail is
  computed first and, if it came out above 1/2, the other one directly
  (`bpser`, `bpser` plus `bup`, `bpser` on the complement, `bgrat`, or
  `bup` plus `bgrat`, each valid there). One case keeps a complement:
  `b0 >= 40` with `b0 x0 > 0.7`, where no direct method for `I_x0` avoids
  cancelling, and `I_x0`, close to `P(a0, b0 x0) >= P(1, 0.7)`, is about
  0.45 or more, so `1 -` its complement costs at most about 1.2 times
  that complement's error;
- for `a, b > 1` the side is chosen at the mean, as in `BRATIO`: the tail
  computed is the one on `x`'s side of `a/(a + b)`, which is at most
  `1 - 1/e = 0.632` (approached for `a` near 1 and a large `b`; checked on
  a grid against mpmath), so the other tail carries at most 1.72 times
  its error;
- `basym` uses `erfcx` (`exp(x^2) erfc(x)` with a double-word square, and an
  asymptotic series beyond 26), and every term grouping that could overflow
  for parameters near `f64::MAX` is regrouped.

## `ln B(a, b)`

With `a <= b`: both below 10, `ln Gamma(a) + ln Gamma(b) - ln Gamma(a + b)`,
each a double word and the last for the rounded sum `s` corrected by
`psi(s) e` for its residual `e`; `a < 10 <= b`, `ln Gamma(a) - a ln b -
((a + b - 1/2) ln(1 + a/b) - a + D(a + b) - D(b))`, so `ln Gamma(b) -
ln Gamma(a + b)` never cancels, with `ln Gamma(a)` and `a ln b` double
words; both at least 10, `TOMS` 708 `betaln`, every term of one sign.
`ln Gamma(a)` for `a < 22` is `-ln a - ln(1 + h(a))` or `ln(product) -
ln(1 + h(f))` with `ln_split` logarithms: `k ln 2` as an exact double word
plus one rounded `ln m`, an absolute error below `2^-55`, cheaper than a
full double-word logarithm. The rounded forms these replace were the limit
near the zeros of `ln B` (`B(a, b)` near 1): `B a b` as a product of three
rounded gamma factors left up to 6.1 units of `2^-53`, and `a ln b` with
half an ulp of `ln b` up to 10.8 for a huge `b`.

## Inverses (`inverse.rs`)

Halley's method on `G(u) = ln(T(e^u)/t)` for the tail `T` whose target `t` is
at most 1/2, `u = ln v`. Lower tails behave like `v^a` and the upper gamma
tail like `e^-v`, so `G` is close to linear and Halley converges in a few
steps even for `t = 1e-300`. `G` is formed as `ln(T/t)`, not `ln T - ln t`,
which near a root of a deep tail would carry hundreds of ulps. The derivative
of the lower tail with respect to `u` is the prefactor (over `y` for the beta
function), and its logarithmic derivative `a - x` or `a - (b - 1) x/y`, so a
Halley step costs no more than a Newton step. Steps stay inside a bracket
kept from the function values; a step that leaves it bisects (geometrically
across orders of magnitude, arithmetically once the ends are within a
factor of two, so the bracket can close to two adjacent doubles), so every
input terminates within the cap.

A step below `1e-13` in `u` counts as converged only while `abs(G) <=
1e-6`. Where the distribution is about as narrow as the spacing of its root
(parameters near `1e30`), `ln T` changes by order one across a few ulps, and
a step of `1e-13`, hundreds of ulps, had been taken for convergence:
`gamma_q_inv` was 492 ulps from the root at `a = 1.4e29`, `ibeta_inv` 456 at
`a, b` near `1e33`. A tail within `4 EPSILON` of the target (`abs(G)`)
ends the iteration with that Halley step: where the root is badly
conditioned (a tail nearly flat in `v`, as with a vanishing parameter) the
steps from there are that rounding over a small slope, above `1e-13`, and
following them took 51 steps of noise and bisection at
`ibeta_inv(1.6e7, 0.00106, 0.326)`.

Narrower still, the tails at every double near the root saturate to 0 and 1
(or 1/2) and give Halley nothing to work with; there the leading-order
normal deviate `z = sign(v - mean) sqrt(2 E(v))`, `E` the prefactor's
exponent, places the root whenever `dz/du > 1000` (`dz/du = (x - a)/z` for
the gamma function, `-lambda/((1 - v) z)` for the beta function): the next
point is the root of `z(v) = Phi^-1(t)`, found from the exponent alone,
which costs a fraction of a tail. Newton on `z` in `u` is exact near the
mean, where `z` is close to linear, but above the mean of a skewed pair `E`
grows like `v` (then like `v^2`), `z` like `sqrt(v)`, and Newton on `z`
moved `u` by about 2 per step: with `lambda` corrected (see the prefactor),
`ibetac_inv(8.3e34, 1.1e154, 4.4e-38)` still took the 100 steps of the cap
and returned `6.5e-119` for `7.3e-120`. `E` is convex in `v` and in `u`
(`d^2 E/dv^2 = a/v^2 + b/(1 - v)^2`, `d^2 E/du^2 = b v/(1 - v)^2` for the
beta function, `a/x^2` and `x` for the gamma function), so from beyond the
root Newton on `E` in either variable does not cross it; the farther of
those two steps is the fallback, and Newton on `ln E` (exact where `E` is a
power of `v`) and on `z` are tried first and kept where they go farther
without crossing, or cross but halve the distance. From the other side of
the mean the same steps aim at the root's mirror image `-z_t`, from which a
step on `z` crosses the mean (aiming at the root itself, they took the
64-evaluation cap at `ibetac_inv(2.2e211, 3.0e32, 6.6e-241)`, solved in
`1 - x`). A step past an end of the bracket that the tails keep checks the
deviate there: beyond it (the normal approximation's error), the end's
neighbour is the answer; short of it, `z` is interpolated in `u`. Two steps
that fail to halve the distance bisect. The largest count of exponent
evaluations for one such root on the sweeps under Work is 10 (cap 64,
asserted unreachable in debug builds). Without this, bisecting the bracket
from `[0, 1/2]` down to two adjacent doubles took up to 57 steps for
parameters from about `1e30`.

When two adjacent doubles bracket the root, the nearer is returned: from
the deviates where they differ by more than `1e-3` (parameters above about
`1e25`, where the normal approximation's error is far below that), else
from `abs(ln(T/t))` at each end (the tails only then evaluated). A beta root
above 1/2, found in `1 - x` on a grid twice as fine, is `1 - y` rounded once
and then the nearer of the two doubles around it wherever their deviates
differ by `1e-12` or more (the tails change by about that, far above their
own error; below it either double is within an ulp). With the threshold at
`1e-8`, 238 of 4000 beta roots with parameters from `1e4` to `1e22` were
the farther double, all above 1/2 (and 2 below it); at `1e-12`, 71 above
1/2 still are, where the deviates of the two doubles differ by less than
that. And `0.5 + (0.5 - y)`, rounded twice,
returned 1 for `y` just above `2^-54`
(`ibeta_inv(5.2e227, 3.4e211, 0.249)`). So the roots of narrow
distributions are correctly rounded (checked against the normal quantile
with its first Cornish-Fisher term, which is exact to far below an ulp from
`1e24` on, on 280 beta targets per scale from `1e25` to `8e307` and 200
gamma targets per scale from `1e26` to `1e300`, on the skewed pairs below,
and in the fixtures), and well-conditioned roots (leaving out those above
1/2 where the neighbours' deviates differ by under `2e-12`) are the nearer
double in all but a few in a thousand draws (a Halley step that stops within the
evaluation noise of the root on its farther side; 0 of 3000 gamma and 2 of
2736 beta roots with parameters from `1e4` to `1e22` in the unit tests).

Vanishing parameters: a lower tail behaves like `v^a`, so for `a = 1e-300`
a step in `u` of hundreds is ordinary, and a root can lie below the
subnormal range. Steps move `v` by `v e^delta` (`expm1` rounds to -1 from
`delta` about -37, and `v (1 + expm1(delta))` was then 0 and the step
thrown away for a bisection by 16: `gamma_q_inv(1e-300, 1e-100)` ran into
the cap and returned `1.4e-120` for a root that underflows). A step that
underflows is tried at the least subnormal, and a root found below that
returns 0 or the least subnormal from the local power law of the tail; a
bracket whose lower end is still 0 bisects by a descent that squares its
factor (`2^-4`, `2^-8`, `2^-16`, ...) and goes to the least subnormal at
once where the tail did not change over the last descent; an initial
estimate that underflows starts there instead of returning 0 (for a tiny
`a`, `ln a + ln B(a, b)` cancels and its rounding over `a` can be any
size: `ibetac_inv(9.4e-18, 8.2e237, 2.9e-100)` returned 0 for a root of
`2.3e-236`). If the cap were reached, the bracket's end nearer the target
would be returned rather than the last iterate (asserted unreachable in
debug builds). For a narrow distribution whose prefactor exponent at 1/2
exceeds 1500, the side of 1/2 the root is on follows from the mean, and
the evaluation at 1/2 is skipped (that exponent is at most `(a + b) ln 2`,
so it is not even computed for `a + b <= 2100`). At the other end, a gamma
root above `f64::MAX` (for `a` near it, within some 40 standard deviations
of `a`, far below half the spacing there) returns `f64::MAX`; the bisection
toward an infinite upper end once overflowed there and left through the
unconverged path.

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
`I_x(a, 2) = x^a (1 + a (1 - x))`; for parameters above `1e30` near the mean,
where the fraction would need about `sqrt(a)` terms, from the normal deviate
of `x`, beyond 60 (so both tails are 0 or 1 in binary64) except at an exact
mean; for skewed pairs (the smaller parameter at least 40, the larger at
least `1e12` times it), where the fraction near the mean would need about
`sqrt(min(a, b))` terms at hundreds of digits, by tanh-sinh quadrature of
the density in the deviate `(t - mean)/sd`, each tail from `x` outwards to
`e^-200` of its density, over pieces a quarter of a unit wide each scaled by
its largest density (mpmath's quadrature stops on an absolute tolerance;
unscaled, a tail of `1e-99` came out `8e-7` off), checked against the
fraction on six pairs where that is affordable, deep tails included
(agreement to the 50 digits kept); and with `log10(max ln max)` more digits
for a parameter beyond about `1e19`, whose `ln B` cancels to the exponent.
`Q` for `a < 1e-10` is mpmath's `gammainc` of the upper tail directly
(`1 - P` lost it below `a`). Inverse roots come from bisection in `ln v` at
25 digits and Newton steps at 80, and from `1e24` on from the normal
quantile with its first Cornish-Fisher term (for skewed pairs too: the next
terms are a relative `min(a, b)^-3/2` of the root). For beta with `a = 1`,
the generator inverts `1 - (1 - x)^b` directly at 400 digits. When `b = 2`
and `t = 2^-1074`, the `t^2/8` term puts the root just above `t/2`.
Rounding subnormal values directly in units of `2^-1074` preserves which
side of a midpoint they lie on.

The fixtures cover `a` from 1e-3 to 3e8 for the gamma
function and `a, b` from 1e-300 to `f64::MAX` for the beta function, centre,
transition and tails to about 1e-300: fixed grids, both sides of each method
switch, the `apser` closed forms with `a` from `1e-20` to `2.2e-16` (and
`1e-300`) and `x` down to `1e-300`, pairs whose sum `a + b` is not a binary64
value (so `1/Gamma(a + b)` needs its correction; removing it fails the beta
test at 25 ulps), the seven doubles around the mean of twelve pairs from
`1e300` up (four with an overflowing sum), and seeded random points off the
grids, generic (400 gamma, 600 beta, 150 `ln_beta`) and targeted where the
errors were largest (240 gamma with `a` from 8 to 20 at `x` within `3 sqrt(a)`
of `a` and the fraction just outside Temme's region; 360 beta in the band of
`BRATIO`'s `a0 >= min(0.2, b0)` complement, with the smaller parameter in
`[6, 12)`, and with both parameters below 1; 120 `ln_beta` with one huge and
one small parameter or within `1e-3` of `B(a, b) = 1`), the third review's
reproducers and seeded draws around them (72 skewed beta rows with the
larger parameter `1e15` to `1e250` times the smaller, from 100 to `1e60`,
at `x0 + k sd` for `k` in `[-10, 10]` and at the doubles around `x0`, half
mirrored; 48 where `min(a, b) <= 1` computes the other tail after the
first came out above 1/2; 60 with a parameter from `1e-300` to `1e-3`;
inverse targets: 32 skewed narrow beta pairs, 60 beta and 40 gamma with
such tiny parameters), and the fourth review's subnormal arguments (a table
of its own: the eight reproducers and 450 seeded draws at subnormal `x`,
log-uniform in the binary exponent, in three kinds: `a` from `1e-3` to 40
against `b` from `1e-3` to `1e300`, where the lower tail is the small one
and the expansions take `x` as their `x`; `a` from `1e-20` to `1e-3` against
`b` from `1e-2` to `1e300`, where the complement is computed directly from
the exchanged pair, with the subnormal argument as the expansions' `y`; and
`a` from 0.9 to 1.3 against `b` from `1e-3` to `1e5`, whose lower tails are
subnormal themselves or below the subnormal range; and 44 beta inverse
targets with subnormal roots, the three reproducers among them): 1361
gamma rows, 2669 beta rows and 458 at subnormal `x`, 375 `ln_beta` pairs,
299 gamma and 648 beta inverse targets (144 and 237 of them random, 24
gamma and 60 beta from distributions as narrow as their roots' spacing,
where the tests require the correctly rounded root). Two runs of the
generator write identical files.

Measured maxima, in ulps of the result (a reference below the normal range
is only required to underflow), on the fixtures and on fresh random points
not in them (the generator's draws and the targeted ones with other seeds,
checked against the same references): 72 000 gamma points (`a` from 1e-3 to
3e8, a third of them at `a` from 3 to 25 around the transition), 96 600 beta
points (parameters from 1e-3 to 1e5, a sixth in each targeted region, and
4000 more in each of the first two), 16 000
in the `apser` region, 80 000 `ln_beta` pairs (these with the code before the
third review; the forward beta outputs since are bit-identical to it on
150 000 fresh points with parameters from `1e-3` to `1e5`, and the gamma
function and `ln_beta` are unchanged); 1200 skewed beta points near the mean
(the smaller parameter from 100 to `1e60`, the larger `1e15` to `1e250`
times it, at `x0 + k sd` for `k` in `[-8, 8]` or at the doubles around
`x0`, about 670 of them with neither tail saturated) and 2000 with a
parameter from `1e-300` to `1e-3`; 1500 inverse targets (750 gamma, 750
beta) with parameters from `1e-3` to `1e7` and `1e5`, 400 skewed narrow beta
targets and 600 with a parameter from `1e-300` to `1e-3`. The stated
maximum is the larger of the two, rounded up,
plus one. Two independent 40 000-point beta samples differed by up to 1.2
ulps in a region's maximum, so a fresh sweep of that size can be expected
to come within about that of the measured value, and the stated one leaves
at least 1.3 more; it is still a measurement, not a bound:

| Function | Region | fixtures | random points | stated |
| --- | --- | --- | --- | --- |
| `gamma_p` | `a < 1`; `1 <= a <= 20`; Temme region; `a > 20` elsewhere | 1.93; 1.42; 1.47; 1.05 | 1.99; 2.60; 2.73; 1.67 | 3; 4; 4; 3 |
| `gamma_q` | same | 1.76; 2.39; 1.79; 1.37 | 3.29; 3.70; 3.70; 1.44 | 5; 5; 5; 3 |
| `ibeta` | by parameter size (the ten ordinary regions in `incomplete.rs`) | 2.10 to 4.18 | 3.04 to 6.45 | 8 |
| `ibetac` | same | 1.88 to 4.87 | 3.33 to 6.07 | 8 |
| `ibeta`; `ibetac` | skewed pairs near the mean (min at least 40, max at least `1e12` min) | 1.99; 2.61 | 5.24; 5.38 | 7; 7 |
| `ibeta`; `ibetac` | a parameter from `1e-300` to `1e-3` | (in the above) | 1.71; 2.89 | 3; 4 |
| `ibetac` | `apser`, `a < 2.2e-16 min(1, b)` | (in the above) | 1.68 | 3 |
| `ln_beta` | `abs(ln B) >= 1`; near a zero (units of `2^-53`) | 1.17; 0.99 | 2.44; 1.94 | 4; 3 |
| `gamma_p_inv`, `gamma_q_inv` | ulps of the root over `max(1, conditioning)` | 1.26; 1.40 | 1.81; 3.27 | 3; 5 |
| `ibeta_inv`, `ibetac_inv` | same | 3.91; 2.46 | 2.68; 3.17 | 5; 5 |
| all four inverses | narrower than the root's spacing (parameters from `1e25`, skewed included) | correctly rounded (60 beta, 24 gamma) | correctly rounded (400 skewed) | correctly rounded |
| `ibeta`; `ibetac` | subnormal `x`, the lower tail the smaller; the upper tail the smaller | 2.13, 1.71; 0.72, 2.72 | 4.58, 1.24; 1.44, 3.88 | 6, 3; 3, 5 |
| `ibeta` | a subnormal result, in units of the least subnormal | 1.00 | 2.99 | 4 |
| `ibeta_inv`, `ibetac_inv` | a subnormal root: units of the least subnormal over `max(1, conditioning root 2^-52 / 2^-1074)` | 1.50 | 2.02 | 4 |
| `f32`, all forward functions | `f32` ulps on 541 binary32-input values | 0.495 | | 0.5 |

The subnormal rows' random points are 5550 at subnormal `x` (1000 with
`a` from `1e-12` to 31 and `b` from `1e-2` to `1e5`, the reviewer's range;
250 in each of seven bands of `a` and `b` from `1e-300` to `1e300`; 300
with `b` from `1e300` to `1.7e308` and `b x` from `1e-8` to 0.7, where
`nu y` in `bgrat` is above `2^-64`; 2000 with `a` and `b` log-uniform from
`1e-300` to `1e300`, half with `a` from `1e-20` to `1e3`; and 500 with `a`
from 0.9 to 1.3, 1971 subnormal results among all of them) and 240 beta
inverse targets whose roots are subnormal, all against the generator's
references (which agree with mpmath's `betainc` at 90 digits to `3e-40`,
the 40 digits kept, on 18 of the points). The code before the fourth review was off by more than 8 ulps at 686 of
the 5550 points (up to `9e15`, tails near `1e-10` to 0.7 returned as 0 or
1) and returned 0 for 23 of the 240 roots. Ordinary inputs keep their
outputs: on 2 000 000 evaluations (250 000 of each of the eight functions,
`x` and the targets normal), the gamma functions and their inverses are
bit-identical, and the beta functions differ at 4 points, each an
`ibetac` where `bgrat`'s `b z` underflows (a small parameter with a
tiny `x`; in that sample both parameters were below `1e-8`, `x` near
`1e-305`), now within 0.82 ulps instead of 5.8 to `5e9`, and their inverses
at 12 targets, each with a subnormal root. An independent review's wider
sample (640 000 forward evaluations with parameters up to `1e300`) found
218 such differences in that class, with `a` up to `1.3e-18`, `b` up to
`6.3e-4` and `x` up to `9e-297`, every one an improvement or a change of
under 1.4 ulps (new worst 2.62 ulps).

With a parameter from `1e-300` to `1e-3` the roots' conditioning is about
the inverse of that parameter, so the conditioned error says nothing. There
the unit test `inverse_steps_stay_bounded` checks on 3000 draws in each of
its two tiny regimes that every root brackets its target (the tails at its
two neighbours straddle it), and on 600 random targets (400 beta, 200
gamma) the root is 0 exactly where the mpmath reference underflows (the
code before the third review disagreed on 31 of them).

Since 0.13.13 `basym`'s factor `erfcx(z0)` is the scaled complementary
error function of `docs/design/distribution-kernels.md` (within 0.78 ulps;
the `exp` times `erfc` product before it, up to about 2). On the fixtures the
`basym` regions' maxima fell (`ibeta` both above 1000 from 2.90 to 2.10, the
skewed region from 2.12 to 1.99; `ibetac` from 1.94 to 1.93 and from 3.80 to
2.61) and nothing else moved; on 4000 fresh points with both parameters from
`1e3` to `1e5` within 6 standard deviations of the mean, `ibeta` fell from
4.25 to 3.66 and `ibetac` stayed at 3.88, and on 500 fresh skewed points
(drawn as below, quadrature references) from 3.09 to 2.90 and from 3.76 to
3.01. The random-point maxima in the table and below were measured with the
earlier factor.

The worst random points: `ibeta` 6.45 at `(6.22, 0.0332, 0.834)` (`bup`
plus `bgrat`) and 5.59 at `(7.80, 31.84, 0.0279)` (`bpser` on the
fractional part plus `bup`), `ibetac` 6.07 at `(0.00279, 8.74, 0.718)`
and 5.53 with both parameters below 1 (`bpser`, whose prefactor for
`max(a, b) < 10` is a product of rounded gamma factors), 5.31 with both
parameters above 1000 near the mean (`basym`); `gamma_q` 3.70 just below the
transition at `a = 7.15`, where `Q = 1 - P` with `P` near 1/2, and in
Temme's region at `a = 124`, `x = 1.35 a`. Per region of the beta tests the
random maxima are: `ibeta` 5.18, 6.45, 5.27, 4.93, 5.59, 3.37, 3.04, 3.17,
3.05, 4.26; `ibetac` 5.53, 6.07, 5.03, 4.85, 4.77, 3.42, 3.96, 3.62, 3.33,
5.31 (in the order of `BETA_REGIONS`, before the skewed region). Skewed:
`ibetac` 5.31 at `(7.98e8, 1.51e254, 5.29e-246)` and `ibeta` 3.14 at
`(1.51e20, 1.05e183, 1.44e-163)`, both `basym`; an independent review's
13 400 further skewed points (mirrored ones, `x` near 1, were under-sampled
here) reached `ibeta` 5.24 at `(3.45e33, 8.80e18, 0.9999999999999974)` and
`ibetac` 5.38, so the stated values are 7. Inverses: `gamma_q_inv`
3.27 at `(0.522, 0.185)` (as before the third review; the conditioning
there is below 1), `ibetac_inv` 3.17 at `(0.00213, 0.332, 0.354)`, a root of
`1.09e-88` with conditioning 257 whose own computed tail is 3 ulps from the
target (the previous solver's root there was 1.4; a Halley step accepted
within `NOISE` of the target lands within the forward function's noise,
not on its best double).

The conditioning of a root is `abs(t / (x T'(x)))`; for small `a` the lower
tail is close to `x^a`, so the root is `t^(1/a)` and inherits `1/a` times the
target's error.

The test bounds are the fixtures' maxima rounded up plus one ulp: regression
bounds, not derived error bounds; the single-precision bound is half an
`f32` ulp plus `1e-6` for the `f64` error, which a rounding of a result
within a few `f64` ulps cannot exceed. Nothing here is a proof; the only
analytic bounds are the series truncations (the coefficient tables' checks,
the `2^-61` to `2^-70` remainders stated on the double-word series).

## Work

No allocation. Each data-dependent loop has a cap; the largest counts measured
over the deterministic pseudo-random grids of `traits/special/tests.rs`
(200 000 gamma and 100 000 beta evaluations over the whole parameter range;
inverses for 20 000 targets with parameters from `1e-3` to `1e8` and 3000
in each of five more regimes: both parameters from `1e-300` to `1e-3`, one
such against one from `1e-3` to `1e300`, skewed pairs with the smaller
from `1e20` to `1e60` and the larger `1e15` to `1e250` times it, and from 1
to `1e20` with ratios from `1e10` to `1e280`, and the whole range from
`1e-300` to `1e300`) are asserted to stay within a quarter above:

| Loop | Cap | Measured max |
| --- | --- | --- |
| gamma series (forward pass; the backward pass repeats it) | 500 | 74 |
| gamma continued fraction (backward from `fraction_depth`) | 112 by construction | 112 |
| small-`a` series | 500 | 21 |
| beta `bpser`, `apser`, `fpser`, `bfrac` (depth) | 1000; 2000 for `bfrac` | 113 (`bpser` on the complement), 67 for `bfrac` |
| inverse steps (tail evaluations: Halley, deviate or bisection) | 100 | 17 (by regime 14, 15, 17, 5, 12, 17); 19 on three sweeps ten times as large with other seeds |
| deviate evaluations for one deviate root | 64 | 10 on those sweeps |

Fixed loops: Temme's gamma expansion 12 terms, `bup` at most 40 terms,
`bgrat` at most 30 terms (O(n^2) coefficient recursion), `basym` at most 20.
Release timings on the development machine (x86-64 without the `fma` target
feature, so double-word products use Dekker's split; `cargo bench -p eunomia
--bench incomplete_gamma_beta`): forward gamma 200 to 570 ns (the fraction at
`a = 0.5`, `x = 1.1`, 112 levels; it was 1.3 us with a forward pass, and
`Q(0.05, 1.8)` went from 857 to 400 ns), forward beta 140 ns (`bpser`) to
1.3 us (`bup` plus `bgrat`), `apser` 280 to 540 ns, `ln_beta(2.5, 1e6)` 88 ns,
inverses 0.26 to 3.3 us. Against the first version of this release (minimum
of 15 rounds of 20 000 calls per case, the same machine): the plain series
`P(2.5, 1.5)` 154 to 192 ns and the fraction `Q(2.5, 9)` 180 to 199 ns for
their double-word last levels, `bpser(0.5, 0.7, 0.3)` 111 to 125 ns for its
compensated sum, `ln_beta` 56 to 82 ns with one parameter below 10 and 82 to
144 ns with both, the small-parameter beta band where the other tail is now
computed directly 184 to 304 ns; Temme's expansions, `basym`, `bfrac` and
`bup` plus `bgrat` within 2%. After the third review (minimum of 15
rounds of 200 calls through the public methods, three alternating runs
per build, on 22 of the bench's cases): the forward functions and the
ordinary inverses within 3% of before (`ibeta_inv(2.5, 3.5, 0.05)` 2.2 us,
`ibeta_inv(1e5, 2e5, 1e-10)` 3.2 us); `ibetac_inv(1e30, 1e30, 0.3)`,
narrower than the root's spacing, 3.9 to 3.1 us; skewed narrow roots 2.7 to
6.2 us (`ibetac_inv(1e60, 1e290, 0.3)` was 146 us at the step cap); roots
for a parameter near `1e-300` 7.7 to 20 us (100 to 270 us before; seven tail
evaluations, of which the deep tails near `1e-298` and the subnormal
arguments take most of the time). After the fourth review (minimum of 15
rounds of 20 000 calls, the builds alternating): the ordinary forward beta
cases within 1% of before (`beta_exponent` branches once on the size of
the exact input); at subnormal `x`, where the loops of `bup` and `bgrat`
take no subnormal operands (each a microcode assist) and `bgrat` shares
one exponent between `u` and its first term, `I_1e-315(1e-12, 20)` 1.25 us (`bgrat`; 1.68 us at `x = 1e-300`),
`I_1e-320(1e-4, 2)` 1.77 us (`bup` plus `bgrat`; 2.1 us at `1e-300`),
`I_1e-323(0.05, 24.2)` 1.17 us (`bpser`; 1.7 us before, when it was
wrong), and `ibetac_inv(1e-12, 20, 7.2e-10)` 7.5 us (22 us before, when it
returned 0).

## Limits

- The accuracy figures are measurements on fixtures and random samples, not
  proofs; regions between the sampled points can be worse.
- The beta function's power series, finite sums and incomplete-gamma
  expansion still multiply several rounded factors: up to 6.07 ulps measured
  at `bpser` with both parameters below 10, whose prefactor `x^a b / (a b
  B(a, b))` takes `a b B` as a product of rounded gamma factors (double words
  there would cost more than the whole of `bpser`), and 6.45 at `bup` plus
  `bgrat` with one parameter below 1 (`I_0.834(6.22, 0.0332)`).
- For `a, b > 1` the side is chosen at the mean, where the tail computed
  directly can be up to `1 - 1/e`, so the other tail carries up to 1.72
  times its error; with `min(a, b) <= 1` the tail computed directly is never
  much above 1/2 (at most about 0.55 where `b0 >= 40`, `b0 x0 > 0.7`).
- Results below the normal range lose precision gradually (several
  roundings at the level of the least subnormal: within 3 of its units
  measured at subnormal `x`); results just above it no longer do (the
  scaled prefactors of `bup` and `bpser` stay normal).
- A subnormal `x` keeps the accuracy of a normal one (at most 4.58 ulps
  measured, and a subnormal root within about 2 units of the least
  subnormal times its conditioning): the products and logarithms whose
  rounding reached the result (in the prefactor's exponent, in `apser`'s
  `ln(x z)` and in `bgrat`'s `ln z`) are formed from the exact input scaled
  by `2^600`, and its powers come from exact-argument `pow`. Products
  still formed on the subnormal grid (`lambda`'s, and the terms that
  vanish beside 1) are negligible where they are used. Subnormal
  parameters are outside what has been measured.
- `ln_beta` near its zeros (`B(a, b)` near 1) is accurate absolutely, not
  relatively.
- An inverse's error grows with the conditioning of its root, as any
  inverse's must. With a vanishing parameter the conditioning is about the
  inverse of that parameter, so such roots are checked by bracketing (the
  tails at the two neighbouring doubles straddle the target) and by
  underflowing exactly where the reference does, not by a count of ulps.
- Correct rounding is established where the distribution is narrower than
  about a thousandth of its root's spacing (parameters from about `1e25`,
  skewed pairs included). Elsewhere a root is within the stated ulps; a
  well-conditioned one is the nearer double in all but a few draws in a
  thousand, and a root above 1/2 whose two candidates' deviates differ by
  less than `1e-12` (parameters below about `1e7` near the centre) is
  `1 - y` rounded once, within an ulp of the nearer.
- Skewed pairs are measured on 1200 random points near the mean and the
  fixtures' 72; the reference there is quadrature, checked against the
  continued fraction only where that is affordable (the smaller parameter
  up to `1e4`).
- `apser` (about 1.7 ulps) costs 280 to 540 ns, where `BRATIO`'s first
  order took 50 to 120 ns: the double-word `psi`, logarithm and series terms
  are what removes its cancellation error.

Sources: DLMF 5.7.1, 5.11, 8.7.1, 8.8.5, 8.9.2, 8.12, 8.17.20, 8.17.22;
A. R. `DiDonato` and A. H. Morris, ACM TOMS 12 (1986) 377 and TOMS 18 (1992)
360 (Algorithm 708); N. M. Temme, SIAM J. Math. Anal. 10 (1979) 757 and
Special Functions (1996); Boost.Math `gamma_incomplete_imp` and
`find_inverse_gamma`; R's `toms708.c`; Cephes `incbi`.

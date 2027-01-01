"""Regenerate the incomplete gamma/beta coefficient tables and fixtures.

Writes three files:

* ``crates/eunomia/src/traits/special/coefficients.rs``: the series
  coefficients the implementation relies on, each table derived here in exact
  rational arithmetic (or at 60 digits) and checked numerically against mpmath
  before it is written;
* ``crates/eunomia/tests/float_special/incomplete_fixtures.rs``: forward
  references P, Q, I, 1 - I and ln B at exact binary64 inputs, 50 digits;
* ``crates/eunomia/tests/float_special/incomplete_inverse_fixtures.rs``:
  inverse references, the exact real root rounded to binary64.

Inputs are binary64 values; mpmath evaluates them exactly as binary numbers.
Beside fixed grids over each region and its boundaries, the fixtures hold
random points drawn from a seeded generator, so they are reproducible and
not limited to the grid. The regularized incomplete beta comes from an
80-digit evaluation (more for a parameter below 1e-10, whose complement is
about that parameter) of the continued fraction DLMF 8.17.22 on the side
where it converges, cross-checked against mpmath's ``betainc`` on a sample
of rows, since ``betainc`` takes minutes for parameters near 10^6.

Run from the repository root with ``python3 scripts/generate_incomplete_gamma_beta.py``.
``--coefficients-only`` regenerates the tables alone; ``--fraction-depths``
prints the depths behind ``incgamma::fraction_depth`` and checks the fit.
"""
from fractions import Fraction as Fr
from pathlib import Path
import math
import random
import subprocess
import sys

import mpmath as mp

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / 'crates/eunomia/src/traits/special/coefficients.rs'
TESTS = ROOT / 'crates/eunomia/tests/float_special'


def _rounded(expression):
    with mp.workdps(60):
        return float(expression())


# `core::f64::consts`, each the binary64 value nearest the real constant.
NAMED_CONSTANTS = {
    _rounded(lambda: mp.pi): 'PI', _rounded(lambda: mp.e): 'E',
    _rounded(lambda: mp.log(2)): 'LN_2', _rounded(lambda: mp.log(10)): 'LN_10',
    _rounded(lambda: 1 / mp.sqrt(2)): 'FRAC_1_SQRT_2', _rounded(lambda: mp.sqrt(2)): 'SQRT_2',
    _rounded(lambda: mp.pi / 2): 'FRAC_PI_2', _rounded(lambda: mp.pi / 4): 'FRAC_PI_4',
    _rounded(lambda: 1 / mp.pi): 'FRAC_1_PI', _rounded(lambda: 2 / mp.pi): 'FRAC_2_PI',
    _rounded(lambda: 1 / mp.log(2)): 'LOG2_E', _rounded(lambda: 1 / mp.log(10)): 'LOG10_E',
    _rounded(lambda: 2 * mp.pi): 'TAU',
}


def rustfmt(path):
    """Format a generated file as `cargo fmt` would, so regeneration is a
    no-op on an unchanged tree."""
    subprocess.run(['rustfmt', '--edition', '2021', str(path)], check=True)


def literal(value):
    """A Rust f64 literal that round-trips `value` exactly; a value equal to a
    `core::f64::consts` constant is spelled as that constant (clippy rejects
    approximate spellings of them)."""
    value = float(value)
    if value == 0.0:
        return '0.0'
    if abs(value) in NAMED_CONSTANTS:
        return ('-' if value < 0 else '') + 'core::f64::consts::' + NAMED_CONSTANTS[abs(value)]
    text = repr(value)
    mantissa, separator, exponent = text.partition('e')
    integer, dot, fraction = mantissa.partition('.')
    sign = '-' if integer.startswith('-') else ''
    integer = integer.lstrip('-')
    integer = sign + format(int(integer), '_')
    if not dot:
        dot, fraction = '.', '0'
    fraction = '_'.join(fraction[i:i + 3] for i in range(0, len(fraction), 3))
    return integer + dot + fraction + separator + exponent


# ---------------------------------------------------------------------------
# Exact power series helpers (Fractions).

ORDER = 40


def series_mul(a, b, n=ORDER):
    out = [Fr(0)] * n
    for i, x in enumerate(a[:n]):
        if x:
            for j, y in enumerate(b[:n - i]):
                out[i + j] += x * y
    return out


def series_inv(a, n=ORDER):
    out = [Fr(0)] * n
    out[0] = 1 / a[0]
    for k in range(1, n):
        out[k] = -sum(a[j] * out[k - j] for j in range(1, min(k, len(a) - 1) + 1)) / a[0]
    return out


def series_sqrt_unit(a, n=ORDER):
    """sqrt of a series whose constant term is 1."""
    out = [Fr(0)] * n
    out[0] = Fr(1)
    for k in range(1, n):
        out[k] = (a[k] - sum(out[j] * out[k - j] for j in range(1, k))) / 2
    return out


def series_compose(f, g, n=ORDER):
    """f(g(t)) for g with zero constant term."""
    out = [Fr(0)] * n
    power = [Fr(1)] + [Fr(0)] * (n - 1)
    for k in range(n):
        if k:
            power = series_mul(power, g, n)
        if f[k]:
            for i in range(n):
                out[i] += f[k] * power[i]
    return out


def stirling_gamma_star():
    """g_k with Gamma*(a) ~ sum g_k a^-k (DLMF 5.11.3), from the exponential
    of the Stirling series sum B_2j / (2j (2j - 1) a^(2j - 1))."""
    n = 16
    log_series = [Fr(0)] * n
    for j in range(1, n // 2 + 1):
        k = 2 * j - 1
        if k < n:
            log_series[k] = bernoulli(2 * j) / (2 * j * (2 * j - 1))
    # exp of a series with zero constant term.
    out = [Fr(0)] * n
    out[0] = Fr(1)
    for k in range(1, n):
        out[k] = sum(m * log_series[m] * out[k - m] for m in range(1, k + 1)) / k
    return out


def bernoulli(n):
    """The exact Bernoulli number B_n."""
    p, q = mp.bernfrac(n)
    return Fr(int(p), int(q))


def temme_gamma_coefficients(count):
    """Power series in eta of Temme's c_k(eta), DLMF 8.12.8 and 8.12.9.

    lambda - 1 - ln lambda = eta^2 / 2 is inverted exactly as a series
    mu(eta) = lambda - 1; c_0 = 1/mu - 1/eta and
    c_k = (1/eta) c_{k-1}' + (-1)^k g_k / mu.  The 1/eta poles of the two
    terms must cancel exactly, which checks the recurrence and the g_k."""
    s_series = [Fr(2 * (-1) ** k, k + 2) for k in range(ORDER)]
    ratio = series_sqrt_unit(s_series)          # eta / mu as a series in mu
    eta_of_mu = [Fr(0)] + ratio[:ORDER - 1]
    identity = [Fr(0), Fr(1)] + [Fr(0)] * (ORDER - 2)
    mu = identity[:]
    for _ in range(ORDER):
        composed = series_compose(eta_of_mu, mu)
        mu = [mu[i] - (composed[i] - identity[i]) for i in range(ORDER)]
    assert series_compose(eta_of_mu, mu)[:ORDER - 1] == identity[:ORDER - 1]
    inverse = series_inv(mu[1:] + [Fr(0)])      # eta / mu
    g = stirling_gamma_star()
    coefficients = [[inverse[i + 1] for i in range(ORDER - 1)]]
    for k in range(1, count):
        previous = coefficients[-1]
        sign = (-1) ** k * g[k]
        assert previous[1] + sign * inverse[0] == 0, 'Temme pole does not cancel'
        derivative = [(j + 2) * previous[j + 2] for j in range(len(previous) - 2)]
        pole_free = [sign * inverse[j + 1] for j in range(ORDER - 1)]
        coefficients.append([derivative[j] + pole_free[j] for j in range(len(derivative))])
    return coefficients


TEMME_TERMS = 12
TEMME_ETA = 0.48          # |eta| at sigma = -0.4 is 0.4708; at +0.4, 0.3564
TEMME_A_MIN = 20.0


def temme_tables():
    full = temme_gamma_coefficients(TEMME_TERMS)
    tables = []
    for k, coefficients in enumerate(full):
        tolerance = 1e-21 * TEMME_A_MIN ** k
        magnitudes = [abs(float(c)) * TEMME_ETA ** j for j, c in enumerate(coefficients)]
        degree = next(d for d in range(len(magnitudes)) if sum(magnitudes[d:]) < tolerance)
        tables.append(coefficients[:degree])
    # Numerical check of the truncated expansion against mpmath's Q.
    mp.mp.dps = 50
    worst = mp.mpf(0)
    for a in [20, 20.5, 23, 40, 100, 1000, 10 ** 5]:
        for sigma in [-0.4, -0.3, -0.1, -0.01, 0, 0.01, 0.1, 0.25, 0.4]:
            a_m = mp.mpf(a)
            x = a_m * (1 + mp.mpf(sigma))
            lam = x / a_m
            phi = lam - 1 - mp.log(lam)
            eta = mp.sqrt(2 * phi) * (1 if lam >= 1 else -1)
            total = mp.mpf(0)
            for k, table in enumerate(tables):
                total += sum(mp.mpf(c.numerator) / c.denominator * eta ** j for j, c in enumerate(table)) / a_m ** k
            remainder = mp.exp(-a_m * phi) / mp.sqrt(2 * mp.pi * a_m) * total
            if eta >= 0:
                approx = mp.erfc(eta * mp.sqrt(a_m / 2)) / 2 + remainder
                exact = mp.gammainc(a_m, x, mp.inf, regularized=True)
            else:
                approx = mp.erfc(-eta * mp.sqrt(a_m / 2)) / 2 - remainder
                exact = mp.gammainc(a_m, 0, x, regularized=True)
            # Relative to the tail the expansion returns directly.
            tail_error = abs(approx / exact - 1)
            worst = max(worst, tail_error)
    assert worst < 2 ** -59, worst
    return tables, worst


def rgamma_taylor():
    """1/Gamma(1 + a) = sum d_k a^k about a = 0 (an entire function)."""
    mp.mp.dps = 60
    coefficients = mp.taylor(lambda t: mp.rgamma(1 + t), 0, 40)
    assert abs(coefficients[0] - 1) < mp.mpf(10) ** -55
    keep = []
    for k, c in enumerate(coefficients[1:], start=1):
        keep.append(c)
        tail = sum(abs(t) * mp.mpf(0.5) ** j for j, t in enumerate(coefficients[k + 1:], start=k + 1))
        if tail < mp.mpf(2) ** -70:
            break
    # Check the truncated series in binary64-rounded coefficients on |a| <= 1/2.
    worst = mp.mpf(0)
    for i in range(-50, 51):
        a = mp.mpf(i) / 100
        if a == 0:
            continue
        approx = sum(mp.mpf(float(c)) * a ** k for k, c in enumerate(keep, start=1))
        exact = mp.rgamma(1 + a) - 1
        worst = max(worst, abs(approx / exact - 1))
    # Rounding d_1 = Euler's constant to binary64 alone costs up to half an ulp.
    assert worst < 2 ** -54, worst
    return keep, worst


def stirling_tables():
    """B_2k / (2k (2k - 1)) for the remainder of ln Gamma beyond Stirling's
    formula, used for x >= 10."""
    values = []
    for k in range(1, 11):
        values.append(bernoulli(2 * k) / (2 * k * (2 * k - 1)))
    mp.mp.dps = 50
    worst = mp.mpf(0)
    for x in [10, 10.5, 13, 20, 50, 1000, 10 ** 8]:
        x_m = mp.mpf(x)
        exact = mp.loggamma(x_m) - ((x_m - mp.mpf(1) / 2) * mp.log(x_m) - x_m + mp.log(2 * mp.pi) / 2)
        approx = sum(mp.mpf(float(v)) / x_m ** (2 * k - 1) for k, v in enumerate(values, start=1))
        worst = max(worst, abs(approx - exact))
    assert worst < 2 ** -60, worst
    return values, worst


def write_coefficients():
    temme, temme_error = temme_tables()
    taylor, taylor_error = rgamma_taylor()
    stirling, stirling_error = stirling_tables()
    lines = [
        '//! Series coefficients for the incomplete gamma and beta functions.',
        '//!',
        '//! Generated by `scripts/generate_incomplete_gamma_beta.py`; do not edit.',
        '//! Each table is derived there and checked against mpmath before it is',
        '//! written (the measured maxima are quoted on each table).',
        '',
        '/// Taylor coefficients `d_k`, `k >= 1`, of `1/Gamma(1 + a) = 1 + sum d_k a^k`.',
        f'/// Truncated where the tail is below 2^-70 at |a| = 1/2; measured relative',
        f'/// error of `1/Gamma(1 + a) - 1` on |a| <= 1/2: {mp.nstr(taylor_error, 3)}.',
        f'pub(super) const RGAMMA1P_TAYLOR: [f64; {len(taylor)}] = [',
    ]
    lines += [f'    {literal(c)},' for c in taylor]
    lines += [
        '];',
        '',
        '/// `B_2k / (2k (2k - 1))`, k = 1..=10: ln Gamma(x) minus Stirling\'s formula',
        f'/// is `sum c_k x^(1 - 2k)`; measured absolute error for x >= 10: {mp.nstr(stirling_error, 3)}.',
        f'pub(super) const STIRLING: [f64; {len(stirling)}] = [',
    ]
    lines += [f'    {literal(v)}, // {v}' for v in stirling]
    lines += [
        '];',
        '',
        '/// Temme\'s `c_k(eta)`, k = 0..12, as power series in `eta` (DLMF 8.12.8-9),',
        '/// derived in exact rational arithmetic and truncated so that each omitted',
        f'/// tail is below 1e-21 * 20^k at |eta| <= {TEMME_ETA}. The truncated expansion',
        '/// for a >= 20, |x - a| <= 0.4 a has measured error relative to the smaller',
        f'/// tail of {mp.nstr(temme_error, 3)} against mpmath.',
        'pub(super) const TEMME_GAMMA: [&[f64]; %d] = [' % len(temme),
    ]
    for table in temme:
        lines.append('    &[')
        lines += [f'        {literal(c)},' for c in table]
        lines.append('    ],')
    lines.append('];')
    SRC.parent.mkdir(parents=True, exist_ok=True)
    SRC.write_text('\n'.join(lines) + '\n')
    rustfmt(SRC)
    print(f'coefficients: temme {temme_error}, taylor {taylor_error}, stirling {stirling_error}')



# ---------------------------------------------------------------------------
# References at exact binary64 inputs.

DIGITS = 50


def gamma_reference(a, x):
    """(P, Q) at the exact binary64 values a, x, each to about 50 digits.
    A tail below 10^-340 is returned as zero (it underflows in binary64)."""
    if a < 1e-10:
        # Q is about a E_1(x), and 1 - P would lose it below a: computed
        # directly (mpmath's own value agrees at 70 and 400 digits).
        with mp.workdps(DIGITS + 20):
            q = mp.gammainc(mp.mpf(a), mp.mpf(x), mp.inf, regularized=True)
            return +(1 - q), +q
    with mp.workdps(DIGITS + 20):
        a_m = mp.mpf(a)
        x_m = mp.mpf(x)
        if x_m > a_m + 1:
            log_q = (a_m - 1) * mp.log(x_m) - x_m - mp.loggamma(a_m) - mp.log(1 - (a_m - 1) / x_m)
            if log_q < -800:
                return mp.mpf(1), mp.mpf(0)
        elif x_m < a_m:
            log_p = a_m * mp.log(x_m) - x_m - mp.loggamma(a_m + 1) - mp.log(1 - x_m / (a_m + 1))
            if log_p < -800:
                return mp.mpf(0), mp.mpf(1)
        try:
            if x_m < a_m:
                p = mp.gammainc(a_m, 0, x_m, regularized=True)
                return +p, +(1 - p)
            q = mp.gammainc(a_m, x_m, mp.inf, regularized=True)
            return +(1 - q), +q
        except (mp.libmp.libhyper.NoConvergence, ValueError):
            pass
        # Kummer's series 1F1(1; a + 1; x), at a precision that keeps the
        # complement's digits too.
        for extra in [0, 60, 200, 400]:
            with mp.workdps(DIGITS + 40 + extra):
                a_m = mp.mpf(a)
                x_m = mp.mpf(x)
                series = mp.hyp1f1(1, a_m + 1, x_m, maxterms=10 ** 7)
                p = mp.exp(a_m * mp.log(x_m) - x_m - mp.loggamma(a_m + 1)) * series
                q = 1 - p
                if q != 0 and abs(q) >= mp.mpf(10) ** (-(DIGITS + extra)):
                    return +p, +q
        raise RuntimeError(('gamma reference', a, x))


def _beta_fraction(a, b, x):
    """I_x(a, b) by DLMF 8.17.22 (modified Lentz), for x below the mean-ish
    point (a + 1)/(a + b + 2) where it converges."""
    tiny = mp.mpf(10) ** -400
    eps = mp.mpf(10) ** (-(mp.mp.dps - 5))
    f = mp.mpf(1)
    c = f
    d = mp.mpf(0)
    n = 0
    while True:
        n += 1
        m = n // 2
        if n % 2:
            term = -(a + m) * (a + b + m) * x / ((a + 2 * m) * (a + 2 * m + 1))
        else:
            term = m * (b - m) * x / ((a + 2 * m - 1) * (a + 2 * m))
        d = 1 + term * d
        d = tiny if d == 0 else d
        c = 1 + term / c
        c = tiny if c == 0 else c
        d = 1 / d
        delta = c * d
        f *= delta
        if abs(delta - 1) < eps:
            break
        if n > 10 ** 6:
            raise RuntimeError('beta fraction')
    log_prefactor = (a * mp.log(x) + b * mp.log1p(-x) - mp.log(a)
                     - (mp.loggamma(a) + mp.loggamma(b) - mp.loggamma(a + b)))
    return mp.exp(log_prefactor) / f


def extra_digits(a, b):
    """Digits beyond 80 that the references at (a, b) need: the complement of
    a tail for a parameter p near 0 is about p, so 80 digits are kept beside
    it; and ln B(a, b), whose terms are about max ln max, cancels to the
    tail's exponent, so a large parameter costs log10(max ln max) digits
    (none below about 1e19, so the references there are as before)."""
    smallest = min(a, b)
    small = int(-math.log10(smallest)) if smallest < 1e-10 else 0
    big = max(a, b, 10.0)
    large = max(0, int(math.log10(big) + math.log10(math.log(big))) - 20)
    return small + large


def is_skewed(a, b):
    """Pairs whose continued fraction near the mean would need about
    sqrt(min(a, b)) terms at hundreds of digits, and whose references come
    from quadrature instead (skewed_beta_reference)."""
    return min(a, b) >= 40 and max(a, b) >= 1e12 * min(a, b)


def beta_reference(a, b, x):
    """(I_x(a, b), 1 - I_x(a, b)) at exact binary64 inputs, each tail
    computed directly from its own continued fraction."""
    if is_skewed(a, b):
        return skewed_beta_reference(a, b, x)
    if min(a, b) > 1e30:
        return huge_beta_reference(a, b, x)
    with mp.workdps(DIGITS + 30 + extra_digits(a, b)):
        a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
        if x_m < (a_m + 1) / (a_m + b_m + 2):
            lower = _beta_fraction(a_m, b_m, x_m)
            return +lower, +(1 - lower)
        upper = _beta_fraction(b_m, a_m, 1 - x_m)
        return +(1 - upper), +upper


def check_closed_form(a, b, x, upper):
    """1 - I_x(a, 1) = -expm1(a ln x), 1 - I_x(a, 2) = that minus a x^a (1 - x)."""
    with mp.workdps(DIGITS + 40 + int(-math.log10(a))):
        a_m, x_m = mp.mpf(a), mp.mpf(x)
        exact = -mp.expm1(a_m * mp.log(x_m))
        if b == 2.0:
            exact -= a_m * x_m ** a_m * (1 - x_m)
        assert abs(upper / exact - 1) < mp.mpf(10) ** -(DIGITS + 5), (a, b, x)


def binary64(value):
    """Round once to binary64, including the fixed spacing below 2^-1022."""
    if 0 < abs(value) < sys.float_info.min:
        # float(mpf) can round to 53 significant bits before rounding again
        # to the subnormal grid. Round in units of 2^-1074 instead.
        units = mp.nint(mp.ldexp(value, 1074))
        return math.ldexp(float(units), -1074)
    return float(value)


def split(value):
    """A 50-digit value as binary64 (hi, lo) with value ~ hi + lo."""
    hi = binary64(value)
    return hi, binary64(mp.fsub(value, hi, exact=True))


def gamma_points():
    rows = []
    parameters = [1e-3, 0.012_3, 0.1, 0.5, 0.75, 1.0, 1.5, 2.5, 7.25, 19.5, 20.5,
                  33.0, 100.0, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 3e8]
    for a in parameters:
        xs = set()
        for k in [1e-3, 0.1, 0.5, 0.6, 0.9, 0.99, 1.0, 1.01, 1.1, 1.4, 1.5, 2.0, 5.0]:
            xs.add(a * k)
        for m in [-37, -20, -10, -3, -1, 1, 3, 10, 20, 37]:
            x = a + m * math.sqrt(max(a, 1.0))
            if x > 0:
                xs.add(x)
        for x in [1e-300, 1e-20, 1e-5, 0.3, 0.6, 1.0, 1.05, 1.2, 2.0, 30.0, 300.0, 700.0]:
            xs.add(x)
        for x in sorted(xs):
            rows.append((a, x))
    # Where the series meets the small-a form (x < 1.1) and the fraction
    # (x >= 1.1): both sides of each switch, and points near the median
    # where a complement taken from the other tail would be largest.
    for x in [1e-6, 0.01, 0.1, 0.25, 0.4, 0.5, 0.61, 0.8, 1.0, 1.09]:
        median = min(-0.75 / math.log(x), x + 0.3) if x < 0.5 else x + 0.3
        for factor in [0.9, 0.99, 1.0, 1.01, 1.1]:
            rows.append((median * factor, x))
        rows.append((0.4 * -1 / math.log(x) if x < 0.5 else 0.75 * x, x))
    rows.append((0.461_516_530_764_474_7, 0.611_665_810_381_375_8))
    for x in [1.1, 1.2145, 1.4, 1.8, 2.5]:
        for a in [0.05, 0.0904, 0.5, x - 1 / (3 * x)]:
            rows.append((a, x))
    # The small-a form also takes a <= 0.3, x < 1.5 from the fraction.
    for x in [1.1, 1.3, 1.499_999_999_999_999_8, 1.5]:
        for a in [0.001, 0.3, 0.300_000_000_000_000_04]:
            rows.append((a, x))
    rows += random_gamma_points(400)
    rows += targeted_gamma_points(240)
    return rows


def random_gamma_points(count):
    """Off-grid points, reproducibly random, over every region."""
    rng = random.Random(0x5EED_6A33)
    rows = []
    while len(rows) < count:
        kind = len(rows) % 6
        if kind == 0:     # series / small-a, x < 1.1
            a, x = 10 ** rng.uniform(-3, 0.2), 10 ** rng.uniform(-6, math.log10(1.1))
        elif kind == 1:   # fraction with small a near its slow end
            a, x = 10 ** rng.uniform(-3, 0), rng.uniform(1.1, 3.0)
        elif kind == 2:   # 1 <= a <= 20 around the transition
            a = 10 ** rng.uniform(0, math.log10(20))
            x = a * 10 ** rng.uniform(-1.5, 0.7)
        elif kind == 3:   # 20 < a, series and fraction
            a = 10 ** rng.uniform(math.log10(20), 4)
            x = a * rng.uniform(0.3, 2.0)
        elif kind == 4:   # Temme's region and its edges, up to 3e8
            a = 10 ** rng.uniform(math.log10(20), 8.5)
            x = a + rng.uniform(-40, 40) * math.sqrt(a)
        else:             # anything
            a, x = 10 ** rng.uniform(-3, 4), 10 ** rng.uniform(-3, 4.5)
        if x > 0:
            rows.append((a, x))
    return rows


def targeted_gamma_points(count):
    """Seeded draws where the measured errors were largest: a from 8 to 20
    at x within 3 sqrt(a) of a (the series below the switch, the fraction
    just above it), and the fraction for a from 20 to 200 between 1.4 a and
    2 a, just outside Temme's region."""
    rng = random.Random(0x5EED_6A34)
    rows = []
    while len(rows) < count:
        if len(rows) % 3 < 2:
            a = rng.uniform(8, 20)
            x = a + rng.uniform(-3, 3) * math.sqrt(a)
        else:
            a = rng.uniform(20, 200)
            x = a * rng.uniform(1.4, 2.0)
        rows.append((a, x))
    return rows


def beta_points():
    parameters = [1e-3, 0.03, 0.5, 1.0, 2.5, 15.5, 39.5, 100.0, 300.0, 1e4, 1e6]
    rows = []
    for a in parameters:
        for b in parameters:
            mean = a / (a + b)
            sd = math.sqrt(a * b / ((a + b) ** 2 * (a + b + 1)))
            xs = set()
            for k in [-35, -8, -2, 0, 2, 8, 35]:
                x = mean + k * sd
                if 0 < x < 1:
                    xs.add(x)
            for x in [1e-300, 1e-10, 0.01, 0.3, 0.5, 0.9, 1 - 2 ** -30]:
                xs.add(x)
            for x in sorted(xs):
                rows.append((a, b, x))
    # Pairs whose sum is not a binary64 value, so that 1/Gamma(a + b) needs
    # the correction for the rounding of a + b.
    rng = random.Random(0x5EED_BE7A)
    pairs = [(9.6249, 8.1697), (0.7, 0.9), (3.3408, 0.2576)]
    while len(pairs) < 12:
        a, b = rng.uniform(0.05, 9.9), rng.uniform(0.05, 9.9)
        if a + b - a != b or a + b - b != a:
            pairs.append((a, b))
    for a, b in pairs:
        assert mp.mpf(a) + mp.mpf(b) != mp.mpf(a + b), (a, b)
        for x in [0.01, 0.2, a / (a + b), 0.7, 0.95]:
            rows.append((a, b, x))
    # apser: a below 2.2e-16 min(1, b), b x <= 1, against the closed forms
    # I_x(a, 1) = x^a and I_x(a, 2) = x^a (1 + a (1 - x)) (checked below).
    for a in [1e-20, 1e-18, 1e-17, 2e-16, 2.2e-16, 1e-300]:
        for b in [1.0, 2.0]:
            for x in [1e-300, 1e-100, 1e-10, 0.01, 0.4]:
                rows.append((a, b, x))
    for a, b, x in [(1e-17, 1e6, 1e-6), (2e-16, 10.0, 1e-300), (2.2e-16, 1e6, 1e-300),
                    (1e-300, 2.0, 0.5), (1e-300, 1e6, 5e-7), (1e-20, 0.5, 0.3)]:
        rows.append((a, b, x))
    # Results just above the normal range, whose scaled prefactors in bup and
    # bpser were subnormal: 1 - I there is 4.18e-308.
    rows.append((9.00765051035516, 786.4329890912062, 0.6130415709635839))
    rows.append((121.4969153983498, 0.01137519314683538, 0.7035049856797916))
    rows += random_beta_points(600)
    rows += targeted_beta_points(360)
    rows += huge_beta_points()
    return rows


def random_beta_points(count):
    """Off-grid points, reproducibly random: the parameters log-uniform over
    [1e-3, 1e5], x around the mean, uniform, or log-uniform down to 1e-12."""
    rng = random.Random(0x5EED_1B7A)
    rows = []
    while len(rows) < count:
        a, b = 10 ** rng.uniform(-3, 5), 10 ** rng.uniform(-3, 5)
        mean = a / (a + b)
        sd = math.sqrt(a * b / ((a + b) ** 2 * (a + b + 1)))
        kind = rng.random()
        if kind < 0.5:
            x = mean + rng.uniform(-8, 8) * sd
        elif kind < 0.75:
            x = rng.random()
        else:
            x = 10 ** rng.uniform(-12, 0)
        if 0 < x < 1:
            rows.append((a, b, x))
    return rows


def targeted_beta_points(count):
    """Seeded draws where the measured errors were largest: a0 in [0.2,
    0.35], b0 in [0.7, 1] and x0 in [0.35, 0.5], where BRATIO's selection
    left a complement of 0.15 (half of them mirrored, x0 = 1 - x); the
    smaller parameter in [6, 12) against a larger one in [10, 1e4] (the
    prefactor's parameter shift, bpser and bfrac); and both parameters
    below 1."""
    rng = random.Random(0x5EED_1B7B)
    rows = []
    while len(rows) < count:
        kind = len(rows) % 3
        if kind == 0:
            a0, b0, x0 = rng.uniform(0.2, 0.35), rng.uniform(0.7, 1.0), rng.uniform(0.35, 0.5)
            rows.append((a0, b0, x0) if rng.random() < 0.5 else (b0, a0, 1 - x0))
            continue
        if kind == 1:
            small, large = rng.uniform(6, 12), 10 ** rng.uniform(1, 4)
            a, b = (small, large) if rng.random() < 0.5 else (large, small)
        else:
            a, b = 10 ** rng.uniform(-2, 0), 10 ** rng.uniform(-2, 0)
        mean = a / (a + b)
        sd = math.sqrt(a * b / ((a + b) ** 2 * (a + b + 1)))
        x = mean + rng.uniform(-8, 8) * sd if rng.random() < 0.6 else rng.random()
        if 0 < x < 1:
            rows.append((a, b, x))
    return rows


def huge_beta_points():
    """The doubles nearest the mean a/(a + b) and three on each side, for
    a != b from 1e300 to 1e306 and for sums that overflow, where the
    distribution is far narrower than their spacing (huge_beta_reference)."""
    rng = random.Random(0x5EED_1B7C)
    rows = []
    for k in range(12):
        if k % 3 == 2:
            a, b = rng.uniform(0.5, 1) * sys.float_info.max, rng.uniform(0.5, 1) * sys.float_info.max
        else:
            scale = 10 ** rng.uniform(300, 306)
            a, b = scale * rng.uniform(0.1, 1), scale * rng.uniform(0.1, 1)
        with mp.workdps(40):
            x = float(mp.mpf(a) / (mp.mpf(a) + mp.mpf(b)))
        xs = [x]
        down = up = x
        for _ in range(3):
            down, up = math.nextafter(down, 0), math.nextafter(up, 1)
            xs += [down, up]
        rows += [(a, b, v) for v in sorted(xs)]
    return rows


def skewed_beta_points(count):
    """Skewed pairs, the larger parameter 1e15 to 1e250 times the smaller
    (from 100 to 1e60), near the mean: the reviewer's reproducers, where
    lambda and the exponent had been formed from the rounded 1 - y, and
    seeded draws at x0 + k sd (k in [-10, 10]) and at the doubles around
    x0, half of them mirrored (b, a, 1 - x)."""
    rows = [(1e6, 1e22, 1.0019999999999999e-16), (1000.0, 1e20, 1.0221359436211787e-17),
            (1e30, 1e45, 1e-15), (1e60, 1e290, 9.999999999999999e-231)]
    with mp.workdps(60):
        mean = mp.mpf(200) / (mp.mpf(200) + mp.mpf(1e30))
        sd = mp.sqrt(mp.mpf(200) * mp.mpf(1e30)) / (mp.mpf(200) + mp.mpf(1e30)) ** 1.5
        rows.append((200.0, 1e30, float(mean + 2 * sd)))
    rng = random.Random(0x5EED_1B7E)
    while len(rows) < count:
        a = 10 ** rng.uniform(2, 60)
        b = a * 10 ** rng.uniform(15, 250)
        if b > 1e307:
            continue
        with mp.workdps(400):
            a_m, b_m = mp.mpf(a), mp.mpf(b)
            n = a_m + b_m
            mean = a_m / n
            sd = mp.sqrt(a_m * b_m / (n * n * (n + 1)))
            if rng.random() < 0.3:
                x = float(mean)
                for _ in range(rng.randint(0, 3)):
                    x = math.nextafter(x, 1 if rng.random() < 0.5 else 0)
            else:
                x = float(mean + rng.uniform(-10, 10) * sd)
        if not 0 < x < 1:
            continue
        # Mirrored where 1 - x is below 1 (x0 is at most 1e-15 here, so near
        # 1 these are the few doubles around 1 - x0).
        mirror = rng.random() < 0.5 and 1 - x < 1
        rows.append((b, a, 1 - x) if mirror else (a, b, x))
    return rows


def selection_beta_points(count):
    """The two places where min(a, b) <= 1 computes the other tail after the
    first came out above 1/2: I_0.1626(0.998, 1.279) (the upper tail by bup
    and bgrat is 0.80, the lower is then computed directly; 8.3 ulps
    without), and bpser's region x0 < 0.1, (x0 b0)^a0 <= 0.7 with b0 > 1,
    where the lower tail reaches about 0.7 (I_0.098(0.5, 5) = 0.68). Seeded
    draws in each, half mirrored."""
    rows = [(0.998108495473404, 1.2789067189001653, 0.16264650941079217),
            (1.0, 7.0, 0.0999), (0.5, 5.0, 0.098)]
    rng = random.Random(0x5EED_1B7F)
    while len(rows) < count:
        if len(rows) % 2:
            a0, b0, x0 = rng.uniform(0.5, 1.0), rng.uniform(1.0, 3.0), rng.uniform(0.1, 0.28)
        else:
            a0, b0 = rng.uniform(0.3, 1.0), rng.uniform(2.0, 39.0)
            x0 = rng.uniform(0.5, 1.0) * min(0.0999, 0.7 ** (1 / a0) / b0)
        rows.append((a0, b0, x0) if rng.random() < 0.5 else (b0, a0, 1 - x0))
    return rows


def tiny_beta_points(count):
    """Seeded draws with a parameter from 1e-300 to 1e-3: both such, or one
    against a parameter from 1e-3 to 1e300; x log-uniform from 1e-300 or
    uniform."""
    rng = random.Random(0x5EED_1B80)
    rows = []
    while len(rows) < count:
        a = 10 ** rng.uniform(-300, -3)
        b = 10 ** (rng.uniform(-300, -3) if len(rows) % 2 else rng.uniform(-3, 300))
        x = 10 ** rng.uniform(-300, 0) if rng.random() < 0.5 else rng.random()
        if 0 < x < 1:
            rows.append((a, b, x) if rng.random() < 0.5 else (b, a, x))
    return rows


def extra_beta_points():
    return skewed_beta_points(72) + selection_beta_points(48) + tiny_beta_points(60)


def subnormal_beta_points(count):
    """The fourth review's reproducers and seeded draws at subnormal x
    (log-uniform in the binary exponent, -1074 to -1022), cycling through
    three kinds: subnormal-x draws, a from 1e-3 to 40 against b from 1e-3 to
    1e300, where the lower tail is the small one and the expansions take x
    as their own x (bpser, fpser, bfrac); and subnormal-y draws, a from
    1e-20 to 1e-3 against b from 1e-2 to 1e300, where the lower tail is
    near 1 and the complement is computed directly by expansions that take
    the subnormal argument as their y = 1 - x (bgrat and bup on the
    exchanged pair, and apser), the region where they had failed; and a
    from 0.9 to 1.3 against b from 1e-3 to 1e5, whose lower tails are
    subnormal themselves or below the subnormal range."""
    rows = [(1e-12, 20.0, 1e-315), (1e-8, 50.0, 1e-320), (1e-6, 3.0, 1e-320),
            (5e-4, 59.2, 1e-323), (5e-4, 4.46, 1e-323), (1e-6, 3.0, 1e-315),
            (1e-4, 2.0, 1e-320), (0.05, 24.2, 1e-323)]
    rng = random.Random(0x5EED_1B82)
    while len(rows) < count:
        kind = len(rows) % 3
        if kind == 0:
            a, b = 10 ** rng.uniform(-20, -3), 10 ** rng.uniform(-2, 300)
        elif kind == 1:
            a, b = 10 ** rng.uniform(-3, math.log10(40)), 10 ** rng.uniform(-3, 300)
        else:
            a, b = rng.uniform(0.9, 1.3), 10 ** rng.uniform(-3, 5)
        x = float(2.0 ** rng.uniform(-1074, -1022))
        if x > 0:
            rows.append((a, b, x))
    return rows


def subnormal_beta_inverse_points(count):
    """The reviewer's three inverse reproducers (roots near 1e-315 and
    1e-320, which came out 0) and seeded targets whose roots are subnormal:
    the smaller tail, rounded, at a subnormal x, with the parameters drawn
    as in the first two kinds of subnormal_beta_points (a up to 10^0.5 in
    the subnormal-x kind), the targets normal."""
    rows = [(1e-12, 20.0, 7.217665643770263e-10, True),
            (1e-8, 50.0, 7.3234535389908855e-6, True),
            (1e-6, 3.0, 7.350569546937297e-4, True)]
    rng = random.Random(0x5EED_1B83)
    while len(rows) < count:
        if len(rows) % 2:
            a, b = 10 ** rng.uniform(-3, 0.5), 10 ** rng.uniform(-3, 300)
        else:
            a, b = 10 ** rng.uniform(-20, -3), 10 ** rng.uniform(-2, 300)
        x = float(2.0 ** rng.uniform(-1074, -1022))
        if x == 0:
            continue
        lower, upper = beta_reference(a, b, x)
        target = float(min(lower, upper))
        if target >= sys.float_info.min:
            rows.append((a, b, target, upper < lower))
    return rows


def huge_beta_reference(a, b, x):
    """(I_x, 1 - I_x) for parameters above 1e30, where the continued fraction
    would need about sqrt(a) terms: the normal deviate of x is then beyond
    60 (both tails 0 or 1 in binary64) unless x is the exact mean, 1/2 for
    a = b, where I_x = 1/2 by symmetry."""
    with mp.workdps(400):
        a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
        mean = a_m / (a_m + b_m)
        if a == b and x == 0.5:
            return mp.mpf(1) / 2, mp.mpf(1) / 2
        z = (x_m - mean) / mp.sqrt(a_m * b_m / (a_m + b_m) ** 3)
        assert abs(z) > 60, (a, b, x)
        return (mp.mpf(1), mp.mpf(0)) if z > 0 else (mp.mpf(0), mp.mpf(1))


def skewed_beta_reference(a, b, x, dps=DIGITS):
    """(I_x, 1 - I_x) for a skewed pair (is_skewed) by tanh-sinh quadrature of
    the density in the deviate z = (t - mean)/sd, at the digits extra_digits
    asks for. Each tail is integrated from x outwards to where the density is
    e^-200 of its value at x (or of its peak, on the side that holds it),
    over pieces a quarter of a unit in z wide, each scaled by its largest
    density, since mpmath's quad stops on an absolute tolerance (unscaled, a
    tail of 1e-99 came out 8e-7 off). A tail whose density at x is below
    e^-790 of the peak is below the binary64 range and returned as 0.
    check_skewed_reference compares it with the continued fraction where
    that is affordable."""
    hp = DIGITS + 30 + extra_digits(a, b)
    with mp.workdps(hp):
        a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
        n = a_m + b_m
        mean = a_m / n
        sd = mp.sqrt(a_m * b_m / (n * n * (n + 1)))
        log_beta = mp.loggamma(a_m) + mp.loggamma(b_m) - mp.loggamma(n)
        z_x = (x_m - mean) / sd
        z_min, z_max = -mean / sd, (1 - mean) / sd
        z_mode = ((a_m - 1) / (n - 2) - mean) / sd

    def log_density(z):
        with mp.workdps(hp):
            t = mean + sd * mp.mpf(z)
            if t <= 0 or t >= 1:
                return mp.ninf
            return mp.log(sd) + (a_m - 1) * mp.log(t) + (b_m - 1) * mp.log1p(-t) - log_beta

    def outer(z, direction, limit):
        reference = log_density(z)
        step = mp.mpf(1)
        while True:
            point = z + direction * step
            if (point - limit) * direction >= 0:
                return limit
            if log_density(point) < reference - 200:
                return point
            step *= 2

    def integrate(u, v):
        inside = [z_mode] if u < z_mode < v else []
        scale = max(log_density(c) for c in [u, v] + inside)
        if u >= v or scale == mp.ninf:
            return mp.mpf(0)

        def scaled(z):
            value = log_density(z)
            if value == mp.ninf:
                return mp.mpf(0)
            with mp.workdps(hp):
                result = mp.exp(value - scale)
            return +result

        pieces = max(4, min(int(mp.ceil(4 * (v - u))), 400))
        with mp.workdps(dps + 10):
            points = [u + (v - u) * i / pieces for i in range(pieces + 1)]
            value = mp.quad(scaled, points)
        with mp.workdps(hp):
            return value * mp.exp(scale)

    with mp.workdps(dps + 10):
        z = mp.mpf(z_x)
        if log_density(z) < log_density(z_mode) - 790:
            return (mp.mpf(1), mp.mpf(0)) if z > z_mode else (mp.mpf(0), mp.mpf(1))
        if z <= z_mode:
            low, high = outer(z, -1, mp.mpf(z_min)), outer(mp.mpf(z_mode), 1, mp.mpf(z_max))
        else:
            low, high = outer(mp.mpf(z_mode), -1, mp.mpf(z_min)), outer(z, 1, mp.mpf(z_max))
        lower, upper = integrate(low, z), integrate(z, high)
    with mp.workdps(dps + 10):
        assert abs(lower + upper - 1) < mp.mpf(10) ** -(dps + 2), (a, b, x)
    return lower, upper


def check_skewed_reference():
    """skewed_beta_reference against the continued fraction on pairs where
    the fraction is affordable, near the mean and in deep tails."""
    worst = mp.mpf(0)
    for a, b, k in [(1e4, 1e12, -30), (150, 1e15, 40), (150, 1e15, -9), (2000, 1e9, 25),
                    (200, 1e5, 0.5), (1e3, 1e9, -3)]:
        mean, sd = a / (a + b), math.sqrt(a * b / ((a + b) ** 2 * (a + b + 1)))
        x = mean + k * sd
        lower, upper = skewed_beta_reference(a, b, x)
        with mp.workdps(DIGITS + 30):
            a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
            if x_m < (a_m + 1) / (a_m + b_m + 2):
                f_lower = _beta_fraction(a_m, b_m, x_m)
                f_upper = 1 - f_lower
            else:
                f_upper = _beta_fraction(b_m, a_m, 1 - x_m)
                f_lower = 1 - f_upper
        for mine, theirs in [(lower, f_lower), (upper, f_upper)]:
            worst = max(worst, abs(mine / theirs - 1))
    assert worst < mp.mpf(10) ** -40, worst
    print('skewed references agree with the continued fraction to', mp.nstr(worst, 3))


def ln_beta_points():
    values = [1e-300, 1e-3, 0.5, 1.0, 3.5, 9.75, 10.0, 20.0, 1e3, 1e6, 1e10, 1e15, 1e100, 1e300]
    rows = [(a, b) for i, a in enumerate(values) for b in values[i:]]
    rng = random.Random(0x5EED_10B7)
    for k in range(150):
        top = [1, 1.3, 8][k % 3]
        rows.append((10 ** rng.uniform(-3, top), 10 ** rng.uniform(-3, top)))
    # One parameter from 1e10 to 1e300 against one below 20, where ln Gamma(a)
    # and a ln b cancel, and pairs within 1e-3 of the curve B(a, b) = 1.
    rng = random.Random(0x5EED_10B8)
    for k in range(120):
        if k % 2:
            big, small = 10 ** rng.uniform(10, 300), 10 ** rng.uniform(-3, 1.3)
            rows.append((big, small) if rng.random() < 0.5 else (small, big))
        else:
            a = 10 ** rng.uniform(-0.5, 0.9)
            with mp.workdps(30):
                b = float(mp.findroot(lambda t: mp.beta(a, t) - 1, 1.0 / a if a > 1 else 1.0))
            rows.append((a, b * (1 + rng.uniform(-1e-3, 1e-3))))
    return rows


def solve_root(tail, target, low, high):
    """The root of ln tail(v) = ln target on [low, high] (tail monotone):
    bisection in ln v at 25 digits, then Newton at full precision. A root
    below `low` (one that underflows binary64) is returned as zero."""
    with mp.workdps(25):
        at_low, at_high = tail(low)[0], tail(high)[0]
        if at_low == target:
            return low
        if at_high == target:
            return high
        # Both endpoint values can round to one for a tiny shape.
        increasing = at_low < target
        if increasing != (at_high > target):
            return mp.mpf(0)
        lo, hi = mp.log(low), mp.log(high)
        for _ in range(60):
            mid = (lo + hi) / 2
            value = tail(mp.exp(mid))[0]
            if (value < target) == increasing:
                lo = mid
            else:
                hi = mid
        v = mp.exp((lo + hi) / 2)
    with mp.workdps(DIGITS + 30):
        v = mp.mpf(v)
        for _ in range(4):
            value, derivative = tail(v)
            v = v - (value - target) / derivative
            assert low / 2 < v < 2 * high, 'Newton left the bracket'
    return v


def random_target(rng):
    """A target: log-uniform from 1e-300 or uniform up to 1/2."""
    return 10 ** rng.uniform(-300, -0.302) if rng.random() < 0.4 else rng.uniform(1e-6, 0.5)


# Parameters from which the inverse references are the normal quantile with
# its first Cornish-Fisher term (narrow_gamma_root, narrow_beta_root): the
# next terms are below 1e-4 of an ulp of the root there.
NARROW = 1e24


def gamma_inverse_points():
    rows = []
    for a in [1e-3, 0.1, 0.5, 1.0, 2.5, 7.25, 20.5, 100.0, 1e4, 1e6, 1e8]:
        for t in [1e-300, 1e-100, 1e-20, 1e-5, 0.01, 0.3, 0.5]:
            for upper in [False, True]:
                rows.append((a, t, upper))
    rng = random.Random(0x5EED_6A35)
    for k in range(80):
        rows.append((10 ** rng.uniform(-3, 7), random_target(rng), k % 2 == 1))
    # Distributions about as narrow as the spacing of the root, and narrower.
    for k in range(24):
        a = 10 ** rng.uniform(25, 300)
        rows.append((a, [1e-300, 1e-20, 0.01, 0.3, 0.5, 0.5][k % 6], k % 2 == 1))
    return rows


def narrow_gamma_root(a, t, upper):
    """x = a + z sqrt(a) + (z^2 - 1)/3 with Phi(z) = t (lower) or 1 - t."""
    with mp.workdps(400):
        z = mp.sqrt(2) * mp.erfinv(2 * mp.mpf(t) - 1)
        z = -z if upper else z
        a_m = mp.mpf(a)
        return a_m + z * mp.sqrt(a_m) + (z * z - 1) / 3


def gamma_inverse_reference(a, t, upper):
    if a >= NARROW:
        return narrow_gamma_root(a, t, upper)
    a_m = mp.mpf(a)

    def tail(v):
        p, q = gamma_reference(a, v)
        density = mp.exp((a_m - 1) * mp.log(v) - v - mp.loggamma(a_m))
        return (q, -density) if upper else (p, density)

    target = mp.mpf(t)
    return solve_root(tail, target, mp.mpf(10) ** -330, mp.mpf(10) ** 10)


def beta_inverse_points():
    rows = []
    parameters = [1e-3, 0.5, 2.5, 39.5, 1e3, 1e6]
    for a in parameters:
        for b in parameters:
            for t in [1e-300, 1e-50, 1e-8, 0.05, 0.5]:
                for upper in [False, True]:
                    rows.append((a, b, t, upper))
    rows.append((1.0, 2.0, math.ulp(0.0), False))
    rows.append((0.142063, 1.29872, 0.292778, True))
    rng = random.Random(0x5EED_1B7D)
    for k in range(120):
        a, b = 10 ** rng.uniform(-3, 5), 10 ** rng.uniform(-3, 5)
        rows.append((a, b, random_target(rng), k % 2 == 1))
    for k in range(24):
        scale = 10 ** rng.uniform(25, 300)
        a, b = scale * rng.uniform(0.1, 1), scale * rng.uniform(0.1, 1)
        rows.append((a, b, [1e-300, 1e-20, 0.01, 0.3, 0.5, 0.5][k % 6], k % 2 == 1))
    return rows


def extra_beta_inverse_points():
    """The reviewer's reproducers and seeded draws: skewed narrow pairs
    (the smaller parameter from 1e24, where narrow_beta_root is exact to far
    below an ulp, and the larger 1e15 to 1e250 times it), and parameters
    from 1e-300 to 1e-3 (both, or one against one from 1e-3 to 1e300)."""
    rows = [(1e60, 1e290, 0.3, True),
            (2.432117251977417e51, 5.1048133974015135e230, 0.4549731862816562, True),
            (8.288370952312097e34, 1.1312309778639914e154, 4.3735193765789553e-38, True),
            (5.198634021390435e227, 3.4267091073447067e211, 0.24898533322904742, False),
            (1e-300, 10.0, 1e-100, True),
            (3.0551701123392175e-37, 7.964106749532495e89, 2.9442582123309003e-214, True),
            (0.01, 1e-300, 1e-100, False)]
    rng = random.Random(0x5EED_1B81)
    while len(rows) < 7 + 32:
        a = 10 ** rng.uniform(24, 60)
        b = a * 10 ** rng.uniform(15, 250)
        if b > 1e307:
            continue
        pair = (a, b) if rng.random() < 0.5 else (b, a)
        rows.append(pair + (random_target(rng), len(rows) % 2 == 1))
    while len(rows) < 7 + 32 + 60:
        a = 10 ** rng.uniform(-300, -3)
        b = 10 ** (rng.uniform(-300, -3) if len(rows) % 2 else rng.uniform(-3, 300))
        pair = (a, b) if rng.random() < 0.5 else (b, a)
        rows.append(pair + (random_target(rng), rng.random() < 0.5))
    return rows


def extra_gamma_inverse_points():
    """gamma_q_inv(1e-300, 1e-100), whose root underflows, and seeded draws
    with a from 1e-300 to 1e-3."""
    rows = [(1e-300, 1e-100, True)]
    rng = random.Random(0x5EED_6A36)
    while len(rows) < 41:
        rows.append((10 ** rng.uniform(-300, -3), random_target(rng), len(rows) % 2 == 1))
    return rows


def narrow_beta_root(a, b, t, upper):
    """x = mean + sd (z + g (z^2 - 1)/6), g the skewness, Phi(z) = t
    (lower) or 1 - t."""
    with mp.workdps(400):
        a_m, b_m = mp.mpf(a), mp.mpf(b)
        n = a_m + b_m
        z = mp.sqrt(2) * mp.erfinv(2 * mp.mpf(t) - 1)
        z = -z if upper else z
        sd = mp.sqrt(a_m * b_m / (n * n * (n + 1)))
        skew = 2 * (b_m - a_m) * mp.sqrt(n + 1) / ((n + 2) * mp.sqrt(a_m * b_m))
        return a_m / n + sd * (z + skew * (z * z - 1) / 6)


def beta_inverse_reference(a, b, t, upper):
    half = mp.mpf(1) / 2
    if a == b and t == half:
        return half
    if min(a, b) >= NARROW:
        return narrow_beta_root(a, b, t, upper)
    a_m, b_m = mp.mpf(a), mp.mpf(b)
    target = mp.mpf(t)
    if a == 1.0:
        # I_x(1, b) = 1 - (1 - x)^b. At t = 2^-1074 and b = 2 the
        # t^2/8 term decides which side of the midpoint the root is on.
        with mp.workdps(400):
            log_upper = mp.log(target) if upper else mp.log1p(-target)
            return -mp.expm1(log_upper / b_m)
    with mp.workdps(mp.mp.dps + extra_digits(a, b)):
        log_beta = mp.loggamma(a_m) + mp.loggamma(b_m) - mp.loggamma(a_m + b_m)

    def tail_in(v, swap):
        # v = x, or v = y = 1 - x with the parameters exchanged.
        aa, bb = (b_m, a_m) if swap else (a_m, b_m)
        lower, upper_value = beta_reference(float(aa), float(bb), v) if mp.mp.dps < 40 else \
            _beta_exact(aa, bb, v)
        density = mp.exp((aa - 1) * mp.log(v) + (bb - 1) * mp.log1p(-v) - log_beta)
        # In y the roles of the tails exchange.
        want_upper = upper != swap
        return (upper_value, -density) if want_upper else (lower, density)

    half_lower, half_upper = _beta_exact(a_m, b_m, half)
    at_half = half_upper if upper else half_lower
    if target == at_half:
        return half
    swap = target < at_half if upper else target > at_half
    v = solve_root(lambda v: tail_in(v, swap), target, mp.mpf(10) ** -330, half)
    return 1 - v if swap else v


def _beta_exact(a_m, b_m, v):
    with mp.workdps(DIGITS + 30 + extra_digits(float(a_m), float(b_m))):
        if v < (a_m + 1) / (a_m + b_m + 2):
            lower = _beta_fraction(a_m, b_m, v)
            return lower, 1 - lower
        upper = _beta_fraction(b_m, a_m, 1 - v)
        return 1 - upper, upper


def write_fixtures():
    mp.mp.dps = DIGITS
    header = [
        '//! Generated by `scripts/generate_incomplete_gamma_beta.py`; do not edit.',
        '//!',
        '//! mpmath references at exact binary64 inputs, about 50 significant',
        '//! digits, stored as `hi + lo` so errors can be measured to a fraction of',
        '//! an ulp. A tail below 10^-340 is stored as zero (it underflows).',
        '',
    ]
    lines = header[:]
    lines.append('/// `(a, x, P hi, P lo, Q hi, Q lo)`.')
    rows = []
    for a, x in gamma_points():
        p, q = gamma_reference(a, x)
        rows.append((a, x) + split(p) + split(q))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static GAMMA: [[f64; 6]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    lines.append('/// `(a, b, x, I hi, I lo, 1 - I hi, 1 - I lo)`.')
    rows = []
    for a, b, x in beta_points() + extra_beta_points():
        lower, upper = beta_reference(a, b, x)
        if a < 1e-15 and b in (1.0, 2.0):
            check_closed_form(a, b, x, upper)
        rows.append((a, b, x) + split(lower) + split(upper))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static BETA: [[f64; 7]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    lines.append('/// `(a, b, x, I hi, I lo, 1 - I hi, 1 - I lo)` at subnormal `x`.')
    rows = []
    for a, b, x in subnormal_beta_points(458):
        lower, upper = beta_reference(a, b, x)
        rows.append((a, b, x) + split(lower) + split(upper))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static BETA_SUBNORMAL: [[f64; 7]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    lines.append('/// `(a, b, ln B hi, ln B lo)`.')
    rows = []
    for a, b in ln_beta_points():
        # ln Gamma(b) and ln Gamma(a + b) are near b ln b: carry enough digits
        # that their difference keeps 50.
        extra = int(math.log10(max(a, b, 10.0) * math.log(max(a, b, 10.0)))) + 10
        with mp.workdps(DIGITS + 20 + extra):
            value = mp.loggamma(mp.mpf(a)) + mp.loggamma(mp.mpf(b)) - mp.loggamma(mp.mpf(a) + mp.mpf(b))
        rows.append((a, b) + split(value))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static LN_BETA: [[f64; 4]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    (TESTS / 'incomplete_fixtures.rs').write_text('\n'.join(lines) + '\n')
    rustfmt(TESTS / 'incomplete_fixtures.rs')
    print('forward fixtures written')

    lines = header[:]
    lines.append('/// `(a, t, upper, x hi, x lo)`: `P(a, x) = t`, or `Q(a, x) = t` when')
    lines.append('/// `upper` is 1. A root below the binary64 range is stored as zero.')
    rows = []
    for a, t, upper in gamma_inverse_points() + extra_gamma_inverse_points():
        root = gamma_inverse_reference(a, t, upper)
        rows.append((a, t, 1.0 if upper else 0.0) + split(root))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static GAMMA_INVERSE: [[f64; 5]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    lines.append('/// `(a, b, t, upper, x hi, x lo)`: `I_x(a, b) = t`, or `1 - I_x(a, b) = t`')
    lines.append('/// when `upper` is 1.')
    rows = []
    for a, b, t, upper in (beta_inverse_points() + extra_beta_inverse_points()
                           + subnormal_beta_inverse_points(43)):
        root = beta_inverse_reference(a, b, t, upper)
        rows.append((a, b, t, 1.0 if upper else 0.0) + split(root))
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static BETA_INVERSE: [[f64; 6]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    (TESTS / 'incomplete_inverse_fixtures.rs').write_text('\n'.join(lines) + '\n')
    rustfmt(TESTS / 'incomplete_inverse_fixtures.rs')
    print('inverse fixtures written')


def cross_check(sample=40):
    """Compare the references with mpmath's own betainc/gammainc where those
    are fast, each tail evaluated directly."""
    mp.mp.dps = DIGITS
    worst = mp.mpf(0)
    for a, b, x in beta_points()[::max(1, len(beta_points()) // sample)]:
        if max(a, b) > 400:
            continue
        lower, upper = beta_reference(a, b, x)
        a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
        direct_lower = mp.betainc(a_m, b_m, 0, x_m, regularized=True)
        with mp.workdps(DIGITS + 400):
            y_m = 1 - x_m  # exact: x may be 1e-300
        direct_upper = mp.betainc(b_m, a_m, 0, y_m, regularized=True)
        for mine, theirs in [(lower, direct_lower), (upper, direct_upper)]:
            if theirs > mp.mpf(10) ** -300:
                worst = max(worst, abs(mine / theirs - 1))
    assert worst < mp.mpf(10) ** -40, worst
    print('beta references agree with mpmath.betainc to', mp.nstr(worst, 3))


def fraction_depth(a, x):
    """`incgamma::fraction_depth`, as the Rust code computes it."""
    near = min(13 * math.sqrt(a / (x - a)) + 3, 24.0) if x > a else 24.0
    if a > 200:
        near = near * math.sqrt(math.sqrt(200 / a)) + 1
    far = (1.7 + 9.3 / math.sqrt(x)) ** 2
    return math.ceil(max(far, near))


def fraction_depths():
    """The smallest depth from which the backward evaluation of Legendre's
    fraction for Gamma(a, x) has a truncation error below 2^-57, on a grid
    over the region where it is selected, against the fit; the fit must
    leave at least one level to spare at every point."""
    def backward(a, x, depth):
        tail = mp.mpf(0)
        for k in range(depth, 0, -1):
            tail = -k * (k - a) / ((x - a) + (2 * k + 1) + tail)
        return 1 / ((x + 1 - a) + tail)

    points = []
    for a in [1e-3, 0.5, 0.9, 1.5, 2.5, 5.5, 10.5, 15.5, 19.9]:
        for x in [1.1, 1.3, 1.6, 2, 4, 8, 16, 64, 512, a + 1 / (3 * max(a, 1.1)) + 0.01,
                  a + 0.5, a + 2, 1.5 * a + 1, 4 * a + 4]:
            if x >= 1.1 and x - 1 / (3 * x) >= a:
                points.append((a, x))
    for a in [20.5, 40.5, 100.5, 200.5, 300.5, 1e3 + 0.5, 3e3 + 0.5, 1e4 + 0.5, 3e4 + 0.5,
              1e5 + 0.5, 1e6 + 0.5, 1e7 + 0.5, 1e8 + 0.5]:
        for k in [1.4, 1.45, 1.6, 2, 5]:
            points.append((a, a * k))
    with mp.workdps(30):
        for a, x in points:
            a_m, x_m = mp.mpf(a), mp.mpf(x)
            exact = backward(a_m, x_m, 2 * fraction_depth(a, x) + 60)
            low, high = 1, 2 * fraction_depth(a, x) + 60
            while low < high:
                middle = (low + high) // 2
                if abs(backward(a_m, x_m, middle) / exact - 1) <= mp.mpf(2) ** -57:
                    high = middle
                else:
                    low = middle + 1
            print(f'a = {a:g}, x = {x:g}: needs {low}, fit {fraction_depth(a, x)}')
            assert fraction_depth(a, x) >= low + 1, (a, x)


if __name__ == '__main__':
    if '--fraction-depths' in sys.argv:
        fraction_depths()
        sys.exit()
    write_coefficients()
    if '--coefficients-only' not in sys.argv:
        cross_check()
        check_skewed_reference()
        write_fixtures()

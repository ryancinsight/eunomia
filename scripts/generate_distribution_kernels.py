"""Regenerate the erfcx coefficients and the distribution-kernel fixtures.

Writes two files:

* ``crates/eunomia/src/traits/special/erf_coefficients.rs``: polynomials for
  ``erfcx(x) = exp(x^2) erfc(x)`` on six pieces of ``[0, 4)`` (in ``x - mid``,
  the constant term as ``hi + lo``) and, from 4 on, for
  ``G(s) = (x sqrt(pi) erfcx(x) - 1)/s`` in ``s = 1/x^2``, each a Chebyshev
  fit (``mpmath.chebyfit``) to well below the binary64 spacing, checked here
  at 2000 points per piece after rounding the coefficients;
* ``crates/eunomia/tests/float_special/distribution_fixtures.rs``: references
  for the gamma and beta densities and their logarithms, ``erfcx``,
  ``erf_inv`` and ``erfc_inv`` at exact binary64 inputs, about 50 digits,
  stored as ``hi + lo``.

Inputs are binary64 values; mpmath evaluates them exactly as binary numbers.
Beside fixed grids over each region and its boundaries, the fixtures hold
points drawn from a seeded generator, so they are reproducible. Densities are
``exp`` of the log-density ``(a - 1) ln x - x - ln Gamma(a)`` (or ``(a - 1)
ln x + (b - 1) ln(1 - x) - ln B(a, b)``) evaluated with enough digits beyond
50 to cover the cancellation between its terms; a density below 10^-340 is
stored as zero (it underflows) while its logarithm is kept. The inverses are
roots of ``ln erfc(w) = ln q`` (``mpmath.findroot`` from mpmath's own
``erfinv`` where it is in range), so subnormal arguments are references too.

Run from the repository root with
``python3 scripts/generate_distribution_kernels.py`` (mpmath 1.4.1).
"""
from pathlib import Path
import math
import random
import subprocess

import mpmath as mp

from generate_incomplete_gamma_beta import NAMED_CONSTANTS
from generate_incomplete_gamma_beta import literal as incomplete_literal

# Further `core::f64::consts` values clippy's `approx_constant` knows.
with mp.workdps(60):
    for _name, _value in [('FRAC_2_SQRT_PI', 2 / mp.sqrt(mp.pi)), ('FRAC_PI_3', mp.pi / 3),
                          ('FRAC_PI_6', mp.pi / 6), ('FRAC_PI_8', mp.pi / 8),
                          ('LOG2_10', mp.log(10, 2)), ('LOG10_2', mp.log10(2))]:
        NAMED_CONSTANTS[float(_value)] = _name

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / 'crates/eunomia/src/traits/special/erf_coefficients.rs'
TESTS = ROOT / 'crates/eunomia/tests/float_special/distribution_fixtures.rs'
DIGITS = 50
BREAKS = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0]


def rustfmt(path):
    subprocess.run(['rustfmt', '--edition', '2021', str(path)], check=True)


def literal(value):
    """A Rust f64 literal that round-trips `value` exactly (a named
    `core::f64::consts` value spelled as that constant)."""
    value = float(value)
    if math.isinf(value):
        return 'f64::INFINITY' if value > 0 else 'f64::NEG_INFINITY'
    if value == 0.0 and math.copysign(1.0, value) < 0:
        return '-0.0'
    return incomplete_literal(value)


def split(value):
    """`(hi, lo)`: the nearest binary64 and the nearest binary64 to the rest."""
    hi = float(value)
    if math.isinf(hi) or hi == 0.0:
        return hi, 0.0
    return hi, float(value - mp.mpf(hi))


def erfcx(x):
    return mp.erfc(x) * mp.exp(x * x)


# --- erfcx coefficients ------------------------------------------------------

def fit_piece(lo, hi):
    lo, hi = mp.mpf(lo), mp.mpf(hi)
    mid, h = (lo + hi) / 2, (hi - lo) / 2
    floor = erfcx(hi)
    for n in range(8, 40):
        coefficients, error = mp.chebyfit(lambda u: erfcx(u + mid), [-h, h], n, error=True)
        if error < floor * mp.mpf(2) ** -62:
            return float(mid), coefficients[::-1]
    raise RuntimeError('no fit')


def asymptotic_g(s):
    if s == 0:
        return mp.mpf(-0.5)
    x = 1 / mp.sqrt(s)
    return (x * mp.sqrt(mp.pi) * erfcx(x) - 1) / s


def fit_asymptotic():
    end = mp.mpf(1) / 16
    for n in range(8, 40):
        coefficients, error = mp.chebyfit(asymptotic_g, [0, end], n, error=True)
        if error * end < mp.mpf(2) ** -63:
            return coefficients[::-1]
    raise RuntimeError('no fit')


def evaluate_piece(mid, head, tail, x):
    """The Rust evaluation in binary64 (no fused multiply-add)."""
    u = x - mid
    total = 0.0
    for c in reversed(tail):
        total = total * u + c
    return head[0] + (total * u + head[1])


ERF_INV_BREAKS = [0.0, 0.25, 0.5, 0.7225]


def erf_inv_ratio(t):
    if t == 0:
        return mp.sqrt(mp.pi) / 2
    return mp.erfinv(mp.sqrt(t)) / mp.sqrt(t)


def fit_erf_inv_piece(lo, hi):
    """`R(t) = erf^-1(sqrt t)/sqrt t` in `u = t - mid` (`mid = 0` on the first
    piece, so its constant term is `sqrt(pi)/2`)."""
    lo, hi = mp.mpf(lo), mp.mpf(hi)
    mid = mp.mpf(0) if lo == 0 else (lo + hi) / 2
    floor = erf_inv_ratio(lo)
    for n in range(8, 60):
        coefficients, error = mp.chebyfit(lambda u: erf_inv_ratio(u + mid), [lo - mid, hi - mid], n,
                                          error=True)
        if error < floor * mp.mpf(2) ** -62:
            return float(mid), coefficients[::-1]
    raise RuntimeError('no fit')


def write_coefficients():
    mp.mp.dps = DIGITS
    lines = [
        '//! Polynomials for `erfcx(x) = e^(x^2) erfc(x)` and the central `erf^-1`.',
        '//!',
        '//! Generated by `scripts/generate_distribution_kernels.py`; do not edit.',
        '//! Chebyshev fits (`mpmath.chebyfit`); each fit\'s error is below `2^-62` of',
        '//! the function on its piece, and the rounded coefficients are checked',
        '//! there at 2000 points.',
        '',
        '/// One piece of `[0, 4)`: `erfcx(mid + u) = head[0] + (head[1] + u P(u))`,',
        '/// `P(u) = tail[0] + tail[1] u + ...`, for `x < end`.',
        'pub(super) struct ErfcxPiece {',
        '    pub(super) end: f64,',
        '    pub(super) mid: f64,',
        '    pub(super) head: [f64; 2],',
        '    pub(super) tail: &\'static [f64],',
        '}',
        '',
    ]
    pieces = []
    worst = 0.0
    for lo, hi in zip(BREAKS, BREAKS[1:]):
        mid, coefficients = fit_piece(lo, hi)
        head = split(coefficients[0])
        tail = [float(c) for c in coefficients[1:]]
        for i in range(2001):
            x = lo + (hi - lo) * i / 2000
            if x >= hi:
                continue
            value = evaluate_piece(mid, head, tail, x)
            reference = erfcx(mp.mpf(x))
            worst = max(worst, float(abs(value - reference) / reference / mp.mpf(2) ** -52))
        pieces.append((hi, mid, head, tail))
    print(f'erfcx pieces: max {worst:.3f} ulps (binary64 evaluation, unfused)')
    lines.append(f'pub(super) static ERFCX_PIECES: [ErfcxPiece; {len(pieces)}] = [')
    for hi, mid, head, tail in pieces:
        lines.append('    ErfcxPiece {')
        lines.append(f'        end: {literal(hi)},')
        lines.append(f'        mid: {literal(mid)},')
        lines.append(f'        head: [{literal(head[0])}, {literal(head[1])}],')
        lines.append('        tail: &[')
        lines += [f'            {literal(c)},' for c in tail]
        lines.append('        ],')
        lines.append('    },')
    lines.append('];')
    lines.append('')
    asymptotic = [float(c) for c in fit_asymptotic()]
    lines.append('/// `G(s)`, `s = 1/x^2`, ascending powers: `erfcx(x) = (1 + s G(s)) / (x sqrt(pi))`')
    lines.append('/// for `x >= 4`.')
    lines.append(f'pub(super) const ERFCX_ASYMPTOTIC: [f64; {len(asymptotic)}] = [')
    lines += [f'    {literal(c)},' for c in asymptotic]
    lines.append('];')
    lines.append('')
    lines.append('/// One piece of `t = p^2` in `[0, 0.7225]` (`|p| <= 0.85`):')
    lines.append('/// `erf^-1(p) / p = head[0] + (head[1] + u P(u))`, `u = t - mid`, for `t < end`')
    lines.append('/// (the last piece also at its end).')
    lines.append('pub(super) struct ErfInvPiece {')
    lines.append('    pub(super) end: f64,')
    lines.append('    pub(super) mid: f64,')
    lines.append('    pub(super) head: [f64; 2],')
    lines.append("    pub(super) tail: &'static [f64],")
    lines.append('}')
    lines.append('')
    pieces = []
    worst = 0.0
    for lo, hi in zip(ERF_INV_BREAKS, ERF_INV_BREAKS[1:]):
        mid, coefficients = fit_erf_inv_piece(lo, hi)
        head = split(coefficients[0])
        tail = [float(c) for c in coefficients[1:]]
        for i in range(2001):
            t = lo + (hi - lo) * i / 2000
            p = math.sqrt(t)
            value = p * evaluate_piece(mid, head, tail, p * p)
            if p == 0:
                continue
            reference = mp.erfinv(mp.mpf(p))
            worst = max(worst, float(abs(value - reference) / reference / mp.mpf(2) ** -52))
        pieces.append((hi, mid, head, tail))
    print(f'erf_inv pieces: max {worst:.3f} ulps (binary64 evaluation, unfused)')
    lines.append(f'pub(super) static ERF_INV_PIECES: [ErfInvPiece; {len(pieces)}] = [')
    for hi, mid, head, tail in pieces:
        lines.append('    ErfInvPiece {')
        lines.append(f'        end: {literal(hi)},')
        lines.append(f'        mid: {literal(mid)},')
        lines.append(f'        head: [{literal(head[0])}, {literal(head[1])}],')
        lines.append('        tail: &[')
        lines += [f'            {literal(c)},' for c in tail]
        lines.append('        ],')
        lines.append('    },')
    lines.append('];')
    lines.append('')
    # `FRAC_2_SQRT_PI / 2` (exact) is the high part.
    high = 0.5 * float(2 / mp.sqrt(mp.pi))
    lines.append('/// `1/sqrt(pi) - FRAC_2_SQRT_PI / 2`.')
    lines.append(f'pub(super) const FRAC_1_SQRT_PI_LO: f64 = {literal(1 / mp.sqrt(mp.pi) - mp.mpf(high))};')
    SRC.write_text('\n'.join(lines) + '\n')
    rustfmt(SRC)
    print('coefficients written')


# --- fixtures ----------------------------------------------------------------

def gamma_log_density(a, x):
    a_m, x_m = mp.mpf(a), mp.mpf(x)
    with mp.workdps(30):
        size = a_m * (abs(mp.log(x_m)) + mp.log(a_m + 2)) + x_m + 1
        extra = int(mp.log10(size)) + 1
    with mp.workdps(DIGITS + 35 + extra):
        value = (a_m - 1) * mp.log(x_m) - x_m - mp.loggamma(a_m)
        return +value


def beta_log_density(a, b, x):
    a_m, b_m, x_m = mp.mpf(a), mp.mpf(b), mp.mpf(x)
    with mp.workdps(30):
        size = ((a_m + b_m) * (abs(mp.log(x_m)) + abs(mp.log1p(-x_m)) + mp.log(a_m + b_m + 2))
                + 1)
        extra = int(mp.log10(size)) + 1
    with mp.workdps(DIGITS + 35 + extra):
        value = ((a_m - 1) * mp.log(x_m) + (b_m - 1) * mp.log1p(-x_m)
                 - (mp.loggamma(a_m) + mp.loggamma(b_m) - mp.loggamma(a_m + b_m)))
        return +value


def density_row(log_value):
    with mp.workdps(DIGITS + 10):
        value = mp.exp(log_value) if log_value > -800 else mp.mpf(0)
        if value != 0 and value < mp.mpf(10) ** -340:
            value = mp.mpf(0)
        overflow = value > mp.mpf(1.7976931348623157e308)
        d = (math.inf, 0.0) if overflow else split(value)
        return d + split(log_value)


def log_uniform(rng, low, high):
    return math.exp(rng.uniform(math.log(low), math.log(high)))


GAMMA_SHAPES = [1e-300, 1e-100, 1e-10, 1e-3, 0.1, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.5, 5.0,
                9.75, 9.999999999999998, 10.0, 10.5, 20.0, 50.0, 100.0, 1e3, 1e4, 1e6,
                1e8, 1e12, 1e15, 1e20, 1e50, 1e100, 1e200, 1e300]


def gamma_points():
    rng = random.Random(20261222)
    points = []
    for a in GAMMA_SHAPES:
        xs = [5e-324, 1e-310, 1e-300, 1e-100, 1e-10, 1e-3, 0.5, 1.0, 2.0, 10.0, 100.0,
              700.0, 1e4, 1e8, 1e300]
        sd = math.sqrt(a)
        for k in (-30, -6, -3, -1, -0.25, 0, 0.25, 1, 3, 6, 30):
            x = a + k * sd
            if x > 0:
                xs.append(x)
        xs += [a * f for f in (1e-3, 0.1, 0.5, 0.9, 0.99, 1.01, 1.1, 2.0, 10.0)]
        for x in xs:
            if 0 < x < math.inf:
                points.append((a, x))
    for _ in range(1500):
        a = log_uniform(rng, 1e-6, 1e6) if rng.random() < 0.8 else log_uniform(rng, 1e-300, 1e300)
        r = rng.random()
        if r < 0.5:
            x = a + rng.gauss(0, 1) * 4 * math.sqrt(a)
            if x <= 0:
                x = a * rng.random()
        elif r < 0.8:
            x = log_uniform(rng, 1e-300, 1e4)
        else:
            x = log_uniform(rng, 1e-6, 1e6) * a
        if 0 < x < 1e308:
            points.append((a, x))
    return points


BETA_SHAPES = [1e-300, 1e-20, 1e-5, 0.1, 0.5, 1.0, 1.5, 2.0, 5.0, 9.5, 10.0, 15.0, 40.0,
               100.0, 1e3, 1e5, 1e8, 1e15, 1e100, 1e300]


def beta_moments(a, b):
    a_m, b_m = mp.mpf(a), mp.mpf(b)
    mean = a_m / (a_m + b_m)
    sd = mp.sqrt(a_m * b_m / (a_m + b_m + 1)) / (a_m + b_m)
    return float(mean), float(sd)


def beta_points():
    rng = random.Random(20261223)
    points = []
    for a in BETA_SHAPES:
        for b in BETA_SHAPES:
            mean, sd = beta_moments(a, b)
            xs = [5e-324, 1e-300, 1e-30, 1e-5, 0.1, 0.5, 0.9, 1 - 1e-5, 1 - 2 ** -53]
            for k in (-6, -2, -0.5, 0, 0.5, 2, 6):
                x = mean + k * sd
                if 0 < x < 1:
                    xs.append(x)
            for x in xs:
                if 0 < x < 1:
                    points.append((a, b, x))
    for _ in range(2000):
        a = log_uniform(rng, 1e-4, 1e4) if rng.random() < 0.8 else log_uniform(rng, 1e-300, 1e300)
        b = log_uniform(rng, 1e-4, 1e4) if rng.random() < 0.8 else log_uniform(rng, 1e-300, 1e300)
        mean, sd = beta_moments(a, b)
        r = rng.random()
        if r < 0.5:
            x = mean + rng.gauss(0, 1) * 3 * sd
        elif r < 0.75:
            x = log_uniform(rng, 1e-300, 0.5)
        elif r < 0.9:
            x = 1 - log_uniform(rng, 2 ** -53, 0.5)
        else:
            x = rng.random()
        if 0 < x < 1:
            points.append((a, b, x))
    # subnormal arguments and both overflowing parameters
    for a, b in [(0.5, 3.0), (2.0, 7.0), (12.5, 40.0), (1e3, 2.0), (0.05, 24.2)]:
        for x in (5e-324, 1e-320, 3e-315, 2e-310):
            points.append((a, b, x))
    for a, b in [(1e308, 1e308), (1.5e308, 3e307), (1e308, 5e307)]:
        mean = beta_moments(a, b)[0]
        for x in (mean, math.nextafter(mean, 0), math.nextafter(mean, 1), 0.5, 0.25):
            points.append((a, b, x))
    return points


def erfcx_points():
    rng = random.Random(20261224)
    xs = [0.0, -0.0, 1e-300, 1e-8, 0.1, 0.25, 0.4999999999999999, 0.5, 0.75, 1.0, 1.25, 1.5,
          1.75, 2.0, 2.5, 2.9999999999999996, 3.0, 3.5, 3.9999999999999996, 4.0, 4.5, 6.0, 10.0,
          26.0, 27.0, 100.0, 1e4, 1e8, 1e20, 1e100, 1e154, 1e200, 1e300, 1.7976931348623157e308,
          -1e-8, -0.1, -0.5, -1.0, -2.0, -5.0, -10.0, -20.0, -26.0, -26.6, -26.64]
    for b in BREAKS[1:]:
        xs += [math.nextafter(b, 0), b, math.nextafter(b, math.inf)]
    for _ in range(1500):
        xs.append(rng.uniform(0, 4))
    for _ in range(500):
        xs.append(log_uniform(rng, 4, 1e10))
    for _ in range(300):
        xs.append(-rng.uniform(0, 26.6))
    return xs


def erfcx_reference(x):
    x_m = mp.mpf(x)
    with mp.workdps(DIGITS + 20):
        if x > 1e6:
            # The asymptotic series; its terms fall below 1e-110 by the tenth.
            t = 1 / (2 * x_m * x_m)
            total, term = mp.mpf(0), mp.mpf(1)
            for k in range(12):
                total += term
                term *= -(2 * k + 1) * t
            return total / (x_m * mp.sqrt(mp.pi))
        value = mp.erfc(x_m) * mp.exp(x_m * x_m)
        return +value


def erf_inv_points():
    rng = random.Random(20261225)
    ps = [0.0, 1e-300, 1e-100, 1e-20, 1e-8, 1e-3, 0.1, 0.5, 0.8, 0.85, math.nextafter(0.85, 1),
          0.9, 0.99, 0.999999, 1 - 2 ** -30, 1 - 2 ** -52, 1 - 2 ** -53]
    for _ in range(800):
        ps.append(rng.uniform(0, 1))
    for _ in range(300):
        ps.append(1 - log_uniform(rng, 2 ** -53, 0.15))
    for _ in range(100):
        ps.append(log_uniform(rng, 1e-300, 1e-3))
    return ps + [-p for p in ps[1:40]]


def erfc_inv_points():
    rng = random.Random(20261226)
    qs = [5e-324, 1e-323, 1e-320, 2.2250738585072014e-308, 1e-300, 1e-200, 1e-100, 1e-50, 1e-20,
          1e-10, 1e-5, 0.01, 0.1, 0.1499999999999999, 0.15, 0.2, 0.25, 0.5, 0.75, 0.9,
          0.999999, 1 - 2 ** -53, 1.0, 1 + 2 ** -52, 1.000001, 1.5, 1.85, 1.9, 1.99, 2 - 2 ** -52]
    for _ in range(800):
        qs.append(rng.uniform(0, 2))
    for _ in range(600):
        qs.append(log_uniform(rng, 1e-300, 0.15))
    for _ in range(80):
        qs.append(math.ldexp(rng.randrange(1, 2 ** 52), -1074))
    for _ in range(100):
        qs.append(2 - log_uniform(rng, 2 ** -52, 0.15))
    return [q for q in qs if 0 < q < 2]


def erfc_root(q):
    """The `w` with `erfc(w) = q`, from `ln erfc(w) = ln q`."""
    q_m = mp.mpf(q)
    if q == 1:
        return mp.mpf(0)
    with mp.workdps(DIGITS + 30):
        if q > 1:
            return -erfc_root_inner(2 - q_m)
        return erfc_root_inner(q_m)


def erfc_root_inner(q):
    if q > mp.mpf('1e-20'):
        start = mp.erfinv(1 - q)
    else:
        t = -mp.log(q)
        start = mp.sqrt(t - mp.log(mp.sqrt(mp.pi * t)))
    target = mp.log(q)
    return mp.findroot(lambda w: mp.log(mp.erfc(w)) - target, start, tol=mp.mpf(10) ** -(DIGITS + 20))


def write_fixtures():
    mp.mp.dps = DIGITS
    lines = [
        '//! Generated by `scripts/generate_distribution_kernels.py`; do not edit.',
        '//!',
        '//! mpmath references at exact binary64 inputs, about 50 significant',
        '//! digits, stored as `hi + lo`. A density below 10^-340 is stored as zero',
        '//! (it underflows); its logarithm is kept.',
        '',
    ]
    rows = [(a, x) + density_row(gamma_log_density(a, x)) for a, x in gamma_points()]
    lines.append('/// `(a, x, d hi, d lo, ln d hi, ln d lo)`, `d = x^(a-1) e^-x / Gamma(a)`.')
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static GAMMA_DENSITY: [[f64; 6]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    rows = [(a, b, x) + density_row(beta_log_density(a, b, x)) for a, b, x in beta_points()]
    lines.append('/// `(a, b, x, d hi, d lo, ln d hi, ln d lo)`,')
    lines.append('/// `d = x^(a-1) (1 - x)^(b-1) / B(a, b)`.')
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static BETA_DENSITY: [[f64; 7]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    rows = []
    for x in erfcx_points():
        value = erfcx_reference(x)
        rows.append((x,) + ((math.inf, 0.0) if value > mp.mpf(1.7976931348623157e308) else split(value)))
    lines.append('/// `(x, erfcx hi, erfcx lo)`.')
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static ERFCX: [[f64; 3]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    rows = []
    for p in erf_inv_points():
        if p == 0:
            rows.append((p, 0.0, 0.0))
            continue
        q = 1 - mp.mpf(abs(p))
        with mp.workdps(DIGITS + 30):
            w = erfc_root(q) if abs(p) > 0.5 else mp.erfinv(mp.mpf(abs(p)))
        rows.append((p,) + split(math.copysign(1, p) * w))
    lines.append('/// `(p, erf_inv hi, erf_inv lo)`.')
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static ERF_INV: [[f64; 3]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    lines.append('')
    rows = [(q,) + split(erfc_root(q)) for q in erfc_inv_points()]
    lines.append('/// `(q, erfc_inv hi, erfc_inv lo)`.')
    lines.append('#[rustfmt::skip]')
    lines.append(f'pub static ERFC_INV: [[f64; 3]; {len(rows)}] = [')
    lines += ['    [' + ', '.join(literal(v) for v in row) + '],' for row in rows]
    lines.append('];')
    TESTS.write_text('\n'.join(lines) + '\n')
    rustfmt(TESTS)
    print('fixtures written')


if __name__ == '__main__':
    import sys
    write_coefficients()
    if '--coefficients-only' not in sys.argv:
        write_fixtures()

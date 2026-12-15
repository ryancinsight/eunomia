type Pair = (F, F);

// Split the scale when the exponential overflows before its projection.
fn project(r: F, f: F, h: F) -> F {
    if r.is_finite() || r.is_nan() {
        r * f
    } else if f == 0.0 {
        f
    } else {
        ((f * h) * h) * h * h
    }
}
pub(super) fn exp2(x: F, y: F) -> Pair {
    if y == 0.0 {
        return (real_exp2(x), y);
    }
    let (s, c) = sincos(y * LN_2);
    let r = real_exp2(x);
    let h = if r.is_infinite() {
        real_exp2(x * 0.25)
    } else {
        0.0
    };
    (project(r, c, h), project(r, s, h))
}
pub(super) fn exp_m1(x: F, y: F) -> Pair {
    if y == 0.0 {
        return (expm1(x), y);
    }
    let (s, c) = sincos(y);
    let r = exp(x);
    let h = if r.is_infinite() { exp(x * 0.25) } else { 0.0 };
    let re = if c > 0.5 && x.abs() < 0.5 {
        let a = sin(y * 0.5);
        expm1(x) * c - 2.0 * a * a
    } else {
        project(r, c, h) - 1.0
    };
    (re, project(r, s, h))
}
fn log_abs(x: F, y: F) -> F {
    if x.is_nan() || y.is_nan() {
        return ln(hypot(x, y));
    }
    let m = x.abs().max(y.abs());
    if (0.75..=1.25).contains(&m) {
        let n = x.abs().min(y.abs());
        return 0.5 * log1p((m - 1.0) * (m + 1.0) + n * n);
    }
    if m > F::MAX * 0.5 {
        ln(hypot(x * 0.5, y * 0.5)) + LN_2
    } else if m > 0.0 && m < F::MIN_POSITIVE {
        ln(hypot(x * F::MAX, y * F::MAX)) - ln(F::MAX)
    } else {
        ln(hypot(x, y))
    }
}
pub(super) fn ln_1p(x: F, y: F) -> Pair {
    if y == 0.0 && x >= -1.0 {
        return (log1p(x), y);
    }
    let a = 1.0 + x;
    let r = if x.abs() < 2.5 && y.abs() < 1.5 && a.abs().max(y.abs()) > 0.5 {
        0.5 * log1p(x * (2.0 + x) + y * y)
    } else {
        log_abs(a, y)
    };
    (r, atan2(y, a))
}
pub(super) fn log2(x: F, y: F) -> Pair {
    (log_abs(x, y) / LN_2, atan2(y, x) / LN_2)
}
pub(super) fn log10(x: F, y: F) -> Pair {
    (log_abs(x, y) / LN_10, atan2(y, x) / LN_10)
}
pub(super) fn tan(x: F, y: F) -> Pair {
    if y == 0.0 {
        return (libm_tan(x), y);
    }
    if x == 0.0 {
        return (x, real_tanh(y));
    }
    if y.abs() > 4.0 {
        if !x.is_finite() && y.is_infinite() {
            return (F::copysign(0.0, x), F::copysign(1.0, y));
        }
        let (s, c) = sincos(x);
        let t = exp(-2.0 * y.abs());
        let d = (1.0 - t) * (1.0 - t) + 4.0 * t * c * c;
        return (4.0 * s * c * t / d, ((1.0 - t * t) / d).copysign(y));
    }
    let z = Complex::new(-y, x).tanh();
    (z.im, -z.re)
}
pub(super) fn sinh(x: F, y: F) -> Pair {
    if !y.is_finite() && (x == 0.0 || x.is_infinite()) {
        return (if x == 0.0 { x } else { x.abs() }, F::NAN);
    }
    if y == 0.0 && !x.is_finite() {
        return (x, y);
    }
    let z = Complex::new(-y, x).sin();
    (z.im, -z.re)
}
pub(super) fn cosh(x: F, y: F) -> Pair {
    if !y.is_finite() && x == 0.0 {
        return (F::NAN, 0.0);
    }
    if !y.is_finite() && x.is_infinite() {
        return (F::INFINITY, F::NAN);
    }
    if y == 0.0 && !x.is_finite() {
        return (x.abs(), if x.is_sign_negative() { -y } else { y });
    }
    let z = Complex::new(-y, x).cos();
    (z.re, z.im)
}
// Elliptic coordinates: A=(|z+1|+|z-1|)/2, cos(theta)=x/A.
// Rationalize each distance minus its axial part. Keep y outside
// the square root near the real axis, where y*y can underflow.
#[inline]
fn ellipse(x: F, y: F) -> (F, F, F) {
    let u = x.abs();
    let v = y.abs();
    if x == 0.0 {
        return (real_asinh(v), x, FRAC_PI_2);
    }
    if u.max(v) > sqrt(F::MAX) * 0.25 {
        return (log_abs(u, v) + LN_2, atan2(x, v), atan2(v, x));
    }
    if x.is_nan() || y.is_nan() {
        return (F::NAN, F::NAN, F::NAN);
    }
    let p = hypot(u + 1.0, v);
    let q = hypot(u - 1.0, v);
    let a = p * 0.5 + q * 0.5;
    let d = if v == 0.0 {
        0.0
    } else {
        v / (p + (u + 1.0)) + v / (q + (u - 1.0).abs())
    };
    let b = sqrt(v) * sqrt(d * 0.5);
    let height = if u <= 1.0 {
        b * sqrt(a + 1.0)
    } else {
        sqrt((u - 1.0) + b * b) * sqrt(a + 1.0)
    };
    let width = if u >= 1.0 {
        b * sqrt(a + u)
    } else {
        sqrt((1.0 - u) + b * b) * sqrt(a + u)
    };
    (real_asinh(height), atan2(x, width), atan2(width, x))
}
pub(super) fn asin(x: F, y: F) -> Pair {
    let (r, t, _) = ellipse(x, y);
    (t, r.copysign(y))
}
pub(super) fn acos(x: F, y: F) -> Pair {
    let (r, _, t) = ellipse(x, y);
    (t, -r.copysign(y))
}
pub(super) fn acosh(x: F, y: F) -> Pair {
    let (r, _, t) = ellipse(x, y);
    (r, t.copysign(y))
}
pub(super) fn asinh(x: F, y: F) -> Pair {
    let (a, b) = asin(-y, x);
    (b, -a)
}
pub(super) fn atanh(x: F, y: F) -> Pair {
    let u = x.abs();
    let v = y.abs();
    if u.is_infinite() || v.is_infinite() {
        return (
            F::copysign(0.0, x),
            if y.is_nan() { y } else { FRAC_PI_2.copysign(y) },
        );
    }
    if x == 0.0 && y.is_nan() {
        return (x, y);
    }
    if x.is_nan() || y.is_nan() {
        return (F::NAN, F::NAN);
    }
    let r = hypot(1.0 - u, v);
    let re = if u.max(v) > sqrt(F::MAX) * 0.25 {
        let m = u.max(v);
        let a = u / m;
        let b = v / m;
        return (
            ((a / (a * a + b * b)) / m).copysign(x),
            FRAC_PI_2.copysign(y),
        );
    } else if r < sqrt(F::MIN_POSITIVE) * 4.0 {
        0.5 * (log_abs(1.0 + u, v) - log_abs(1.0 - u, v))
    } else {
        0.25 * log1p((4.0 * u / r) / r)
    };
    let im = 0.5 * atan2(2.0 * y, (1.0 - u) * (1.0 + u) - v * v);
    (re.copysign(x), im)
}
pub(super) fn atan(x: F, y: F) -> Pair {
    let (a, b) = atanh(-y, x);
    (b, -a)
}

//! Regularized incomplete gamma and beta functions, `ln B(a, b)` and the
//! inverses, the gamma and beta densities, `erfcx` and the inverse error
//! functions, evaluated natively in `f64`.
//!
//! The algorithms, their regions, measured accuracy and iteration bounds are
//! described in `docs/design/incomplete-gamma-beta.md` and
//! `docs/design/distribution-kernels.md`. Every entry point here
//! is the `f64` evaluation behind the `FloatElement` methods of the same name;
//! other formats widen exactly to `f64`, evaluate here and round once.

mod coefficients;
mod density;
mod dw;
mod erf;
mod erf_coefficients;
mod gamma_aux;
mod incbeta;
mod incgamma;
mod inverse;
#[cfg(test)]
mod tests;

pub(crate) use dw::two_prod;

// Shared exponent-carried evaluation for the finite, positive-scale tail.
#[inline]
pub(crate) fn positive_scaled_exp_tail(scale: f64, exponent: f64) -> f64 {
    dw::exp_scaled(dw::Dw::exact(exponent), dw::Dw::exact(scale), 0)
}

/// `P(a, x)`.
pub(crate) fn gamma_p(a: f64, x: f64) -> f64 {
    incgamma::gamma_pq(a, x).0
}

/// `Q(a, x)`.
pub(crate) fn gamma_q(a: f64, x: f64) -> f64 {
    incgamma::gamma_pq(a, x).1
}

/// `ln B(a, b)`.
pub(crate) fn ln_beta(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() || a <= 0.0 || b <= 0.0 {
        return f64::NAN;
    }
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::NEG_INFINITY;
    }
    gamma_aux::ln_beta(a, b)
}

/// `I_x(a, b)`.
pub(crate) fn ibeta(a: f64, b: f64, x: f64) -> f64 {
    incbeta::ibeta_pair(a, b, x).0
}

/// `1 - I_x(a, b)`.
pub(crate) fn ibetac(a: f64, b: f64, x: f64) -> f64 {
    incbeta::ibeta_pair(a, b, x).1
}

/// `x` with `P(a, x) = p`.
pub(crate) fn gamma_p_inv(a: f64, p: f64) -> f64 {
    if a.is_nan() || p.is_nan() || a <= 0.0 || a == f64::INFINITY || !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return 0.0;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }
    inverse::gamma_inverse(a, p, 0.5 + (0.5 - p)).0
}

/// `x` with `Q(a, x) = q`.
pub(crate) fn gamma_q_inv(a: f64, q: f64) -> f64 {
    if a.is_nan() || q.is_nan() || a <= 0.0 || a == f64::INFINITY || !(0.0..=1.0).contains(&q) {
        return f64::NAN;
    }
    if q == 1.0 {
        return 0.0;
    }
    if q == 0.0 {
        return f64::INFINITY;
    }
    inverse::gamma_inverse(a, 0.5 + (0.5 - q), q).0
}

fn beta_parameters_valid(a: f64, b: f64, t: f64) -> bool {
    !(a.is_nan() || b.is_nan() || t.is_nan())
        && a > 0.0
        && b > 0.0
        && a.is_finite()
        && b.is_finite()
        && (0.0..=1.0).contains(&t)
}

/// `x` with `I_x(a, b) = p`.
pub(crate) fn ibeta_inv(a: f64, b: f64, p: f64) -> f64 {
    if !beta_parameters_valid(a, b, p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return 0.0;
    }
    if p == 1.0 {
        return 1.0;
    }
    inverse::beta_inverse(a, b, p, 0.5 + (0.5 - p)).0
}

/// `x` with `1 - I_x(a, b) = q`.
pub(crate) fn ibetac_inv(a: f64, b: f64, q: f64) -> f64 {
    if !beta_parameters_valid(a, b, q) {
        return f64::NAN;
    }
    if q == 0.0 {
        return 1.0;
    }
    if q == 1.0 {
        return 0.0;
    }
    inverse::beta_inverse(a, b, 0.5 + (0.5 - q), q).0
}

/// `d/dx P(a, x) = x^(a-1) e^-x / Gamma(a)`.
pub(crate) fn gamma_p_derivative(a: f64, x: f64) -> f64 {
    density::gamma_density(a, x)
}

/// `ln d/dx P(a, x)`.
pub(crate) fn ln_gamma_p_derivative(a: f64, x: f64) -> f64 {
    density::ln_gamma_density(a, x)
}

/// `d/dx I_x(a, b) = x^(a-1) (1 - x)^(b-1) / B(a, b)`.
pub(crate) fn ibeta_derivative(a: f64, b: f64, x: f64) -> f64 {
    density::beta_density(a, b, x)
}

/// `ln d/dx I_x(a, b)`.
pub(crate) fn ln_ibeta_derivative(a: f64, b: f64, x: f64) -> f64 {
    density::ln_beta_density(a, b, x)
}

/// `e^(x^2) erfc(x)`.
pub(crate) fn erfcx(x: f64) -> f64 {
    erf::erfcx(x)
}

/// `erf^-1(p)`.
pub(crate) fn erf_inv(p: f64) -> f64 {
    erf::erf_inv(p)
}

/// `erfc^-1(q)`.
pub(crate) fn erfc_inv(q: f64) -> f64 {
    erf::erfc_inv(q)
}

//! The logarithm of a complex magnitude, with a small relative error everywhere.
//!
//! `ln|z|` vanishes on the unit circle. A formula that rounds `x² + y²` before it takes
//! the logarithm keeps only an absolute error of about `ε` there. Here `x² + y² - 1` is
//! summed from exact products first.

use crate::ops::two_sum;
use crate::traits::special::two_prod;

/// Below `2^-500` or from `2^510` upward the squares lose digits or overflow.
const SMALL: f64 = f64::from_bits((1023 - 500) << 52);
const LARGE: f64 = f64::from_bits((1023 + 510) << 52);
/// Scales that bring such a magnitude into range, `2^600` and `2^-600`.
const UP: f64 = f64::from_bits((1023 + 600) << 52);
const DOWN: f64 = f64::from_bits((1023 - 600) << 52);
/// `600 ln 2`.
const SHIFT: f64 = 600.0 * core::f64::consts::LN_2;

/// `linear + x² + y²`, rounded about once however much the terms cancel. The magnitudes
/// of the factors must be below about `2^510`.
#[inline]
fn sum_of_squares(linear: f64, x: f64, y: f64) -> f64 {
    let (xx, xx_low) = two_prod(x, x);
    let (yy, yy_low) = two_prod(y, y);
    let (sum, first) = two_sum(linear, xx);
    let (sum, second) = two_sum(sum, yy);
    let (low, a) = two_sum(xx_low, yy_low);
    let (error, b) = two_sum(first, second);
    let (error, c) = two_sum(error, low);
    let (sum, d) = two_sum(sum, error);
    sum + (d + (a + b + c))
}

/// `ln|x + iy|`.
#[inline]
pub(super) fn log_magnitude(x: f64, y: f64) -> f64 {
    if !(x.is_finite() && y.is_finite()) {
        return libm::log(libm::hypot(x, y));
    }
    let (x, y) = (x.abs(), y.abs());
    let (large, small) = if x > y { (x, y) } else { (y, x) };
    if small == 0.0 {
        return libm::log(large);
    }
    let (scale, shift) = if large < SMALL {
        (UP, -SHIFT)
    } else if large >= LARGE {
        (DOWN, SHIFT)
    } else {
        (1.0, 0.0)
    };
    let (large, small) = (large * scale, small * scale);
    let square = large * large + small * small;
    let log = if (0.5..=2.0).contains(&square) {
        0.5 * libm::log1p(sum_of_squares(-1.0, large, small))
    } else {
        0.5 * libm::log(square)
    };
    log + shift
}

/// `ln|1 + x + iy|`.
#[inline]
pub(super) fn log_magnitude_1p(x: f64, y: f64) -> f64 {
    // `|1 + z|² - 1`. A value outside the range, or NaN, leaves the unit circle.
    let excess = x * (2.0 + x) + y * y;
    if (-0.5..=1.0).contains(&excess) {
        0.5 * libm::log1p(sum_of_squares(2.0 * x, x, y))
    } else {
        log_magnitude(1.0 + x, y)
    }
}

//! Binary64 cylindrical Bessel functions. Bound the local expansion
//! argument by 1/2. The integer-order integral representation bounds
//! every derivative by one, so truncation is at most 0.5^15 / 15!.
//! Keep `libm`'s reduction for large arguments and near cancellation.
use super::j_panels::{J0, J1};

#[inline]
fn evaluate<const ODD: bool>(x: f64) -> f64 {
    let ax = x.abs();
    if (2.0..32.0).contains(&ax) {
        let bin = ax as usize;
        let a = if ODD { &J1[bin - 2] } else { &J0[bin - 2] };
        let t = ax - (bin as f64 + 0.5);
        let u = t * t;
        let mut even = a[14];
        let mut odd = a[13];
        for k in (0..6).rev() {
            even = even * u + a[2 * k + 2];
            odd = odd * u + a[2 * k + 1];
        }
        let result = a[0] + t * (odd + t * even);
        if result.abs() >= 0.015_625 {
            return if ODD && x < 0.0 { -result } else { result };
        }
    }
    if ODD {
        libm::j1(x)
    } else {
        libm::j0(x)
    }
}

/// Binary64 J₀ for scalar kernels. Uses degree-14 local expansions on
/// 2 ≤ |x| < 32 away from zeros and `libm` elsewhere. For bitwise
/// `libm` compatibility use [`crate::RealField::bessel_j0`].
#[must_use]
#[inline]
pub fn cylindrical_j0(x: f64) -> f64 {
    evaluate::<false>(x)
}

/// Binary64 J₁ with the same local approximation as [`cylindrical_j0`].
/// Use [`crate::RealField::bessel_j1`] for bitwise `libm` compatibility.
#[must_use]
#[inline]
pub fn cylindrical_j1(x: f64) -> f64 {
    evaluate::<true>(x)
}

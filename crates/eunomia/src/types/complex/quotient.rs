use super::Complex;
use crate::traits::FloatElement;
use core::ops::Neg;

impl<T: FloatElement + Neg<Output = T>> Complex<T> {
    /// Divide floating-point complex values without overflowing or underflowing
    /// the intermediate squares and cross products.
    ///
    /// The significands retain their component precision. Final results can
    /// still overflow or underflow, and cancellation is not compensated. A
    /// zero divisor or any nonfinite operand follows the generic division
    /// operator. This does not change the behavior of that operator.
    #[must_use]
    pub fn div_scaled(self, rhs: Self) -> Self {
        if !self.re.is_finite()
            || !self.im.is_finite()
            || !rhs.re.is_finite()
            || !rhs.im.is_finite()
            || (rhs.re == T::ZERO && rhs.im == T::ZERO)
        {
            return self / rhs;
        }
        let a = decompose(self.re);
        let b = decompose(self.im);
        let c = decompose(rhs.re);
        let d = decompose(rhs.im);
        let (den, den_exp) = product_sum(c, c, d, d);
        let (re, re_exp) = product_sum(a, c, b, d);
        let (im, im_exp) = product_sum(b, c, (-a.0, a.1), d);
        Self::new(
            (re / den).scale_binary(re_exp - den_exp),
            (im / den).scale_binary(im_exp - den_exp),
        )
    }
}

fn decompose<T: FloatElement>(value: T) -> (T, i32) {
    let exp = value.binary_exponent().unwrap_or(0);
    (value.scale_binary(-exp), exp)
}

fn product_sum<T: FloatElement>(a: (T, i32), b: (T, i32), c: (T, i32), d: (T, i32)) -> (T, i32) {
    let x = a.0 * b.0;
    let y = c.0 * d.0;
    let ex = a.1 + b.1;
    let ey = c.1 + d.1;
    if x == T::ZERO {
        return if y == T::ZERO { (x + y, 0) } else { (y, ey) };
    }
    if y == T::ZERO {
        return (x, ex);
    }
    let exp = ex.max(ey);
    (x.scale_binary(ex - exp) + y.scale_binary(ey - exp), exp)
}

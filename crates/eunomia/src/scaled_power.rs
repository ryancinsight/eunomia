//! Range-aware binary64 scalar power evaluation.

use crate::FloatElement;

const UNIT: [f64; 2] = [1.0; 2];

/// Evaluate `a * (n / d)^y` without prematurely narrowing the ratio or power.
///
/// The scale and exponent must be finite; numerator and denominator must be
/// positive finite values. Invalid arguments return NaN. Signed zero is
/// retained. See [`scaled_power_ratio`] for the rounding contract.
#[inline]
pub fn scaled_power_ratio_unit(a: f64, n: f64, d: f64, y: f64) -> f64 {
    let q = n / d;
    if ordinary_unit_ratio(a, n, q, y) {
        return a * pow(q, y);
    }
    unit_fallback(a, n, d, y)
}

/// Evaluate the same expression as [`scaled_power_ratio_unit`], returning
/// `None` for invalid arguments or overflow and `Some` for finite results,
/// including signed zero and gradual underflow.
#[inline]
pub fn checked_scaled_power_ratio_unit(a: f64, n: f64, d: f64, y: f64) -> Option<f64> {
    let q = n / d;
    if ordinary_unit_ratio(a, n, q, y) {
        return Some(a * pow(q, y));
    }
    let result = unit_fallback(a, n, d, y);
    result.is_finite().then_some(result)
}

#[cold]
#[inline(never)]
fn unit_fallback(a: f64, n: f64, d: f64, y: f64) -> f64 {
    scaled_power_ratio(a, UNIT, [n, 1.0], [d, 1.0], y)
}

#[inline]
fn ordinary_unit_ratio(a: f64, n: f64, q: f64, y: f64) -> bool {
    // The scale and positive ratio must lie in [2^-63, 2^65).
    // With |y| <= 7 the power and scaled result stay well inside the
    // normal range. A finite positive normal quotient also proves that
    // both original operands are finite, nonzero and of the same sign.
    // Checking the numerator sign therefore excludes two negatives.
    const LOWER: u64 = 960 << 52;
    const WIDTH: u64 = 1 << 59;
    const SIGN: u64 = 1 << 63;
    // Fold the numerator sign into the scale's interval check. A set
    // sign bit cannot enter the accepted interval after subtracting LOWER.
    let scale = ((a.to_bits() & !SIGN) | (n.to_bits() & SIGN)).wrapping_sub(LOWER);
    let ratio = q.to_bits().wrapping_sub(LOWER);
    // Positive binary64 encodings are monotone, including infinity and
    // NaN. The subtraction sets the sign bit exactly when |y| > 7
    // or y is NaN. Combine all rejection bits in one integer comparison.
    let exponent_excess = 7.0_f64.to_bits().wrapping_sub(y.to_bits() & !SIGN);
    (scale | ratio | (exponent_excess & SIGN)) < WIDTH
}

/// Evaluate `a * scale[0] * scale[1] * ((num[0]*num[1])/(den[0]*den[1]))^y`.
///
/// Requires finite a and y, and strictly positive finite factors in scale,
/// num and den. Invalid arguments return NaN. Signed zero is retained.
/// Overflow and gradual underflow apply to the final result. Exceptional
/// integral exponents -1, 0 and 1 use exact dyadic rational rounding;
/// other exponents use a compensated approximation, not a universal
/// correctly rounded transcendental contract. Ordinary results retain
/// native arithmetic ordering.
#[inline]
pub fn scaled_power_ratio(a: f64, scale: [f64; 2], num: [f64; 2], den: [f64; 2], y: f64) -> f64 {
    if y.abs() <= 8.0 && a.is_normal() {
        let c1 = a * scale[0];
        let c = c1 * scale[1];
        let n = num[0] * num[1];
        let d = den[0] * den[1];
        if c1.is_normal()
            && c.is_normal()
            && n.is_normal()
            && d.is_normal()
            && scale[0] > 0.0
            && scale[1] > 0.0
            && num[0] > 0.0
            && num[1] > 0.0
            && den[0] > 0.0
            && den[1] > 0.0
        {
            let q = n / d;
            if q.is_normal() {
                let p = pow(q, y);
                if p.is_normal() {
                    let r = c * p;
                    if r.abs() >= 2.0 * f64::MIN_POSITIVE && r.abs() <= f64::MAX * 0.5 {
                        return r;
                    }
                }
            }
        }
    }
    carried(a, scale, num, den, y)
}

#[inline]
fn pow(x: f64, y: f64) -> f64 {
    #[cfg(feature = "std")]
    {
        x.powf(y)
    }
    #[cfg(not(feature = "std"))]
    {
        libm::pow(x, y)
    }
}
#[inline]
fn fma(a: f64, b: f64, c: f64) -> f64 {
    #[cfg(feature = "std")]
    {
        a.mul_add(b, c)
    }
    #[cfg(not(feature = "std"))]
    {
        libm::fma(a, b, c)
    }
}
#[inline]
fn exp2(x: f64) -> f64 {
    #[cfg(feature = "std")]
    {
        x.exp2()
    }
    #[cfg(not(feature = "std"))]
    {
        libm::exp2(x)
    }
}
#[inline]
fn floor(x: f64) -> f64 {
    #[cfg(feature = "std")]
    {
        x.floor()
    }
    #[cfg(not(feature = "std"))]
    {
        libm::floor(x)
    }
}
#[inline]
fn scale(x: f64, e: i32) -> f64 {
    FloatElement::scale_binary(x, e)
}

#[derive(Clone, Copy)]
struct Pair {
    hi: f64,
    lo: f64,
    e: i32,
}
impl Pair {
    fn split(x: f64) -> Self {
        let e = FloatElement::binary_exponent(x).expect("positive finite factor");
        Self {
            hi: scale(x, -e),
            lo: 0.0,
            e,
        }
    }
    fn product(a: f64, b: f64) -> Self {
        let x = Self::split(a);
        let y = Self::split(b);
        let hi = x.hi * y.hi;
        let lo = fma(x.hi, y.hi, -hi);
        Self {
            hi,
            lo,
            e: x.e + y.e,
        }
        .normalized()
    }
    fn normalized(mut self) -> Self {
        if self.hi >= 2.0 {
            self.hi *= 0.5;
            self.lo *= 0.5;
            self.e += 1;
        }
        self
    }
    fn times(self, b: f64) -> Self {
        self.times_pair(Self::split(b))
    }
    fn times_pair(self, x: Self) -> Self {
        let v = Dd {
            h: self.hi,
            l: self.lo,
        }
        .mul(Dd { h: x.hi, l: x.lo });
        Self {
            hi: v.h,
            lo: v.l,
            e: self.e + x.e,
        }
        .normalized()
    }
}

#[derive(Clone, Copy)]
struct Dd {
    h: f64,
    l: f64,
}
impl Dd {
    fn new(h: f64, l: f64) -> Self {
        let s = h + l;
        let v = s - h;
        Self {
            h: s,
            l: (h - (s - v)) + (l - v),
        }
    }
    fn from(h: f64) -> Self {
        Self { h, l: 0.0 }
    }
    fn add(self, b: Self) -> Self {
        let s = Self::new(self.h, b.h);
        Self::new(s.h, s.l + self.l + b.l)
    }
    fn neg(self) -> Self {
        Self {
            h: -self.h,
            l: -self.l,
        }
    }
    fn mul(self, b: Self) -> Self {
        let h = self.h * b.h;
        Self::new(h, fma(self.h, b.h, -h) + self.h * b.l + self.l * b.h)
    }
    fn div(self, b: Self) -> Self {
        let q = self.h / b.h;
        let r = self.add(Self::from(q).mul(b).neg());
        Self::new(q, (r.h + r.l) / b.h)
    }
}
fn log_ratio(n: Pair, d: Pair) -> Dd {
    let a = Dd { h: n.hi, l: n.lo };
    let b = Dd { h: d.hi, l: d.lo };
    let z = a.add(b.neg()).div(a.add(b));
    if z.h == 0.0 {
        return z;
    }
    let z2 = z.mul(z);
    let mut v = z;
    let mut sum = z;
    for k in (3..=41).step_by(2) {
        v = v.mul(z2);
        sum = sum.add(v.div(Dd::from(f64::from(k))));
    }
    sum.mul(Dd {
        h: 2.0 * core::f64::consts::LOG2_E,
        l: 4.071_054_748_186_206_6e-17,
    })
}

// Logarithm of a ratio of normalized exponent-carrying products. Reduce
// the significand ratio before applying the compensated series.
fn carried_log_ratio(mut n: Pair, d: Pair) -> Dd {
    let mut e = n.e - d.e;
    if n.hi < d.hi * core::f64::consts::FRAC_1_SQRT_2 {
        n.hi *= 2.0;
        n.lo *= 2.0;
        e -= 1;
    } else if n.hi > d.hi * core::f64::consts::SQRT_2 {
        n.hi *= 0.5;
        n.lo *= 0.5;
        e += 1;
    }
    Dd::from(f64::from(e)).add(log_ratio(n, d))
}

// Fixed stack integer arithmetic; each caller selects its proven capacity.
#[derive(Clone, Copy)]
struct Limbs<const N: usize>([u64; N]);
impl<const N: usize> Limbs<N> {
    fn one() -> Self {
        let mut limbs = [0; N];
        limbs[0] = 1;
        Self(limbs)
    }
    fn multiply(&mut self, factor: u64) {
        let mut carry = 0_u128;
        for limb in &mut self.0 {
            let p = u128::from(*limb) * u128::from(factor) + carry;
            *limb = p as u64;
            carry = p >> 64;
        }
        debug_assert_eq!(carry, 0);
    }
    fn bits(self) -> i32 {
        for (i, &limb) in self.0.iter().enumerate().rev() {
            if limb != 0 {
                return (i as i32) * 64 + 64 - limb.leading_zeros() as i32;
            }
        }
        0
    }
    fn shifted(self, shift: i32) -> Self {
        debug_assert!(shift >= 0 && self.bits() + shift <= (N * 64) as i32);
        let words = shift as usize / 64;
        let bits = shift as u32 % 64;
        let mut out = Self([0; N]);
        for (i, &limb) in self.0.iter().enumerate() {
            if limb == 0 {
                continue;
            }
            out.0[i + words] |= limb << bits;
            if bits != 0 && limb >> (64 - bits) != 0 {
                out.0[i + words + 1] |= limb >> (64 - bits);
            }
        }
        out
    }
    fn cmp(self, other: Self) -> core::cmp::Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }
    fn add(&mut self, other: Self) {
        let mut carry = false;
        for (a, b) in self.0.iter_mut().zip(other.0) {
            let (v, c1) = a.overflowing_add(b);
            let (v, c2) = v.overflowing_add(u64::from(carry));
            *a = v;
            carry = c1 || c2;
        }
        debug_assert!(!carry);
    }
    fn subtract(&mut self, other: Self) {
        let mut borrow = false;
        for (a, b) in self.0.iter_mut().zip(other.0) {
            let (v, b1) = a.overflowing_sub(b);
            let (v, b2) = v.overflowing_sub(u64::from(borrow));
            *a = v;
            borrow = b1 || b2;
        }
        debug_assert!(!borrow);
    }
}
fn significand(x: f64) -> (u64, i32) {
    let bits = x.to_bits();
    let e = ((bits >> 52) & 2047) as i32;
    let m = bits & ((1_u64 << 52) - 1);
    if e == 0 {
        (m, -1074)
    } else {
        (m | (1_u64 << 52), e - 1075)
    }
}
fn exact_linear(a: f64, factors: [f64; 2], num: [f64; 2], den: [f64; 2], y: f64) -> f64 {
    // Five 53-bit factors; rounding alignment needs at most 267 bits.
    let mut n = Limbs::<5>::one();
    let mut d = Limbs::<5>::one();
    let mut e = 0;
    for x in [a.abs(), factors[0], factors[1]] {
        let (m, k) = significand(x);
        n.multiply(m);
        e += k;
    }
    if y != 0.0 {
        let (num, den) = if y < 0.0 { (den, num) } else { (num, den) };
        for x in num {
            let (m, k) = significand(x);
            n.multiply(m);
            e += k;
        }
        for x in den {
            let (m, k) = significand(x);
            d.multiply(m);
            e -= k;
        }
    }
    round_rational(n, d, e).copysign(a)
}

// Round the positive integer ratio n/d times 2^e, with one final
// ties-to-even decision. Both integers must be nonzero.
fn round_rational<const N: usize>(mut n: Limbs<N>, mut d: Limbs<N>, e: i32) -> f64 {
    use core::cmp::Ordering;
    let mut k = n.bits() - d.bits();
    let cmp = if k >= 0 {
        n.cmp(d.shifted(k))
    } else {
        n.shifted(-k).cmp(d)
    };
    if cmp == Ordering::Less {
        k -= 1;
    }
    let top = e + k;
    if top > 1023 {
        return f64::INFINITY;
    }
    if top < -1075 {
        return 0.0;
    }
    let quantum = (top - 52).max(-1074);
    let shift = e - quantum;
    if shift >= 0 {
        n = n.shifted(shift);
    } else {
        d = d.shifted(-shift);
    }
    let mut q = 0_u64;
    for bit in (0..=(n.bits() - d.bits())).rev() {
        let part = d.shifted(bit);
        if n.cmp(part) != Ordering::Less {
            n.subtract(part);
            q |= 1_u64 << bit;
        }
    }
    let cmp = n.shifted(1).cmp(d);
    if cmp == Ordering::Greater || (cmp == Ordering::Equal && q & 1 != 0) {
        q += 1;
    }
    scale(q as f64, quantum)
}

/// Evaluate `a * product(b) / (product(b) + product(c))`.
///
/// All inputs must be finite. The scale `a`, both `b` factors, and the
/// first two `c` factors must be strictly positive. The last `c` factor
/// may be signed or zero. Returns `None` for invalid arguments, a
/// nonpositive denominator, or final overflow. A positive result that
/// underflows is returned as `Some(0.0)`.
///
/// The ordinary path uses normal arithmetic away from cancellation and
/// range boundaries. The exceptional path exactly rounds the rational
/// expression over the supplied binary64 factors, not the real numbers
/// they may approximate. No intermediate product is narrowed there.
#[inline]
pub fn positive_product_ratio(a: f64, b: [f64; 2], c: [f64; 3]) -> Option<f64> {
    if !a.is_finite()
        || a <= 0.0
        || !b
            .into_iter()
            .chain([c[0], c[1]])
            .all(|v| v.is_finite() && v > 0.0)
        || !c[2].is_finite()
    {
        return None;
    }
    if c[2] == 0.0 {
        return Some(a);
    }
    let left = b[0] * b[1];
    let right_pair = c[0] * c[1];
    let right = right_pair * c[2];
    let denominator = left + right;
    let numerator = a * left;
    if left.is_normal()
        && right_pair.is_normal()
        && right.is_normal()
        && denominator.is_normal()
        && denominator >= 0.5 * left
        && numerator.is_normal()
    {
        let result = numerator / denominator;
        if (2.0 * f64::MIN_POSITIVE..=f64::MAX * 0.5).contains(&result) {
            return Some(result);
        }
    }
    exact_product_ratio(a, b, c)
}

#[cold]
#[inline(never)]
fn exact_product_ratio(a: f64, b: [f64; 2], c: [f64; 3]) -> Option<f64> {
    use core::cmp::Ordering;
    // A two-factor product has exponent >= -2148 and magnitude < 2^2048;
    // a three-factor product has exponent >= -3222 and magnitude < 2^3072.
    // Aligning their integer significands therefore needs at most 5271
    // bits including the sum carry. Quotient rounding needs at most 54
    // additional bits. 88 limbs (5632 bits) cover both bounds.
    const N: usize = 88;
    fn product<const N: usize>(factors: &[f64]) -> (Limbs<N>, i32) {
        let mut p = Limbs::<N>::one();
        let mut e = 0;
        for &factor in factors {
            let (m, k) = significand(factor.abs());
            p.multiply(m);
            e += k;
        }
        (p, e)
    }
    let (left, le) = product::<N>(&b);
    let (right, re) = product::<N>(&c);
    let (numerator, ne) = product::<N>(&[a, b[0], b[1]]);
    let de = le.min(re);
    let mut denominator = left.shifted(le - de);
    let right = right.shifted(re - de);
    if c[2].is_sign_negative() {
        if denominator.cmp(right) != Ordering::Greater {
            return None;
        }
        denominator.subtract(right);
    } else {
        denominator.add(right);
    }
    let result = round_rational(numerator, denominator, ne - de);
    result.is_finite().then_some(result)
}

/// Evaluate `a * product(b) / (product(b) + product(c) * (power[0]/power[1])^y)`.
///
/// The input contract is that of [`positive_product_ratio`], with two
/// additional positive finite power operands and a finite exponent.
/// The exceptional path carries the power's exponent into the denominator
/// without narrowing it to binary64. For equal power operands or zero
/// exponent it uses the rational product-sum kernel directly.
/// Returns `None` on invalid input, nonpositive or unresolved near-zero
/// denominator, or final overflow. A positive result rounding to zero
/// returns `Some(0.0)`. Fractional powers are compensated approximations,
/// not universally correctly rounded real expressions. A cancellation
/// closer than 2^-90 of the aligned terms is conservatively unresolved.
///
/// # Rounding
/// The supplied constants and signed correction factor are binary64 values;
/// their physical or transcendental approximation errors are not removed.
#[inline]
pub fn positive_power_sum_ratio(
    a: f64,
    b: [f64; 2],
    c: [f64; 3],
    power: [f64; 2],
    y: f64,
) -> Option<f64> {
    if !a.is_finite()
        || a <= 0.0
        || !b
            .into_iter()
            .chain([c[0], c[1]])
            .chain(power)
            .all(|v| v.is_finite() && v > 0.0)
        || !c[2].is_finite()
        || !y.is_finite()
    {
        return None;
    }
    if c[2] == 0.0 {
        return Some(a);
    }
    if power[0] == power[1] || y == 0.0 {
        return positive_product_ratio(a, b, c);
    }
    if let Some(value) = ordinary_power_sum_ratio(a, b, c, power, y) {
        return Some(value);
    }
    let left = Pair::product(b[0], b[1]);
    let right = Pair::product(c[0], c[1]).times(c[2].abs());
    carried_power_sum_pairs(a, left, right, c[2].is_sign_negative(), power, y)
}

#[inline]
fn ordinary_power_sum_ratio(
    a: f64,
    b: [f64; 2],
    c: [f64; 3],
    power: [f64; 2],
    y: f64,
) -> Option<f64> {
    // Preserve the inexpensive ordinary evaluation only with every
    // intermediate normal and the denominator far from cancellation.
    // The first two correction factors may be materialized only here.
    let q = power[0] / power[1];
    if ordinary_unit_ratio(c[1], power[0], q, y) {
        let loss = c[1] * pow(q, y);
        let left = b[0] * b[1];
        let right_pair = c[0] * loss;
        let right = right_pair * c[2];
        let den = left + right;
        let num = a * left;
        if loss.is_normal()
            && left.is_normal()
            && right_pair.is_normal()
            && right.is_normal()
            && den.is_normal()
            && den >= 0.5 * left
            && num.is_normal()
        {
            let value = num / den;
            if (2.0 * f64::MIN_POSITIVE..=f64::MAX * 0.5).contains(&value) {
                return Some(value);
            }
        }
    }
    None
}

#[cold]
#[inline(never)]
fn carried_power_sum_pairs(
    a: f64,
    left: Pair,
    right: Pair,
    negative: bool,
    power: [f64; 2],
    y: f64,
) -> Option<f64> {
    let lr = carried_log_ratio(Pair::split(power[0]), Pair::split(power[1]));
    // The finite input factors can shift the correction-to-left ratio
    // by fewer than 6300 binades, and a by at most 1074. Beyond 8192
    // the result is unambiguously the scale, zero, or nonpositive.
    if lr.h != 0.0 && y.abs() > 8192.0 / lr.h.abs() {
        if y.is_sign_negative() != lr.h.is_sign_negative() {
            return Some(a);
        }
        return if negative { None } else { Some(0.0) };
    }
    let t = lr.mul(Dd::from(y));
    let k = floor(t.h);
    let r = t.add(Dd::from(-k));
    let v = exp2_compensated(r);
    let m = Dd {
        h: right.hi,
        l: right.lo,
    }
    .mul(v);
    let right = Pair {
        hi: m.h,
        lo: m.l,
        e: right.e + k as i32,
    }
    .normalized();

    // Align only the significant components. Discarding a term more
    // than 110 binades smaller is below double-double precision.
    let e = left.e.max(right.e);
    let align = |p: Pair| {
        if p.e - e < -110 {
            Dd::from(0.0)
        } else {
            Dd {
                h: scale(p.hi, p.e - e),
                l: scale(p.lo, p.e - e),
            }
        }
    };
    let lhs = align(left);
    let rhs = align(right);
    let den = if negative {
        lhs.add(rhs.neg())
    } else {
        lhs.add(rhs)
    };
    // A sign this close to zero cannot be established by the
    // approximate power alone. Do not report an invented velocity.
    if den.h <= scale(1.0, -90) {
        return None;
    }
    let de = FloatElement::binary_exponent(den.h)?;
    let den = Dd {
        h: scale(den.h, -de),
        l: scale(den.l, -de),
    };
    let num = left.times(a);
    let mut value = Dd {
        h: num.hi,
        l: num.lo,
    }
    .div(den);
    let mut out_e = num.e - e - de;
    if value.h < 1.0 {
        value.h *= 2.0;
        value.l *= 2.0;
        out_e -= 1;
    }
    let result = round_boundary(value, out_e);
    result.is_finite().then_some(result)
}

// Split pi constants retain about 106 bits; the low components are the
// nearest binary64 residuals of the mathematical constants.
const HALF_PI_LO: f64 = 6.123_233_995_736_766e-17;
const TAU_LO: f64 = 2.449_293_598_294_706_4e-16;

#[inline]
fn tan(x: f64) -> f64 {
    #[cfg(feature = "std")]
    {
        x.tan()
    }
    #[cfg(not(feature = "std"))]
    {
        libm::tan(x)
    }
}

/// Evaluate `tan(pi*y/2)` after reducing a finite nonnegative argument.
///
/// Returns `None` at odd integers or for invalid arguments. Even integers
/// give zero and half-integers give exactly plus or minus one. Near odd
/// poles the cotangent identity avoids evaluating the rounded pole.
#[inline]
pub fn tan_pi_half(y: f64) -> Option<f64> {
    if !y.is_finite() || y < 0.0 {
        return None;
    }
    let r = if y < 2.0 { y } else { y % 2.0 };
    tan_pi_half_reduced(r)
}

#[inline]
fn tan_pi_half_reduced(r: f64) -> Option<f64> {
    let h = core::f64::consts::FRAC_PI_2;
    if r == 0.0 {
        Some(0.0)
    } else if r == 1.0 {
        None
    } else if r == 0.5 {
        Some(1.0)
    } else if r == 1.5 {
        Some(-1.0)
    } else if r < 0.5 {
        Some(tan(h * r))
    } else if r < 1.5 {
        Some(tan(h * (1.0 - r)).recip())
    } else {
        Some(tan(h * (r - 2.0)))
    }
}

fn precise_tan_pair(r: f64) -> Pair {
    // r is finite, reduced to [0,2), and neither integer nor half-integer.
    let cot = (0.5..1.5).contains(&r);
    let t = if cot { (1.0 - r).abs() } else { r.min(2.0 - r) };
    let angle = Pair::split(t).times_pair(Pair {
        hi: core::f64::consts::FRAC_PI_2,
        lo: HALF_PI_LO,
        e: 0,
    });
    // Below 2^-54 the cubic correction relative to the angle is below
    // double-double precision. Retain its exponent even for subnormals.
    if angle.e < -54 {
        if cot {
            let v = Dd::from(1.0).div(Dd {
                h: angle.hi,
                l: angle.lo,
            });
            return Pair {
                hi: 2.0 * v.h,
                lo: 2.0 * v.l,
                e: -angle.e - 1,
            };
        }
        return angle;
    }
    let x = Dd {
        h: scale(angle.hi, angle.e),
        l: scale(angle.lo, angle.e),
    };
    let x2 = x.mul(x).neg();
    let mut st = x;
    let mut ct = Dd::from(1.0);
    let mut sin = st;
    let mut cos = ct;
    for n in 1..=18 {
        let k = 2 * n;
        st = st.mul(x2).div(Dd::from(f64::from(k * (k + 1))));
        ct = ct.mul(x2).div(Dd::from(f64::from(k * (k - 1))));
        sin = sin.add(st);
        cos = cos.add(ct);
    }
    let v = if cot { cos.div(sin) } else { sin.div(cos) };
    let e = FloatElement::binary_exponent(v.h).expect("positive reduced tangent");
    Pair {
        hi: scale(v.h, -e),
        lo: scale(v.l, -e),
        e,
    }
}

/// Evaluate the positive expression
/// `a*(2*pi*b)/(2*pi*b + c[0]*c[1]*(power[0]/power[1])^y*tan(pi*y/2))`.
///
/// The scale, b, correction factors and power operands must be positive
/// finite; y must be finite and nonnegative. Returns `None` for invalid
/// input, odd-integer poles, nonpositive or unresolved near-zero
/// denominator, or final overflow. Even exponents return a exactly.
/// The ordinary path uses native arithmetic; exceptional evaluation retains
/// the exponent of the power and the reduced tangent, and compensates pi
/// and the trigonometric evaluation. It is not an arbitrary-precision
/// oracle: extremely ill-conditioned denominators remain unresolved.
#[inline]
pub fn positive_power_sum_ratio_tanpi(
    a: f64,
    b: f64,
    c: [f64; 2],
    power: [f64; 2],
    y: f64,
) -> Option<f64> {
    // On this bounded domain, even the worst-case ratio, power,
    // reduced tangent, products and final quotient stay normal.
    // One combined interval test replaces per-intermediate checks.
    const LOWER: u64 = 960 << 52;
    const WIDTH: u64 = 1 << 59;
    let bounded = (a.to_bits().wrapping_sub(LOWER)
        | b.to_bits().wrapping_sub(LOWER)
        | c[0].to_bits().wrapping_sub(LOWER)
        | c[1].to_bits().wrapping_sub(LOWER)
        | power[0].to_bits().wrapping_sub(LOWER)
        | power[1].to_bits().wrapping_sub(LOWER)
        | y.to_bits().wrapping_sub(LOWER))
        < WIDTH;
    if bounded && y < 2.0 {
        let tangent = tan_pi_half_reduced(y)?;
        let loss = c[1] * pow(power[0] / power[1], y);
        let correction = (c[0] * loss / (core::f64::consts::TAU * b)) * tangent;
        let denominator = 1.0 + correction;
        // Cancellation requires the compensated physical evaluator.
        if denominator >= 0.5 {
            return Some(a / denominator);
        }
    }
    power_sum_ratio_tanpi_fallback(a, b, c, power, y)
}

// Keep exceptional validation and compensated arithmetic out of the
// ordinary caller's instruction stream. No numerical policy changes.
#[cold]
#[inline(never)]
fn power_sum_ratio_tanpi_fallback(
    a: f64,
    b: f64,
    c: [f64; 2],
    power: [f64; 2],
    y: f64,
) -> Option<f64> {
    if ![a, b, c[0], c[1], power[0], power[1]]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0)
    {
        return None;
    }
    let tangent = tan_pi_half(y)?;
    if tangent == 0.0 {
        return Some(a);
    }
    let tau = core::f64::consts::TAU;
    // A subnormal tangent can have large relative rounding error; do not
    // use it even when the subsequent products are ordinary.
    if tangent.is_normal() {
        if let Some(value) = ordinary_power_sum_ratio(a, [tau, b], [c[0], c[1], tangent], power, y)
        {
            return Some(value);
        }
    }
    let r = y % 2.0;
    let tan_pair = if r == 0.5 || r == 1.5 {
        Pair::split(1.0)
    } else {
        precise_tan_pair(r)
    };
    let left = Pair::split(b).times_pair(Pair {
        hi: tau * 0.25,
        lo: TAU_LO * 0.25,
        e: 2,
    });
    let right = Pair::product(c[0], c[1]).times_pair(tan_pair);
    carried_power_sum_pairs(a, left, right, r > 1.0, power, y)
}

// Evaluate the reduced exponential in two components only near rounding
// boundaries. |r * ln(2)| <= ln(2) plus roundoff; 32 Taylor terms put
// truncation below double-double arithmetic error.
fn exp2_compensated(r: Dd) -> Dd {
    let x = r.mul(Dd {
        h: core::f64::consts::LN_2,
        l: 2.319_046_813_846_299_6e-17,
    });
    let mut term = Dd::from(1.0);
    let mut sum = term;
    for i in 1..=32 {
        term = term.mul(x).div(Dd::from(f64::from(i)));
        sum = sum.add(term);
    }
    sum
}

// Round subnormals in integer units of 2^-1074, retaining the residual
// until the final ties-to-even decision. Normal results use the rounded
// high component, whose power-of-two scaling is exact unless it overflows.
fn round_boundary(mut m: Dd, mut e: i32) -> f64 {
    if m.h >= 2.0 {
        m.h *= 0.5;
        m.l *= 0.5;
        e += 1;
    }
    if e < -1075 {
        return 0.0;
    }
    if e > -1022 {
        return scale(m.h, e);
    }
    let h = scale(m.h, e + 1074);
    let l = scale(m.l, e + 1074);
    let mut k = floor(h);
    let delta = Dd::new(h - k, l).add(Dd::from(-0.5));
    if delta.h > 0.0
        || (delta.h == 0.0 && (delta.l > 0.0 || (delta.l == 0.0 && (k as u64) & 1 != 0)))
    {
        k += 1.0;
    }
    scale(k, -1074)
}

#[cold]
#[inline(never)]
fn carried(a: f64, factors: [f64; 2], num: [f64; 2], den: [f64; 2], y: f64) -> f64 {
    if !a.is_finite()
        || !y.is_finite()
        || !factors
            .into_iter()
            .chain(num)
            .chain(den)
            .all(|x| x.is_finite() && x > 0.0)
    {
        return f64::NAN;
    }
    if a == 0.0 {
        return a;
    }
    if y == 0.0 || y.abs() == 1.0 {
        return exact_linear(a, factors, num, den, y);
    }
    let c = Pair::split(a.abs()).times(factors[0]).times(factors[1]);
    let lr = carried_log_ratio(Pair::product(num[0], num[1]), Pair::product(den[0], den[1]));
    if lr.h == 0.0 {
        return exact_linear(a, factors, num, den, 0.0);
    }
    if y.abs() > 8192.0 / lr.h.abs() {
        let result = if y.is_sign_negative() == lr.h.is_sign_negative() {
            f64::INFINITY
        } else {
            0.0
        };
        return result.copysign(a);
    }
    let t = lr.mul(Dd::from(y));
    let k = floor(t.h);
    let r = t.add(Dd::from(-k));
    let v = exp2(r.h);
    let v = fma(v, r.l * core::f64::consts::LN_2, v);
    let m = Dd { h: c.hi, l: c.lo }.mul(Dd::from(v));
    let e_out = c.e + k as i32;
    if !(-1021..1022).contains(&e_out) {
        let precise = Dd { h: c.hi, l: c.lo }.mul(exp2_compensated(r));
        return round_boundary(precise, e_out).copysign(a);
    }
    scale(m.h + m.l, e_out).copysign(a)
}

#[cfg(test)]
mod tests {
    use super::{checked_scaled_power_ratio_unit, scaled_power_ratio, scaled_power_ratio_unit};

    #[test]
    fn tanpi_bounded_path_agrees_with_fallback_at_interval_edges() {
        use super::{positive_power_sum_ratio_tanpi, power_sum_ratio_tanpi_fallback};

        let lower = f64::from_bits(960_u64 << 52);
        let upper = f64::from_bits((1088_u64 << 52) - 1);
        let values = [lower, 1.0, upper];
        for a in values {
            for b in values {
                for loss in values {
                    for reference in values {
                        for y in [lower, 0.5, 0.9, 1.1, 1.5, 1.9] {
                            let c = [a, loss];
                            let power = [b, reference];
                            let got = positive_power_sum_ratio_tanpi(a, b, c, power, y);
                            let reference = power_sum_ratio_tanpi_fallback(a, b, c, power, y);
                            match (got, reference) {
                                (Some(x), Some(z)) => {
                                    assert!((x / z - 1.0).abs() <= 128.0 * f64::EPSILON);
                                }
                                (None, None) => {}
                                other => panic!("classification mismatch: {other:?}"),
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tanpi_power_sum_ratio_compensates_physical_constants() {
        use super::{positive_power_sum_ratio_tanpi, tan_pi_half};
        let speed = 0.892_646_799_679_043_1;
        let f = 1.573_872_931_380_995_2;
        let value =
            positive_power_sum_ratio_tanpi(speed, f, [speed, 11.078_217_365_901_455], [f, f], 1.5)
                .expect("positive physical denominator");
        let expected = 1.046_149_933_813_481_2e16_f64;
        assert!((value / expected - 1.0).abs() < 2e-14);
        let min = f64::from_bits(1);
        let tiny = positive_power_sum_ratio_tanpi(1.0, min, [1.0; 2], [min; 2], min)
            .expect("subnormal reduced tangent");
        // tan(pi*min/2)/(2*pi*min) is 1/4 to far below binary64 precision.
        assert_eq!(tiny, 0.8);
        assert_eq!(tan_pi_half(0.0), Some(0.0));
        assert_eq!(tan_pi_half(1.0), None);
        assert_eq!(tan_pi_half(1.5), Some(-1.0));
        assert_eq!(tan_pi_half(1e12 + 0.5), Some(1.0));
        assert_eq!(
            positive_power_sum_ratio_tanpi(1.0, 1.0, [1e18, 1.0], [1.0; 2], 2.0),
            Some(1.0)
        );
    }

    #[test]
    fn power_sum_ratio_preserves_unrepresentable_power() {
        use super::positive_power_sum_ratio;
        let min = f64::from_bits(1);
        let normal = f64::MIN_POSITIVE;
        let large = f64::from_bits(2045_u64 << 52);
        let huge = f64::from_bits(2046_u64 << 52);
        let tau = core::f64::consts::TAU;
        let cases = [
            (
                positive_power_sum_ratio(1.0, [tau, large], [1.0, huge, 1.0], [large, normal], 0.5),
                6.990_275_687_580_919e-308_f64,
            ),
            (
                positive_power_sum_ratio(huge, [tau, min], [huge, normal, 1.0], [min, 1.0], 0.5),
                6.276_647_879_697_477e146_f64,
            ),
        ];
        for (got, expected) in cases {
            let got = got.expect("representable full expression");
            assert!(got.to_bits().abs_diff(expected.to_bits()) <= 4);
        }
        assert_eq!(
            positive_power_sum_ratio(1.0, [1.0; 2], [1.0; 3], [2.0, 1.0], 1e300),
            Some(0.0)
        );
        assert_eq!(
            positive_power_sum_ratio(1.0, [1.0; 2], [1.0; 3], [1.0, 2.0], 1e300),
            Some(1.0)
        );
        assert_eq!(
            positive_power_sum_ratio(1.0, [1.0; 2], [1.0, 1.0, -1.0], [2.0, 1.0], 1e300),
            None
        );
    }

    #[test]
    fn signed_product_ratio_range_and_cancellation() {
        use super::positive_product_ratio;
        let huge = f64::from_bits(2046_u64 << 52);
        let large = f64::from_bits(2045_u64 << 52);
        let tau = core::f64::consts::TAU;
        assert_eq!(
            positive_product_ratio(4.0, [tau, large], [4.0, large, 1.0]),
            Some(f64::from_bits(0x4003_8d70_50d0_5568))
        );
        assert_eq!(
            positive_product_ratio(huge, [tau, 1.0], [huge, large, 1.0]),
            Some(f64::from_bits(0x0039_21fb_5444_2d18))
        );
        let speed = 0.892_646_799_679_043_1;
        assert_eq!(
            positive_product_ratio(
                speed,
                [tau, 1.573_872_931_380_995_2],
                [speed, 11.078_217_365_901_455, -1.0],
            ),
            Some(f64::from_bits(0x4351_1b69_3484_0c0d))
        );
        assert_eq!(
            positive_product_ratio(1.0, [1.0; 2], [1.0, 1.0, -1.0]),
            None
        );
        assert_eq!(
            positive_product_ratio(1.0, [1.0; 2], [1.0, 2.0, -1.0]),
            None
        );
        assert_eq!(
            positive_product_ratio(1.0, [1.0; 2], [1.0, 2.0, 0.0]),
            Some(1.0)
        );
        let min = f64::from_bits(1);
        assert_eq!(positive_product_ratio(min, [1.0; 2], [1.0; 3]), Some(0.0));
        assert_eq!(
            positive_product_ratio(3.0 * min, [1.0; 2], [1.0; 3]),
            Some(2.0 * min)
        );
    }

    #[test]
    fn ordinary_guard_matches_exponent_window() {
        use super::ordinary_unit_ratio;
        for exponent in 0..2048_u64 {
            for sign in [0, 1_u64 << 63] {
                for fraction in [0, 1, (1_u64 << 52) - 1] {
                    let x = f64::from_bits(sign | (exponent << 52) | fraction);
                    let inside = (960..1088).contains(&exponent);
                    assert_eq!(ordinary_unit_ratio(x, 1.0, 1.0, 7.0), inside);
                    assert_eq!(ordinary_unit_ratio(1.0, 1.0, x, 7.0), inside && sign == 0);
                    assert_eq!(ordinary_unit_ratio(1.0, x, 1.0, -7.0), sign == 0);
                    assert_eq!(ordinary_unit_ratio(1.0, 1.0, 1.0, x), x.abs() <= 7.0);
                }
            }
        }
        for y in [f64::NAN, f64::INFINITY, -f64::INFINITY, 7.5, -7.5] {
            assert!(!ordinary_unit_ratio(1.0, 1.0, 1.0, y));
        }
        let edge = 7.0_f64.to_bits();
        for y in [f64::from_bits(edge - 1), 7.0, f64::from_bits(edge + 1)] {
            for sign in [-1.0, 1.0] {
                assert_eq!(ordinary_unit_ratio(1.0, 1.0, 1.0, sign * y), y <= 7.0);
            }
        }
        // Evaluate the actual public paths with invalid quotient operands.
        for (n, d) in [
            (-1.0, -1.0),
            (0.0, 0.0),
            (1.0, 0.0),
            (0.0, 1.0),
            (1.0, f64::INFINITY),
            (f64::INFINITY, 1.0),
            (f64::INFINITY, f64::INFINITY),
            (f64::NAN, 1.0),
            (1.0, f64::NAN),
        ] {
            assert_eq!(checked_scaled_power_ratio_unit(1.0, n, d, 1.0), None);
            assert!(scaled_power_ratio_unit(1.0, n, d, 1.0).is_nan());
        }
        let min = f64::from_bits(1);
        assert_eq!(scaled_power_ratio_unit(3.0, 4.0 * min, min, 0.5), 6.0);
        assert_eq!(
            checked_scaled_power_ratio_unit(3.0, f64::MAX, f64::MAX, 1.5),
            Some(3.0)
        );
    }

    #[test]
    fn checked_unit_reports_invalid_inputs_and_overflow() {
        let checked = checked_scaled_power_ratio_unit;
        let value = scaled_power_ratio_unit;
        for (a, n, d, y) in [
            (0.75, 2e6, 1e6, 1.5),
            (0.75, 1.5e6, 1e6, 7.5),
            (f64::MIN_POSITIVE, 2.0, 1.0, 1024.0),
            (f64::from_bits(1), 0.25, 1.0, 1.0),
            (-0.0, 2.0, 1.0, 1024.0),
        ] {
            assert_eq!(
                checked(a, n, d, y).map(f64::to_bits),
                Some(value(a, n, d, y).to_bits())
            );
        }
        assert_eq!(checked(f64::MAX, 2.0, 1.0, 1.0), None);
        assert_eq!(checked(1.0, 0.0, 1.0, 0.0), None);
        assert_eq!(checked(1.0, -2.0, 1.0, 2.0), None);
    }

    #[test]
    fn binary64_range_and_midpoints() {
        let p = |e: i32| {
            if e >= -1022 {
                f64::from_bits(((e + 1023) as u64) << 52)
            } else {
                f64::from_bits(1_u64 << (e + 1074))
            }
        };
        let eval = scaled_power_ratio_unit;
        // Both ends of the ordinary-path binade window remain normal even
        // when the maximum ordinary exponent is applied to the ratio.
        assert_eq!(eval(p(-63), p(-63), 1.0, 7.0), p(-504));
        assert_eq!(eval(-p(64), p(64), 1.0, 7.0), -p(512));
        assert_eq!(eval(p(-1022), 2.0, 1.0, 1024.0), 4.0);
        assert_eq!(eval(p(1023), 0.5, 1.0, 1075.0), p(-52));
        assert_eq!(eval(1.0, p(1022), p(-1022), 0.5), p(1022));
        assert_eq!(eval(1.0, p(-1022), p(1022), 0.5), p(-1022));
        assert_eq!(eval(p(1023), 3.0 * p(-52), p(1023), 1.0), 3.0 * p(-52));
        assert_eq!(eval(p(-1022), 0.5, 1.0, 52.0), p(-1074));
        assert_eq!(eval(p(-1022), 0.5, 1.0, 53.0), 0.0);
        assert_eq!(eval(3.0 * p(-1022), 0.5, 1.0, 53.0), 2.0 * p(-1074));
        assert_eq!(eval(p(1023), 2.0, 1.0, 1.0), f64::INFINITY);
        assert_eq!(eval(f64::MAX, 1.0, 1.0, 1.0), f64::MAX);
        assert_eq!(eval(p(-1074), 0.5, 1.0, 1.0), 0.0);
        assert_eq!(eval(3.0 * p(-1074), 0.5, 1.0, 1.0), 2.0 * p(-1074));
        assert_eq!(eval(3.0 * p(-1074), 2.0, 1.0, -1.0), 2.0 * p(-1074));
        assert_eq!(eval(-0.0, 2.0, 1.0, 1024.0).to_bits(), (-0.0_f64).to_bits());
        assert!(eval(1.0, 0.0, 1.0, 1.0).is_nan());
        assert!(eval(1.0, -1.0, -1.0, 1.0).is_nan());
        let near_one = f64::from_bits(1.0_f64.to_bits() - 1);
        let got = eval(1.0, 1.0, near_one, p(52));
        assert!(
            got.to_bits()
                .abs_diff(1.648_721_270_700_128_2_f64.to_bits())
                <= 4
        );
        assert_eq!(
            scaled_power_ratio(p(-1074), [0.5, 3.0], [1.0; 2], [1.0; 2], 0.0),
            2.0 * p(-1074)
        );
    }

    #[test]
    fn adjacent_input_thresholds() {
        // Binary64 inputs and independently rounded 160-digit references.
        // Compare directly against the exact half-minimum and overflow
        // thresholds in the oracle, rather than double-rounding subnormals.
        let cases: [[u64; 5]; 6] = [
            [
                0x006f_7b65_c9db_c086,
                0x3d86_78e1_1491_ece1,
                0x3ffc_01be_98b6_cf42,
                0x3ff8_0000_0000_0000,
                0,
            ],
            [
                0x006f_7b65_c9db_c088,
                0x3d86_78e1_1491_ece1,
                0x3ffc_01be_98b6_cf42,
                0x3ff8_0000_0000_0000,
                1,
            ],
            [
                0x741a_10a7_a642_6ea4,
                0x43ed_0ff7_1457_c3b0,
                0x3ffb_2439_54e8_fa5b,
                0x4008_0000_0000_0000,
                0x7fef_ffff_ffff_fffe,
            ],
            [
                0x741a_10a7_a642_6ea6,
                0x43ed_0ff7_1457_c3b0,
                0x3ffb_2439_54e8_fa5b,
                0x4008_0000_0000_0000,
                0x7ff0_0000_0000_0000,
            ],
            [
                0x7e00_2d64_66ec_9efd,
                0x43c2_523e_8d7c_2208,
                0x3fe2_bac6_9330_ff28,
                0x3fe0_0000_0000_0000,
                0x7fef_ffff_ffff_fffe,
            ],
            [
                0x7e00_2d64_66ec_9eff,
                0x43c2_523e_8d7c_2208,
                0x3fe2_bac6_9330_ff28,
                0x3fe0_0000_0000_0000,
                0x7ff0_0000_0000_0000,
            ],
        ];
        for [a, n, d, y, expected] in cases {
            let got = scaled_power_ratio_unit(
                f64::from_bits(a),
                f64::from_bits(n),
                f64::from_bits(d),
                f64::from_bits(y),
            );
            assert_eq!(got.to_bits(), expected);
        }
    }
}

//! Exact positive ratios of bounded products, with a signed denominator term.

use core::cmp::Ordering;

use crate::convert::Ieee;

use super::format::{decode_wide, round_pack_wide, Class, Significand};

// Three factors in A and four in B. The smallest exponent of either
// product is -4296 and the largest top exponent is below 4096. Since
// these extremes belong to different products, the aligned denominator
// spans at most max(3*1074+4*1024,4*1074+3*1024) = 7368 bits.
// Add a carry and 54 quotient-alignment bits. 120 limbs cover this bound.
// The numerator (scale*A) has at most 212 significand bits.
type Wide = Significand<120>;

/// Evaluate `scale * A / (A ± B)` with one final binary64 rounding.
///
/// `A` is the product of three positive finite factors and `B` the product
/// of four positive finite factors; pad unused factors with 1. The subtraction
/// form is selected by `subtract`. All inputs are exact binary64 values,
/// including subnormals; no product is rounded before the denominator sign
/// is determined. Returns `None` for invalid inputs or a nonpositive
/// denominator. Returns `Some(0.0)` or `Some(INFINITY)` for genuine
/// rounded underflow or overflow, respectively. Ties round to even.
/// This allocation-free, bounded fallback is for range/cancellation-sensitive
/// expressions, not a replacement for ordinary scalar division.
#[must_use]
#[cold]
#[inline(never)]
pub fn positive_scaled_product_ratio(
    scale: f64,
    a: [f64; 3],
    b: [f64; 4],
    subtract: bool,
) -> Option<f64> {
    let scale = decode_wide::<Ieee, 11, 52>(scale.to_bits());
    if scale.sign || scale.class != Class::Finite {
        return None;
    }
    let (a, ea) = product(a)?;
    let (b, eb) = product(b)?;
    let mut numerator = a;
    numerator.multiply_word(scale.significand);

    let common = ea.min(eb);
    let a = a.shift_left((ea - common) as u32);
    let b = b.shift_left((eb - common) as u32);
    let mut denominator = if subtract {
        if a <= b {
            return None;
        }
        a.subtract(b)
    } else {
        a.add(b)
    };
    Some(round_ratio(
        &mut numerator,
        &mut denominator,
        ea + scale.exponent - common,
    ))
}

fn product<const N: usize>(factors: [f64; N]) -> Option<(Wide, i32)> {
    let mut value = Wide::from_u128(1);
    let mut exp = 0;
    for factor in factors {
        let decoded = decode_wide::<Ieee, 11, 52>(factor.to_bits());
        if decoded.sign || decoded.class != Class::Finite {
            return None;
        }
        value.multiply_word(decoded.significand);
        exp += decoded.exponent;
    }
    Some((value, exp))
}

fn round_ratio(n: &mut Wide, d: &mut Wide, exp: i32) -> f64 {
    let mut k = n.bit_len() as i32 - d.bit_len() as i32;
    let cmp = if k >= 0 {
        (*n).cmp(&d.shift_left(k as u32))
    } else {
        n.shift_left(k.unsigned_abs()).cmp(&*d)
    };
    if cmp == Ordering::Less {
        k -= 1;
    }
    let top = exp + k;
    if top > 1023 {
        return f64::INFINITY;
    }
    if top < -1075 {
        return 0.0;
    }
    let quantum = (top - 52).max(-1074);
    let shift = exp - quantum;
    if shift >= 0 {
        *n = n.shift_left(shift as u32);
    } else {
        *d = d.shift_left(shift.unsigned_abs());
    }
    let mut q = 0_u64;
    if n.bit_len() >= d.bit_len() {
        for bit in (0..=n.bit_len() - d.bit_len()).rev() {
            let part = d.shift_left(bit);
            if *n >= part {
                *n = n.subtract(part);
                q |= 1_u64 << bit;
            }
        }
    }
    let cmp = n.shift_left(1).cmp(d);
    if cmp == Ordering::Greater || (cmp == Ordering::Equal && q & 1 != 0) {
        q += 1;
    }
    // q is already rounded at its final binary64 quantum; packing is exact
    // except for the IEEE overflow carry. Use the existing format owner.
    f64::from_bits(round_pack_wide::<Ieee, 11, 52, 2>(
        false,
        Significand::from_u128(u128::from(q)),
        quantum,
    ))
}

#[cfg(test)]
mod tests {
    use super::positive_scaled_product_ratio as ratio;

    fn pow2(e: i32) -> f64 {
        if e >= -1022 {
            f64::from_bits(((e + 1023) as u64) << 52)
        } else {
            f64::from_bits(1_u64 << (e + 1074))
        }
    }

    #[test]
    fn range_and_cancellation() {
        let tau = core::f64::consts::TAU;
        // Independently rounded exact rational over binary64 operands.
        let cases = [
            (
                4.0,
                [tau, pow2(1022), 1.0],
                [4.0, pow2(1022), 1.0, 1.0],
                false,
                0x4003_8d70_50d0_5568,
            ),
            (
                pow2(1023),
                [tau, 1.0, 1.0],
                [pow2(1023), pow2(1022), 1.0, 1.0],
                false,
                0x0039_21fb_5444_2d18,
            ),
            (
                0.892_646_799_679_043_1,
                [tau, 1.573_872_931_380_995_2, 1.0],
                [0.892_646_799_679_043_1, 11.078_217_365_901_455, 1.0, 1.0],
                true,
                0x4351_1b69_3484_0c0d,
            ),
        ];
        for (scale, a, b, subtract, expected) in cases {
            assert_eq!(
                ratio(scale, a, b, subtract).map(f64::to_bits),
                Some(expected)
            );
        }
        for (e, expected) in [(-52, 3), (-51, 6), (-50, 13)] {
            assert_eq!(
                ratio(
                    pow2(1023),
                    [tau, pow2(e), 1.0],
                    [pow2(1023), pow2(1023), 1.0, 1.0],
                    false,
                )
                .map(f64::to_bits),
                Some(expected),
            );
        }
    }

    #[test]
    fn full_capacity_and_rounding_policy() {
        let min = f64::from_bits(1);
        let max = f64::MAX;
        assert_eq!(ratio(max, [max; 3], [min; 4], false), Some(max));
        assert_eq!(ratio(max, [min; 3], [max; 4], false), Some(0.0));
        assert_eq!(ratio(max, [max; 3], [min; 4], true), Some(max));
        assert_eq!(ratio(max, [min; 3], [max; 4], true), None);
        assert_eq!(ratio(min, [1.0; 3], [1.0; 4], false), Some(0.0));
        assert_eq!(ratio(3.0 * min, [1.0; 3], [1.0; 4], false), Some(2.0 * min));
        assert_eq!(
            ratio(max, [2.0, 1.0, 1.0], [1.0; 4], true),
            Some(f64::INFINITY)
        );
        assert_eq!(ratio(1.0, [1.0; 3], [1.0; 4], true), None);
        for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(ratio(invalid, [1.0; 3], [1.0; 4], false), None);
            assert_eq!(ratio(1.0, [invalid, 1.0, 1.0], [1.0; 4], false), None);
            assert_eq!(ratio(1.0, [1.0; 3], [invalid, 1.0, 1.0, 1.0], false), None);
        }
    }
}

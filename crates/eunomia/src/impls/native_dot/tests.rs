//! The certificates never disagree with the exact long accumulator, and they
//! certify ordinary data.

use alloc::{vec, vec::Vec};

use super::{binary32, binary64};
use crate::convert::Ieee;
use crate::ops::{dot_digits, dot_pieces, exact_dot, exact_sum, sum_pieces};

fn exact64(left: &[f64], right: &[f64]) -> f64 {
    f64::from_bits(exact_dot::<
        Ieee,
        11,
        52,
        { dot_digits(11, 52) },
        { dot_pieces(52) },
        f64,
    >(left, right, f64::to_bits))
}

fn exact_sum64(values: &[f64]) -> f64 {
    f64::from_bits(exact_sum::<
        Ieee,
        11,
        52,
        { dot_digits(11, 52) },
        { sum_pieces(52) },
        f64,
    >(values, f64::to_bits))
}

fn exact32(left: &[f32], right: &[f32]) -> f32 {
    f32::from_bits(
        exact_dot::<Ieee, 8, 23, { dot_digits(8, 23) }, { dot_pieces(23) }, f32>(
            left,
            right,
            |value| u64::from(value.to_bits()),
        )
        .try_into()
        .expect("binary32 encoding"),
    )
}

fn exact_sum32(values: &[f32]) -> f32 {
    f32::from_bits(
        exact_sum::<Ieee, 8, 23, { dot_digits(8, 23) }, { sum_pieces(23) }, f32>(values, |value| {
            u64::from(value.to_bits())
        })
        .try_into()
        .expect("binary32 encoding"),
    )
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A value `±(1 + f)·2^e` with `e` uniform in `[-spread, spread]`.
    fn value(&mut self, spread: u64) -> f64 {
        let exponent = (self.next() % (2 * spread + 1)) as i32 - spread as i32;
        let bits = (self.next() >> 12) | ((1023 + exponent) as u64) << 52;
        let value = f64::from_bits(bits);
        if self.next() & 1 == 0 {
            value
        } else {
            -value
        }
    }
}

/// Each case: ordinary, wide-range, cancelling pairs, near-ties, and
/// subnormal-range data.
fn cases(seed: u64, count: usize) -> impl Iterator<Item = (Vec<f64>, Vec<f64>)> {
    let mut random = Random(seed);
    (0..count).map(move |case| {
        let length = 1 + (random.next() % 40) as usize;
        let mut left: Vec<f64> = (0..length).map(|_| random.value(4)).collect();
        let mut right: Vec<f64> = (0..length).map(|_| random.value(4)).collect();
        match case % 5 {
            1 => {
                left = (0..length).map(|_| random.value(300)).collect();
            }
            2 => {
                // Cancelling pairs leave a small remainder: heavy cancellation.
                for index in 0..length / 2 {
                    left[length - 1 - index] = -left[index];
                    right[length - 1 - index] = right[index];
                }
                left[0] *= 1.0 + f64::EPSILON;
            }
            3 => {
                // `1 + 2^-53`-style midpoints, sometimes nudged.
                left = vec![
                    1.0 + 2.0 * f64::EPSILON * (random.next() % 8) as f64,
                    0.5 * f64::EPSILON,
                ];
                right = vec![1.0, 1.0];
                if random.next() & 1 == 0 {
                    left.push(2.0_f64.powi(-100 - (random.next() % 900) as i32));
                    right.push(if random.next() & 1 == 0 { 1.0 } else { -1.0 });
                }
            }
            4 => {
                let scale = 2.0_f64.powi(-480 - (random.next() % 100) as i32);
                for value in &mut left {
                    *value *= scale;
                }
                for value in &mut right {
                    *value *= scale;
                }
            }
            _ => {}
        }
        (left, right)
    })
}

#[test]
fn binary64_certificate_agrees_with_the_accumulator() {
    let mut certified = [0_usize; 5];
    for (case, (left, right)) in cases(0x5151, 20_000).enumerate() {
        let exact = exact64(&left, &right);
        for result in [
            binary64::certified_dot_with::<false>(&left, &right),
            #[cfg(feature = "std")]
            binary64::certified_dot_with::<true>(&left, &right),
            binary64::certified_dot(&left, &right),
        ]
        .into_iter()
        .flatten()
        {
            assert_eq!(result.to_bits(), exact.to_bits(), "{left:?}·{right:?}");
        }
        certified[case % 5] +=
            usize::from(binary64::certified_dot_with::<false>(&left, &right).is_some());
        if let Some(result) = binary64::sum(&left) {
            assert_eq!(result.to_bits(), exact_sum64(&left).to_bits(), "Σ{left:?}");
        }
    }
    // Ordinary and wide-range data take the fast path.
    assert!(certified[0] >= 3_990, "{certified:?}");
    assert!(certified[1] >= 3_990, "{certified:?}");
}

#[test]
fn binary32_certificate_agrees_with_the_accumulator() {
    let mut certified = 0;
    for (case, (left, right)) in cases(0x3232, 20_000).enumerate() {
        let narrow =
            |values: &[f64]| -> Vec<f32> { values.iter().map(|&value| value as f32).collect() };
        let (left, right) = (narrow(&left), narrow(&right));
        let exact = exact32(&left, &right);
        if let Some(result) = binary32::certified_dot(&left, &right) {
            assert_eq!(result.to_bits(), exact.to_bits(), "{left:?}·{right:?}");
            certified += usize::from(case % 5 == 0);
        }
        if let Some(result) = binary32::sum(&left) {
            assert_eq!(result.to_bits(), exact_sum32(&left).to_bits(), "Σ{left:?}");
        }
    }
    assert!(certified >= 3_990, "{certified}");
}

#[test]
fn exact_ties_are_never_certified() {
    let half = 0.5 * f64::EPSILON;
    assert_eq!(
        binary64::certified_dot_with::<false>(&[1.0, half], &[1.0, 1.0]),
        None
    );
    assert_eq!(binary64::sum(&[1.0, half]), None);
    let half32 = 0.5 * f32::EPSILON;
    assert_eq!(binary32::certified_dot(&[1.0, half32], &[1.0, 1.0]), None);
    assert_eq!(binary32::sum(&[1.0, half32]), None);
}

#[test]
fn zero_totals_keep_the_ieee_sign_or_fall_back() {
    for length in [1, 2, 4, 5, 9] {
        let negative = vec![-0.0; length];
        let ones = vec![1.0; length];
        // Dekker's residuals prove every product an exact zero.
        let dekker = binary64::certified_dot_with::<false>(&negative, &ones);
        assert_eq!(dekker.map(f64::to_bits), Some((-0.0_f64).to_bits()));
        let mut mixed = negative.clone();
        mixed[length - 1] = 0.0;
        let dekker = binary64::certified_dot_with::<false>(&mixed, &ones);
        assert_eq!(dekker.map(f64::to_bits), Some(0.0_f64.to_bits()));
        // A fused residual cannot tell an underflow from a zero factor.
        #[cfg(feature = "std")]
        assert_eq!(binary64::certified_dot_with::<true>(&negative, &ones), None);
        assert_eq!(
            binary64::sum(&negative).map(f64::to_bits),
            Some((-0.0_f64).to_bits())
        );
        let narrow: Vec<f32> = negative.iter().map(|&v| v as f32).collect();
        let narrow_ones = vec![1.0_f32; length];
        assert_eq!(
            binary32::certified_dot(&narrow, &narrow_ones).map(f32::to_bits),
            Some((-0.0_f32).to_bits())
        );
    }
    // Products that underflow to zero are not exact zeros.
    let tiny = [1.0e-200, -1.0e-200];
    assert_eq!(binary64::certified_dot_with::<false>(&tiny, &tiny), None);
    #[cfg(feature = "std")]
    assert_eq!(binary64::certified_dot_with::<true>(&tiny, &tiny), None);
}

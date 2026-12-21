//! The certificates never disagree with the exact long accumulator, and they
//! certify ordinary data.

use alloc::{vec, vec::Vec};

use super::{binary32, binary64};
use crate::convert::Ieee;
use crate::ops::{
    dot_digits, dot_pieces, exact_dot, exact_dot_remainder, exact_sum, sum_pieces, window_digits,
};

/// The exact accumulator for binary64 dot products: through its narrow
/// window when `WINDOWED`, the full width alone (the reference) otherwise.
fn exact64_with<const WINDOWED: bool>(left: &[f64], right: &[f64]) -> f64 {
    const DIGITS: usize = dot_digits(11, 52);
    const PIECES: usize = dot_pieces(52);
    f64::from_bits(if WINDOWED {
        exact_dot::<Ieee, 11, 52, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, f64>(
            left,
            right,
            f64::to_bits,
        )
    } else {
        exact_dot::<Ieee, 11, 52, DIGITS, PIECES, DIGITS, f64>(left, right, f64::to_bits)
    })
}

fn exact64(left: &[f64], right: &[f64]) -> f64 {
    exact64_with::<true>(left, right)
}

fn exact_sum64_with<const WINDOWED: bool>(values: &[f64]) -> f64 {
    const DIGITS: usize = dot_digits(11, 52);
    const PIECES: usize = sum_pieces(52);
    f64::from_bits(if WINDOWED {
        exact_sum::<Ieee, 11, 52, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, f64>(
            values,
            f64::to_bits,
        )
    } else {
        exact_sum::<Ieee, 11, 52, DIGITS, PIECES, DIGITS, f64>(values, f64::to_bits)
    })
}

fn exact_sum64(values: &[f64]) -> f64 {
    exact_sum64_with::<true>(values)
}

fn exact32_with<const WINDOWED: bool>(left: &[f32], right: &[f32]) -> f32 {
    const DIGITS: usize = dot_digits(8, 23);
    const PIECES: usize = dot_pieces(23);
    let encode = |value: f32| u64::from(value.to_bits());
    let bits = if WINDOWED {
        exact_dot::<Ieee, 8, 23, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, f32>(
            left, right, encode,
        )
    } else {
        exact_dot::<Ieee, 8, 23, DIGITS, PIECES, DIGITS, f32>(left, right, encode)
    };
    f32::from_bits(bits.try_into().expect("binary32 encoding"))
}

fn exact32(left: &[f32], right: &[f32]) -> f32 {
    exact32_with::<true>(left, right)
}

fn exact_sum32_with<const WINDOWED: bool>(values: &[f32]) -> f32 {
    const DIGITS: usize = dot_digits(8, 23);
    const PIECES: usize = sum_pieces(23);
    let encode = |value: f32| u64::from(value.to_bits());
    let bits = if WINDOWED {
        exact_sum::<Ieee, 8, 23, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, f32>(
            values, encode,
        )
    } else {
        exact_sum::<Ieee, 8, 23, DIGITS, PIECES, DIGITS, f32>(values, encode)
    };
    f32::from_bits(bits.try_into().expect("binary32 encoding"))
}

fn exact_sum32(values: &[f32]) -> f32 {
    exact_sum32_with::<true>(values)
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
fn exact_ties_round_to_even_or_fall_back() {
    // The bound never places a tie; the replay finds these sums exact and
    // rounds `S + q` once, to even, as the accumulator does.
    let half = 0.5 * f64::EPSILON;
    let odd = 1.0 + f64::EPSILON;
    for (left, expected) in [
        (vec![1.0, half], 1.0),
        (vec![odd, half], 1.0 + 2.0 * f64::EPSILON),
        (vec![1.0, -0.5 * half], 1.0),
    ] {
        let ones = vec![1.0; left.len()];
        assert_eq!(exact64(&left, &ones), expected);
        for result in [
            binary64::certified_dot_with::<false>(&left, &ones),
            #[cfg(feature = "std")]
            binary64::certified_dot_with::<true>(&left, &ones),
            binary64::sum(&left),
        ] {
            assert_eq!(
                result.map(f64::to_bits),
                Some(expected.to_bits()),
                "{left:?}"
            );
        }
    }
    let half32 = 0.5 * f32::EPSILON;
    for left in [vec![1.0, half32], vec![1.0 + f32::EPSILON, half32]] {
        let ones = vec![1.0; left.len()];
        let exact = exact32(&left, &ones);
        for result in [binary32::certified_dot(&left, &ones), binary32::sum(&left)] {
            assert_eq!(result.map(f32::to_bits), Some(exact.to_bits()), "{left:?}");
        }
    }
}

#[test]
fn zero_totals_keep_the_ieee_sign() {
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
        // A fused residual cannot tell an underflow from a zero factor; the
        // replay's range test can.
        #[cfg(feature = "std")]
        assert_eq!(
            binary64::certified_dot_with::<true>(&negative, &ones).map(f64::to_bits),
            Some((-0.0_f64).to_bits())
        );
        #[cfg(feature = "std")]
        assert_eq!(
            binary64::certified_dot_with::<true>(&mixed, &ones).map(f64::to_bits),
            Some(0.0_f64.to_bits())
        );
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

// --- the narrow window against the full accumulator -------------------------

/// The exact bfloat16 accumulator over raw encodings, windowed or full.
fn exact_bf16_with<const WINDOWED: bool>(left: &[u16], right: &[u16]) -> u64 {
    const DIGITS: usize = dot_digits(8, 7);
    const PIECES: usize = dot_pieces(7);
    let encode = u64::from;
    if WINDOWED {
        exact_dot::<Ieee, 8, 7, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, u16>(
            left, right, encode,
        )
    } else {
        exact_dot::<Ieee, 8, 7, DIGITS, PIECES, DIGITS, u16>(left, right, encode)
    }
}

fn exact_sum_bf16_with<const WINDOWED: bool>(values: &[u16]) -> u64 {
    const DIGITS: usize = dot_digits(8, 7);
    const PIECES: usize = sum_pieces(7);
    let encode = u64::from;
    if WINDOWED {
        exact_sum::<Ieee, 8, 7, DIGITS, PIECES, { window_digits(DIGITS, PIECES) }, u16>(
            values, encode,
        )
    } else {
        exact_sum::<Ieee, 8, 7, DIGITS, PIECES, DIGITS, u16>(values, encode)
    }
}

#[test]
fn window_sizes() {
    // Two banks of 16 limbs for binary64 against 135; the window is off where
    // it would be no narrower than the full width.
    assert_eq!(window_digits(dot_digits(11, 52), dot_pieces(52)), 16);
    assert_eq!(dot_digits(11, 52), 135);
    assert_eq!(window_digits(dot_digits(8, 23), dot_pieces(23)), 14);
    assert_eq!(window_digits(dot_digits(8, 7), dot_pieces(7)), 13);
    assert_eq!(
        window_digits(dot_digits(5, 10), dot_pieces(10)),
        dot_digits(5, 10)
    );
}

/// An encoding of a format with `exponent_bits` and `fraction_bits` whose
/// biased exponent field is `field`, with random sign and fraction.
fn encoding(random: &mut Random, exponent_bits: u32, fraction_bits: u32, field: u64) -> u64 {
    let fraction = random.next() & ((1 << fraction_bits) - 1);
    let sign = (random.next() & 1) << (exponent_bits + fraction_bits);
    sign | (field << fraction_bits) | fraction
}

/// Random encodings built to cross the narrow window's edges: exponent
/// fields drawn around a centre with a span from a few bits to past the
/// window, the extreme significands that make the carries reach the
/// headroom, zeros whose offsets lie far outside the window, subnormals and
/// special values.
fn window_case(random: &mut Random, exponent_bits: u32, fraction_bits: u32) -> Vec<u64> {
    let fields = (1_u64 << exponent_bits) - 1;
    let length = match random.next() % 8 {
        0 => 1 + (random.next() % 4) as usize,
        1..=5 => 1 + (random.next() % 24) as usize,
        6 => 50 + (random.next() % 200) as usize,
        _ => 300 + (random.next() % 700) as usize,
    };
    // A span (in exponent fields per factor, so twice that in products) from
    // inside one window to past it, around a random centre.
    let span = match random.next() % 4 {
        0 => random.next() % 8,
        1 => 60 + random.next() % 80,
        2 => 120 + random.next() % 30,
        _ => random.next() % fields,
    };
    let centre = random.next() % fields;
    let top = (1_u64 << (exponent_bits + fraction_bits)) - 1;
    let maximal = random.next().is_multiple_of(5);
    (0..length)
        .map(|_| {
            let field = (centre + random.next() % (span + 1)).saturating_sub(span / 2);
            let field = field.min(fields - 1);
            let mut bits = encoding(random, exponent_bits, fraction_bits, field);
            if maximal {
                // All-ones significands, one sign: the carries climb.
                bits |= (1 << fraction_bits) - 1;
                bits &= top;
            }
            match random.next() % 40 {
                0 => bits & (1 << (exponent_bits + fraction_bits)),
                1 => bits & ((1 << fraction_bits) - 1),
                2 => (fields << fraction_bits) | (random.next() & 1),
                3 => encoding(random, exponent_bits, fraction_bits, fields - 1),
                _ => bits,
            }
        })
        .collect()
}

#[test]
fn the_window_agrees_with_the_full_accumulator() {
    let mut random = Random(0x0316_3160);
    for _ in 0..12_000 {
        let left = window_case(&mut random, 11, 52);
        let mut right = window_case(&mut random, 11, 52);
        right.resize(left.len(), 0x3FF0_0000_0000_0000);
        let (left, right): (Vec<f64>, Vec<f64>) = (
            left.into_iter().map(f64::from_bits).collect(),
            right.into_iter().map(f64::from_bits).collect(),
        );
        let windowed = exact64_with::<true>(&left, &right);
        let full = exact64_with::<false>(&left, &right);
        assert!(
            windowed.to_bits() == full.to_bits() || (windowed.is_nan() && full.is_nan()),
            "{left:?}·{right:?}: {windowed:e} against {full:e}"
        );
        let windowed = exact_sum64_with::<true>(&left);
        let full = exact_sum64_with::<false>(&left);
        assert!(
            windowed.to_bits() == full.to_bits() || (windowed.is_nan() && full.is_nan()),
            "Σ{left:?}: {windowed:e} against {full:e}"
        );
    }
    for _ in 0..12_000 {
        let left = window_case(&mut random, 8, 23);
        let mut right = window_case(&mut random, 8, 23);
        right.resize(left.len(), 0x3F80_0000);
        let decode = |bits: Vec<u64>| -> Vec<f32> {
            bits.into_iter()
                .map(|bits| f32::from_bits(u32::try_from(bits).expect("binary32")))
                .collect()
        };
        let (left, right) = (decode(left), decode(right));
        let windowed = exact32_with::<true>(&left, &right);
        let full = exact32_with::<false>(&left, &right);
        assert!(
            windowed.to_bits() == full.to_bits() || (windowed.is_nan() && full.is_nan()),
            "{left:?}·{right:?}: {windowed:e} against {full:e}"
        );
        let windowed = exact_sum32_with::<true>(&left);
        let full = exact_sum32_with::<false>(&left);
        assert!(
            windowed.to_bits() == full.to_bits() || (windowed.is_nan() && full.is_nan()),
            "Σ{left:?}: {windowed:e} against {full:e}"
        );
    }
    for _ in 0..12_000 {
        let left = window_case(&mut random, 8, 7);
        let mut right = window_case(&mut random, 8, 7);
        right.resize(left.len(), 0x3F80);
        let narrow = |bits: Vec<u64>| -> Vec<u16> {
            bits.into_iter()
                .map(|bits| u16::try_from(bits).expect("bfloat16"))
                .collect()
        };
        let (left, right) = (narrow(left), narrow(right));
        // bfloat16 has a NaN payload per encoding; the accumulator returns
        // the one canonical NaN, so the bits compare directly.
        assert_eq!(
            exact_bf16_with::<true>(&left, &right),
            exact_bf16_with::<false>(&left, &right),
            "{left:x?}·{right:x?}"
        );
        assert_eq!(
            exact_sum_bf16_with::<true>(&left),
            exact_sum_bf16_with::<false>(&left),
            "Σ{left:x?}"
        );
    }
}

#[test]
fn window_edges_rebase_and_spill() {
    // Pairs of products `2^i` and `±2^j` for every distance across the
    // window: inside it, at its edge (a rebase moves it) and past it (the
    // full accumulator takes over), in both orders and with a third term at
    // either end.
    let ones = [1.0; 3];
    for i in [-1074, -1000, -600, -1, 0, 1, 52, 53, 500, 1000, 1023] {
        for distance in 0..420 {
            let j = i - distance;
            if j < -1074 {
                break;
            }
            let (a, b) = (2.0_f64.powi(i), 2.0_f64.powi(j));
            for left in [
                [a, b, 0.0],
                [b, a, 0.0],
                [a, -b, b],
                [b, -a, a],
                [a, 3.0 * b, -a],
                [-b, a, a],
            ] {
                assert_eq!(
                    exact64_with::<true>(&left, &ones).to_bits(),
                    exact64_with::<false>(&left, &ones).to_bits(),
                    "{left:?}"
                );
                assert_eq!(
                    exact_sum64_with::<true>(&left).to_bits(),
                    exact_sum64_with::<false>(&left).to_bits(),
                    "Σ{left:?}"
                );
            }
        }
    }
    // Products far apart through the factors: `x·x` and `y·y`.
    for distance in [0, 100, 120, 127, 128, 129, 140, 200, 500, 1000] {
        let x = 2.0_f64.powi(500);
        let y = 2.0_f64.powi(500 - distance);
        let left = [x, y, -x, 1.5];
        let right = [x, y, x, 1.0];
        assert_eq!(
            exact64_with::<true>(&left, &right).to_bits(),
            exact64_with::<false>(&left, &right).to_bits(),
            "{left:?}·{right:?}"
        );
    }
}

#[test]
fn carries_at_the_window_top() {
    // `(2^53 - 1)²·2^k` many times, one sign: the carries fill the headroom
    // above the top piece. Then the same with an opposite-signed tail.
    let big = f64::from_bits(0x433F_FFFF_FFFF_FFFF);
    for length in [1, 2, 3, 15, 16, 17, 255, 256, 257, 4097] {
        let left = vec![big; length];
        assert_eq!(
            exact64_with::<true>(&left, &left).to_bits(),
            exact64_with::<false>(&left, &left).to_bits(),
            "{length}"
        );
        let mut mixed = left.clone();
        mixed.push(-big * 2.0_f64.powi(-60));
        let right = vec![big; mixed.len()];
        assert_eq!(
            exact64_with::<true>(&mixed, &right).to_bits(),
            exact64_with::<false>(&mixed, &right).to_bits(),
            "{length}"
        );
        let values = vec![f64::MAX; length];
        assert_eq!(
            exact_sum64_with::<true>(&values).to_bits(),
            exact_sum64_with::<false>(&values).to_bits(),
            "{length}"
        );
    }
}

// --- the error-free replay --------------------------------------------------

/// Small integers, so that most sums are exact: zeros, cancellations against
/// `2^53`, and products that underflow.
fn integer_case(random: &mut Random, length: usize) -> (Vec<f64>, Vec<f64>) {
    let small = |random: &mut Random| (random.next() % 9) as f64 - 4.0;
    let mut left: Vec<f64> = (0..length).map(|_| small(random)).collect();
    let mut right: Vec<f64> = (0..length).map(|_| small(random)).collect();
    match random.next() % 6 {
        0 if length >= 2 => {
            // An exact zero total: `a·b - b·a`.
            right[length - 1] = 0.0;
            let partial: f64 = left.iter().zip(&right).map(|(a, b)| a * b).sum();
            if left[length - 1] != 0.0 {
                right[length - 1] = -partial / left[length - 1];
            }
        }
        1 if length >= 3 => {
            let big = 2.0_f64.powi(53 + (random.next() % 3) as i32);
            left[0] = big;
            right[0] = 1.0;
            left[length - 1] = -big;
            right[length - 1] = 1.0;
        }
        2 => {
            left[0] = 1.0e-300 * (1.0 + (random.next() % 4) as f64);
            right[0] = if random.next() & 1 == 0 {
                1.0e-300
            } else {
                -1.0e-30
            };
        }
        3 => {
            for value in &mut left {
                if random.next().is_multiple_of(3) {
                    *value = -0.0;
                }
            }
        }
        _ => {}
    }
    (left, right)
}

#[test]
fn the_replay_agrees_with_the_accumulator() {
    let mut random = Random(0x0316_7e91);
    let mut certified = 0;
    for case in 0..40_000 {
        let length = 1 + case % 20;
        let (left, right) = integer_case(&mut random, length);
        let exact = exact64_with::<false>(&left, &right);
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
        certified += usize::from(binary64::certified_dot(&left, &right).is_some());
        if let Some(result) = binary64::sum(&left) {
            assert_eq!(result.to_bits(), exact_sum64_with::<false>(&left).to_bits());
        }
        let (left, right): (Vec<f32>, Vec<f32>) = (
            left.iter().map(|&value| value as f32).collect(),
            right.iter().map(|&value| value as f32).collect(),
        );
        let exact = exact32_with::<false>(&left, &right);
        if let Some(result) = binary32::certified_dot(&left, &right) {
            assert_eq!(result.to_bits(), exact.to_bits(), "{left:?}·{right:?}");
        }
        if let Some(result) = binary32::sum(&left) {
            assert_eq!(result.to_bits(), exact_sum32_with::<false>(&left).to_bits());
        }
    }
    // Everything but the underflowing products (a sixth of the cases) is
    // placed without the accumulator; with fused residuals the bound also
    // places those whose total is ordinary.
    assert!(certified >= 30_000, "{certified}");
}

#[test]
fn short_exact_rows_take_the_fast_path() {
    for length in 1..=16 {
        // `[1, 2, …]·[n, 0, …, 0, -1]` is an exact `+0`.
        let left: Vec<f64> = (1..=length).map(|value| value as f64).collect();
        let mut right = vec![0.0; length];
        right[0] = length as f64;
        right[length - 1] -= 1.0;
        let zero = 0.0_f64.to_bits();
        assert_eq!(
            binary64::certified_dot(&left, &right).map(f64::to_bits),
            Some(zero)
        );
        #[cfg(feature = "std")]
        assert_eq!(
            binary64::certified_dot_with::<true>(&left, &right).map(f64::to_bits),
            Some(zero)
        );
        assert_eq!(
            binary64::certified_dot_with::<false>(&left, &right).map(f64::to_bits),
            Some(zero)
        );
        let narrow =
            |values: &[f64]| -> Vec<f32> { values.iter().map(|&value| value as f32).collect() };
        assert_eq!(
            binary32::certified_dot(&narrow(&left), &narrow(&right)).map(f32::to_bits),
            Some(0.0_f32.to_bits())
        );
        // `[2^p, 1, -2^p, 2, 3, …]·[1, …]` keeps its residual; its tail is
        // not zero, so it replays up to 8 terms.
        if (3..=8).contains(&length) {
            let mut left = vec![2.0_f64.powi(53), 1.0, -(2.0_f64.powi(53))];
            left.extend((3..length).map(|value| value as f64 - 1.0));
            let ones = vec![1.0; length];
            let expected = 1.0 + (3..length).map(|value| value as f64 - 1.0).sum::<f64>();
            assert_eq!(binary64::certified_dot(&left, &ones), Some(expected));
            let mut left = vec![2.0_f32.powi(24), 1.0, -(2.0_f32.powi(24))];
            left.extend((3..length).map(|value| value as f32 - 1.0));
            let ones = vec![1.0; length];
            assert_eq!(binary32::certified_dot(&left, &ones), Some(expected as f32));
            assert_eq!(binary32::sum(&left), Some(expected as f32));
        }
    }
    // A product that underflows to zero is not an exact zero: the
    // accumulator decides its sign.
    let tiny = [1.0e-300, 1.0, 1.0];
    let other = [-1.0e-300, 0.0, 0.0];
    #[cfg(feature = "std")]
    assert_eq!(binary64::certified_dot_with::<true>(&tiny, &other), None);
    assert_eq!(binary64::certified_dot_with::<false>(&tiny, &other), None);
    assert_eq!(exact64(&tiny, &other).to_bits(), (-0.0_f64).to_bits());
}

#[test]
fn binary32_totals_below_the_least_subnormal_keep_their_sign() {
    // `1e-30·1e-30` is exact in `f64` and rounds to a zero of its sign.
    for (left, right) in [
        (vec![1.0e-30_f32], vec![1.0e-30_f32]),
        (vec![1.0e-30, 1.0, 2.0], vec![-1.0e-30, 0.0, 0.0]),
        (vec![1.0e-30, -1.0e-30], vec![1.0e-30, 2.0e-30]),
        (vec![1.0e-20, -1.0e-20], vec![1.0e-20, 1.0e-20]),
    ] {
        let exact = exact32_with::<false>(&left, &right);
        assert_eq!(
            binary32::certified_dot(&left, &right).map(f32::to_bits),
            Some(exact.to_bits()),
            "{left:?}·{right:?}"
        );
    }
    // Totals below half the least subnormal whose rounded sum is near the
    // bound: a negative exact total must keep `-0` (review of #367).
    let mut sparse_left = vec![0.0_f32; 17];
    let mut sparse_right = vec![0.0_f32; 17];
    sparse_left[0] = 2.0_f32.powi(-55);
    sparse_right[0] = 2.0_f32.powi(-55);
    sparse_left[8] = 2.0_f32.powi(-100);
    sparse_right[8] = -(2.0_f32.powi(-100));
    sparse_left[16] = 2.0_f32.powi(-55);
    sparse_right[16] = -(2.0_f32.powi(-55));
    let fuzzed = (
        [0x8000_0000_u32, 0xa1e0_0000, 0x89c0_0000, 0x21e0_0000]
            .map(f32::from_bits)
            .to_vec(),
        [0xbf80_0000_u32, 0x2100_0000, 0x0980_0000, 0x2100_0000]
            .map(f32::from_bits)
            .to_vec(),
    );
    for (left, right) in [(sparse_left, sparse_right), fuzzed] {
        let exact = exact32_with::<false>(&left, &right);
        assert_eq!(exact.to_bits(), (-0.0_f32).to_bits(), "{left:?}·{right:?}");
        if let Some(result) = binary32::certified_dot(&left, &right) {
            assert_eq!(result.to_bits(), exact.to_bits(), "{left:?}·{right:?}");
        }
        assert_eq!(
            <f32 as crate::RealElement>::fused_dot(&left, &right).to_bits(),
            exact.to_bits()
        );
    }
    let mut random = Random(0x0316_0150);
    for _ in 0..20_000 {
        let length = 1 + (random.next() % 6) as usize;
        let tiny = |random: &mut Random| {
            let exponent = -(60 + (random.next() % 90) as i32);
            let value = (1.0 + (random.next() % 1024) as f32 / 1024.0) * 2.0_f32.powi(exponent / 2);
            if random.next() & 1 == 0 {
                value
            } else {
                -value
            }
        };
        let left: Vec<f32> = (0..length).map(|_| tiny(&mut random)).collect();
        let right: Vec<f32> = (0..length).map(|_| tiny(&mut random)).collect();
        let exact = exact32_with::<false>(&left, &right);
        if let Some(result) = binary32::certified_dot(&left, &right) {
            assert_eq!(result.to_bits(), exact.to_bits(), "{left:?}·{right:?}");
        }
    }
}

/// `|x - value - tail| ≤ bound`, checked through the accumulator: the
/// residual `x - value - tail` rounded once is at most `bound` in magnitude
/// whenever the exact residual is (rounding is monotone and `bound` is a
/// float).
fn within64(left: &[f64], right: &[f64], (value, tail, bound): (f64, f64, f64)) -> bool {
    let mut extended_left = left.to_vec();
    let mut extended_right = right.to_vec();
    extended_left.extend([value, tail]);
    extended_right.extend([-1.0, -1.0]);
    exact64(&extended_left, &extended_right).abs() <= bound
}

#[test]
fn binary64_compensated_parts_bound_the_exact_value() {
    let mut tight = 0_usize;
    for (case, (left, right)) in cases(0xC0DE, 20_000).enumerate() {
        for parts in [
            binary64::compensated_dot_with::<false>(&left, &right),
            #[cfg(feature = "std")]
            binary64::compensated_dot_with::<true>(&left, &right),
            binary64::compensated_dot(&left, &right),
        ]
        .into_iter()
        .flatten()
        {
            assert!(
                within64(&left, &right, parts),
                "{left:?}·{right:?}: {parts:?}"
            );
            // `value` is the double-word's rounded head.
            assert_eq!(parts.0, parts.0 + parts.1, "{left:?}·{right:?}: {parts:?}");
        }
        if case % 5 == 0 {
            if let Some((value, _, bound)) = binary64::compensated_dot(&left, &right) {
                // Ordinary data: the bound is far below an ulp of the value.
                tight += usize::from(bound <= value.abs() * f64::EPSILON * f64::EPSILON * 1e6);
            }
        }
    }
    assert!(tight >= 3_900, "{tight}");
}

#[test]
fn binary32_compensated_parts_bound_the_exact_value() {
    for (left, right) in cases(0xC0D3, 20_000) {
        let narrow =
            |values: &[f64]| -> Vec<f32> { values.iter().map(|&value| value as f32).collect() };
        let (left, right) = (narrow(&left), narrow(&right));
        if let Some((value, tail, bound)) = binary32::compensated_dot(&left, &right) {
            let mut extended_left = left.clone();
            let mut extended_right = right.clone();
            extended_left.extend([value, tail]);
            extended_right.extend([-1.0, -1.0]);
            assert!(
                exact32(&extended_left, &extended_right).abs() <= bound,
                "{left:?}·{right:?}: {value:?} {tail:?} {bound:?}"
            );
        }
    }
}

/// The remainder kernel is the accumulator over the row extended by
/// `subtrahend·(-1)`, bit for bit, for the rounded dot and for other values.
#[test]
fn exact_remainder_matches_the_extended_row() {
    const DIGITS: usize = dot_digits(11, 52);
    const PIECES: usize = dot_pieces(52);
    for (case, (left, right)) in cases(0xBEEF, 4_000).enumerate() {
        let value = exact64(&left, &right);
        if !value.is_finite() {
            continue;
        }
        for subtrahend in [value, value * 0.75, -value, 1.0, 0.0] {
            let remainder = f64::from_bits(exact_dot_remainder::<
                Ieee,
                11,
                52,
                DIGITS,
                PIECES,
                { window_digits(DIGITS, PIECES) },
                f64,
            >(
                &left, &right, subtrahend.to_bits(), f64::to_bits
            ));
            let mut extended_left = left.clone();
            let mut extended_right = right.clone();
            extended_left.push(subtrahend);
            extended_right.push(-1.0);
            let expected = exact64_with::<false>(&extended_left, &extended_right);
            // Exact zeros differ only in sign conventions, which the callers
            // never rely on.
            if expected != 0.0 || remainder != 0.0 {
                assert_eq!(
                    remainder.to_bits(),
                    expected.to_bits(),
                    "case {case}: {subtrahend}"
                );
            }
        }
    }
}

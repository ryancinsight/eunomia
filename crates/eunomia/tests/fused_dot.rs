//! Contract for [`RealElement::fused_dot`] and [`RealElement::fused_sum`]
//! (#316): the exact sum of the products, rounded once.
//!
//! Two independent oracles: exact-rational fixtures generated offline with
//! `fractions.Fraction` (`scripts/generate_fused_dot_fixtures.py`), and a
//! test-only big-integer oracle ([`oracle`]) for randomized differential
//! testing. Neither shares code with the crate, and the fixtures check the
//! big-integer oracle too.

#[path = "fused_dot/fixtures.rs"]
mod fixtures;
#[path = "fused_dot/oracle.rs"]
mod oracle;

use eunomia::{Bf16, RealElement, F16, F32, F64, F8, I32};
use oracle::{Format, BFLOAT16, BINARY32, BINARY64, FLOAT8, HALF};

/// An element type under test with its encoding.
trait Element: RealElement + Copy + core::fmt::Debug {
    const FORMAT: Format;
    fn from_encoding(bits: u64) -> Self;
    fn encoding(self) -> u64;
}

macro_rules! element {
    ($ty:ty, $format:expr, $bits:ty, |$v:ident| $encode:expr, |$b:ident| $decode:expr) => {
        impl Element for $ty {
            const FORMAT: Format = $format;
            fn from_encoding($b: u64) -> Self {
                let $b = <$bits>::try_from($b).expect("encoding fits");
                $decode
            }
            fn encoding(self) -> u64 {
                let $v = self;
                u64::from($encode)
            }
        }
    };
}

element!(f64, BINARY64, u64, |v| v.to_bits(), |b| f64::from_bits(b));
element!(f32, BINARY32, u32, |v| v.to_bits(), |b| f32::from_bits(b));
element!(F64, BINARY64, u64, |v| v.0.to_bits(), |b| F64(
    f64::from_bits(b)
));
element!(F32, BINARY32, u32, |v| v.0.to_bits(), |b| F32(
    f32::from_bits(b)
));
element!(Bf16, BFLOAT16, u16, |v| v.0, |b| Bf16(b));
element!(F16, HALF, u16, |v| v.0, |b| F16(b));
element!(F8, FLOAT8, u8, |v| v.0, |b| F8(b));

fn decode<T: Element>(bits: &[u64]) -> Vec<T> {
    bits.iter().map(|&bits| T::from_encoding(bits)).collect()
}

/// Assert `fused_dot` (and the oracle) against an expected encoding; NaN
/// results compare as NaN, every other result bit for bit.
fn check_dot<T: Element>(left: &[u64], right: &[u64], expected: u64) {
    let got = T::fused_dot(&decode::<T>(left), &decode::<T>(right)).encoding();
    let format = T::FORMAT;
    if format.is_nan(expected) {
        assert!(
            format.is_nan(got),
            "{left:x?}·{right:x?}: {got:#x} is not NaN"
        );
    } else {
        assert_eq!(
            got,
            expected,
            "{}: {left:x?}·{right:x?}",
            core::any::type_name::<T>()
        );
    }
}

fn check_sum<T: Element>(values: &[u64], expected: u64) {
    let got = T::fused_sum(&decode::<T>(values)).encoding();
    let format = T::FORMAT;
    if format.is_nan(expected) {
        assert!(format.is_nan(got), "{values:x?}: {got:#x} is not NaN");
    } else {
        assert_eq!(
            got,
            expected,
            "{}: Σ{values:x?}",
            core::any::type_name::<T>()
        );
    }
}

fn widen<B: Copy + Into<u64>>(bits: &[B]) -> Vec<u64> {
    bits.iter().map(|&bits| bits.into()).collect()
}

/// Every fixture through the crate and the big-integer oracle.
fn run_fixtures<T: Element, B: Copy + Into<u64>>(dots: &[(&[B], &[B], B)], sums: &[(&[B], B)]) {
    for &(left, right, expected) in dots {
        let (left, right, expected) = (widen(left), widen(right), expected.into());
        let oracle = T::FORMAT.dot(&left, &right);
        if T::FORMAT.is_nan(expected) {
            assert!(T::FORMAT.is_nan(oracle));
        } else {
            assert_eq!(oracle, expected, "oracle: {left:x?}·{right:x?}");
        }
        check_dot::<T>(&left, &right, expected);
    }
    for &(values, expected) in sums {
        let (values, expected) = (widen(values), expected.into());
        let oracle = T::FORMAT.sum(&values);
        if !T::FORMAT.is_nan(expected) {
            assert_eq!(oracle, expected, "oracle: Σ{values:x?}");
        }
        check_sum::<T>(&values, expected);
    }
}

#[test]
fn binary64_matches_rational_fixtures() {
    run_fixtures::<f64, u64>(fixtures::BINARY64_DOT, fixtures::BINARY64_SUM);
    run_fixtures::<F64, u64>(fixtures::BINARY64_DOT, fixtures::BINARY64_SUM);
}

#[test]
fn binary32_matches_rational_fixtures() {
    run_fixtures::<f32, u32>(fixtures::BINARY32_DOT, fixtures::BINARY32_SUM);
    run_fixtures::<F32, u32>(fixtures::BINARY32_DOT, fixtures::BINARY32_SUM);
}

#[test]
fn reduced_formats_match_rational_fixtures() {
    run_fixtures::<Bf16, u16>(fixtures::BFLOAT16_DOT, fixtures::BFLOAT16_SUM);
    run_fixtures::<F16, u16>(fixtures::HALF_DOT, fixtures::HALF_SUM);
    run_fixtures::<F8, u8>(fixtures::FLOAT8_DOT, fixtures::FLOAT8_SUM);
}

#[test]
fn issue_316_cancellation_keeps_the_one() {
    let big = 2.0_f64.powi(53);
    let (jacobian, column) = ([big, 1.0, -big], [1.0, 1.0, 1.0]);
    let naive: f64 = jacobian.iter().zip(&column).map(|(a, b)| a * b).sum();
    assert_eq!(naive, 0.0);
    assert_eq!(f64::fused_dot(&jacobian, &column), 1.0);
    assert_eq!(f64::fused_sum(&jacobian), 1.0);
    let wrapped = jacobian.map(F64);
    assert_eq!(F64::fused_dot(&wrapped, &column.map(F64)), F64(1.0));

    let big = 2.0_f32.powi(24);
    let (jacobian, column) = ([big, 1.0, -big], [1.0_f32, 1.0, 1.0]);
    let naive: f32 = jacobian.iter().zip(&column).map(|(a, b)| a * b).sum();
    assert_eq!(naive, 0.0);
    assert_eq!(f32::fused_dot(&jacobian, &column), 1.0);
    assert_eq!(f32::fused_sum(&jacobian), 1.0);
    assert_eq!(
        F32::fused_dot(&jacobian.map(F32), &column.map(F32)),
        F32(1.0)
    );
}

/// Gram and cross-covariance entries `J·Σ·Lᵀ` for a Jacobian with a
/// cancelling row: each entry is one `fused_dot` over the flattened sums.
#[test]
fn gram_and_cross_covariance_entries_are_exact() {
    let big = 2.0_f64.powi(53);
    let jacobian = [[big, 1.0, -big], [1.0, 1.0, 1.0], [3.0, -1.0, 0.5]];
    let lower = [[1.0, 0.0, 0.0], [0.5, 2.0, 0.0], [1.0, 1.0, 1.0]];
    // (J Lᵀ)ᵢⱼ = Σₖ J[i][k]·L[j][k]; Gram (J Jᵀ)ᵢⱼ likewise.
    for (i, row) in jacobian.iter().enumerate() {
        for (j, other) in lower.iter().enumerate() {
            let got = f64::fused_dot(row, other);
            let expected = BINARY64.dot(&row.map(f64::to_bits), &other.map(f64::to_bits));
            assert_eq!(got.to_bits(), expected, "J Lᵀ ({i}, {j})");
        }
        for (j, other) in jacobian.iter().enumerate() {
            let got = f64::fused_dot(row, other);
            let expected = BINARY64.dot(&row.map(f64::to_bits), &other.map(f64::to_bits));
            assert_eq!(got.to_bits(), expected, "J Jᵀ ({i}, {j})");
        }
    }
    assert_eq!(f64::fused_dot(&jacobian[0], &jacobian[1]), 1.0);
    assert_eq!(f64::fused_dot(&jacobian[0], &lower[2]), 1.0);
    // L Σ Lᵀ with Σ = diag(1, 2⁻⁶⁰, 1) flattened into one sum of products.
    let (row, sigma) = ([big, 1.0, -big], [1.0, 2.0_f64.powi(-60), 1.0]);
    let weighted: Vec<f64> = row.iter().zip(&sigma).map(|(r, s)| r * s).collect();
    assert_eq!(
        f64::fused_dot(&weighted, &row),
        2.0 * big * big + 2.0_f64.powi(-60)
    );
}

#[test]
fn overflowing_products_that_cancel_are_recovered() {
    let m = f64::MAX;
    assert_eq!(f64::fused_dot(&[m, -m, 0.5], &[2.0, 2.0, 3.0]), 1.5);
    assert_eq!(f64::fused_dot(&[m, m, -m], &[4.0, 4.0, 8.0]), 0.0);
    assert_eq!(f64::fused_sum(&[m, m, -m]), m);
    assert_eq!(f64::fused_dot(&[m, m], &[1.0, 1.0]), f64::INFINITY);
    assert_eq!(f64::fused_dot(&[m, m], &[-1.0, -1.0]), f64::NEG_INFINITY);
    let m32 = f32::MAX;
    assert_eq!(f32::fused_dot(&[m32, -m32, 0.5], &[2.0, 2.0, 3.0]), 1.5);
    assert_eq!(f32::fused_sum(&[m32, m32, -m32]), m32);
    // A format without an infinity saturates.
    // `F8` reserves its top exponent for NaN: 0x77 is its largest value, 240.
    let largest = F8(0x77);
    assert_eq!(F8::fused_sum(&[largest, largest]).0, 0x77);
    assert_eq!(
        F8::fused_dot(&[largest, largest], &[largest, F8(0xF7)]).0,
        0x00
    );
    assert_eq!(
        F8::fused_dot(&[largest, F8(0x08)], &[largest, F8(0xB8)]).0,
        0x77
    );
}

#[test]
fn subnormal_totals_are_rounded_once() {
    let least = f64::from_bits(1);
    // Products below the least subnormal that sum to it.
    assert_eq!(f64::fused_dot(&[least, least], &[0.5, 0.5]), least);
    // Each product alone rounds to zero (a tie to even), the pair does not.
    assert_eq!(least * 0.5, 0.0);
    // 3·2⁻¹⁰⁷⁶ = 0.75·least: rounds up to least.
    assert_eq!(
        f64::fused_dot(&[least, least, least], &[0.25, 0.25, 0.25]),
        least
    );
    // A tie at half the least subnormal goes to even zero, keeping the sign.
    assert_eq!(
        f64::fused_dot(&[least], &[-0.5]).to_bits(),
        (-0.0_f64).to_bits()
    );
    // Squares of 2⁻⁵⁰⁰ cancel down to a subnormal remainder,
    // (2⁻⁵¹ + 2⁻¹⁰⁴)·2⁻¹⁰⁰⁰, whose low bit lies below the least subnormal.
    let small = 2.0_f64.powi(-500);
    let odd = small * (1.0 + f64::EPSILON);
    let expected = BINARY64.dot(
        &[odd.to_bits(), (-small).to_bits()],
        &[odd.to_bits(), small.to_bits()],
    );
    assert_eq!(
        f64::fused_dot(&[odd, -small], &[odd, small]).to_bits(),
        expected
    );
    assert!(f64::from_bits(expected) != 0.0 && !f64::from_bits(expected).is_normal());
    let least32 = f32::from_bits(1);
    assert_eq!(f32::fused_dot(&[least32, least32], &[0.5, 0.5]), least32);
    assert_eq!(f32::fused_sum(&[least32, -least32, least32]), least32);
}

#[test]
fn huge_dynamic_range_is_exact() {
    let (up, down) = (2.0_f64.powi(1000), 2.0_f64.powi(-1000));
    assert_eq!(f64::fused_dot(&[up, down, -up], &[down, up, down]), 1.0);
    assert_eq!(
        f64::fused_dot(&[up, 1.0, -up], &[up, 2.0_f64.powi(-1074), up]),
        2.0_f64.powi(-1074)
    );
    assert_eq!(
        f64::fused_sum(&[up, 2.0_f64.powi(-1074), -up]),
        2.0_f64.powi(-1074)
    );
    assert_eq!(f64::fused_sum(&[1.0e308, 1.0, -1.0e308]), 1.0);
}

#[test]
fn signed_zero_rule() {
    let (p, n) = (0.0_f64, -0.0_f64);
    let bits = |value: f64| value.to_bits();
    // Exact zero: -0 only when every product is a negative zero.
    assert_eq!(bits(f64::fused_dot(&[n], &[1.0])), bits(n));
    assert_eq!(bits(f64::fused_dot(&[n, p], &[1.0, -1.0])), bits(n));
    assert_eq!(bits(f64::fused_dot(&[n, p], &[1.0, 1.0])), bits(p));
    assert_eq!(bits(f64::fused_dot(&[p, p], &[p, n])), bits(p));
    assert_eq!(bits(f64::fused_dot(&[n, n], &[p, p])), bits(n));
    // Cancellation of nonzero terms is +0, also among negative zeros.
    assert_eq!(bits(f64::fused_dot(&[n, 1.0, -1.0], &[1.0; 3])), bits(p));
    assert_eq!(bits(f64::fused_dot(&[-1.0, 1.0], &[1.0, 1.0])), bits(p));
    // Empty is +0.
    assert_eq!(bits(f64::fused_dot(&[], &[])), bits(p));
    assert_eq!(bits(f64::fused_sum(&[])), bits(p));
    assert_eq!(bits(f64::fused_sum(&[n, n])), bits(n));
    assert_eq!(bits(f64::fused_sum(&[n, p])), bits(p));
    // A nonzero total that rounds to zero keeps its sign, also when every
    // product underflows on its own.
    assert_eq!(
        bits(f64::fused_dot(
            &[1.0e-200, 1.0e-300],
            &[-1.0e-200, 1.0e-300]
        )),
        bits(n)
    );
    assert_eq!(
        bits(f64::fused_dot(&[1.0e-200; 4], &[1.0e-200; 4])),
        bits(p)
    );
    assert_eq!(
        bits(f64::fused_sum(&[f64::from_bits(1), -f64::from_bits(2)])),
        (-f64::from_bits(1)).to_bits()
    );
    let least = f64::from_bits(1);
    assert_eq!(bits(f64::fused_dot(&[least], &[-0.25])), bits(n));
    assert_eq!(bits(f64::fused_dot(&[least, n], &[0.25, 1.0])), bits(p));
    for format_case in [(n, 1.0_f32), (0.0, -1.0)] {
        let (a, b) = (format_case.0 as f32, format_case.1);
        assert_eq!(f32::fused_dot(&[a], &[b]).to_bits(), (a * b).to_bits());
    }
    assert_eq!(f32::fused_sum(&[]).to_bits(), 0);
    assert_eq!(
        f32::fused_sum(&[-0.0, -0.0]).to_bits(),
        (-0.0_f32).to_bits()
    );
}

#[test]
fn special_values_follow_ieee() {
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    assert!(f64::fused_dot(&[nan, 1.0], &[1.0, 1.0]).is_nan());
    assert!(f64::fused_dot(&[inf, 1.0], &[0.0, 1.0]).is_nan());
    assert!(f64::fused_dot(&[0.0], &[-inf]).is_nan());
    assert!(f64::fused_dot(&[inf, inf], &[1.0, -1.0]).is_nan());
    assert!(f64::fused_sum(&[inf, -inf]).is_nan());
    assert_eq!(f64::fused_dot(&[inf, f64::MAX], &[-2.0, -2.0]), -inf);
    assert_eq!(f64::fused_dot(&[inf, inf], &[1.0, 2.0]), inf);
    assert_eq!(f64::fused_sum(&[f64::MAX, inf, -f64::MAX]), inf);
    assert_eq!(
        f32::fused_dot(&[f32::INFINITY], &[f32::MIN_POSITIVE]),
        f32::INFINITY
    );
    assert!(f32::fused_sum(&[f32::INFINITY, f32::NAN]).is_nan());
    assert_eq!(F8::fused_dot(&[F8(0x7F)], &[F8(0x38)]).0 & 0x7F, 0x7F);
}

#[test]
#[should_panic(expected = "equal lengths")]
fn length_mismatch_panics() {
    let _ = f64::fused_dot(&[1.0, 2.0], &[1.0]);
}

#[test]
#[should_panic(expected = "equal lengths")]
fn length_mismatch_panics_for_wrappers() {
    let _ = F32::fused_dot(&[F32(1.0)], &[]);
}

#[test]
fn integer_formats_wrap() {
    assert_eq!(
        i32::fused_dot(&[i32::MAX, 2, -3], &[2, i32::MAX, 5]),
        i32::MAX.wrapping_mul(2).wrapping_mul(2).wrapping_sub(15)
    );
    assert_eq!(u8::fused_sum(&[200, 100, 1]), 45);
    assert_eq!(I32::fused_sum(&[I32(i32::MAX), I32(1)]), I32(i32::MIN));
    assert_eq!(i64::fused_dot(&[], &[]), 0);
}

#[test]
fn agrees_with_the_two_product_kernel() {
    let mut random = Random::new(7);
    for _ in 0..3_000 {
        let values: [f64; 5] = core::array::from_fn(|_| random.wide_f64(60));
        let [a, b, c, d, e] = values;
        let expected = f64::fused_product_sum([a, c], [b, d], e);
        let got = f64::fused_dot(&[a, c, e], &[b, d, 1.0]);
        assert_eq!(got.to_bits(), expected.to_bits(), "{values:?}");
        let values: [f32; 5] = core::array::from_fn(|_| random.wide_f64(30) as f32);
        let [a, b, c, d, e] = values;
        let expected = f32::fused_product_sum([a, c], [b, d], e);
        assert_eq!(
            f32::fused_dot(&[a, c, e], &[b, d, 1.0]).to_bits(),
            expected.to_bits()
        );
    }
}

#[test]
fn sum_is_the_dot_product_with_ones() {
    let mut random = Random::new(11);
    for length in 0..80 {
        let values: Vec<f64> = (0..length).map(|_| random.wide_f64(80)).collect();
        let ones = vec![1.0; length];
        assert_eq!(
            f64::fused_sum(&values).to_bits(),
            f64::fused_dot(&values, &ones).to_bits()
        );
        let values: Vec<f32> = values.iter().map(|&v| v as f32).collect();
        let ones = vec![1.0_f32; length];
        assert_eq!(
            f32::fused_sum(&values).to_bits(),
            f32::fused_dot(&values, &ones).to_bits()
        );
    }
}

/// Every permutation of small ill-conditioned inputs gives the same bits.
#[test]
fn every_permutation_gives_the_same_bits() {
    let mut random = Random::new(3);
    for condition in [10, 40, 80, 150] {
        let (left, right) = gen_dot::<f64>(&mut random, 6, condition);
        let expected = BINARY64.dot(&encode(&left), &encode(&right));
        let mut order: Vec<usize> = (0..left.len()).collect();
        let mut count = 0;
        permute(&mut order, 0, &mut |order| {
            let a: Vec<f64> = order.iter().map(|&i| left[i]).collect();
            let b: Vec<f64> = order.iter().map(|&i| right[i]).collect();
            assert_eq!(f64::fused_dot(&a, &b).to_bits(), expected);
            let products: Vec<f64> = a.iter().map(|x| x * 2.0).collect();
            assert_eq!(
                f64::fused_sum(&products).to_bits(),
                BINARY64.sum(&encode(&products))
            );
            count += 1;
        });
        assert_eq!(count, 720);
        let (left, right) = gen_dot::<f32>(&mut random, 6, condition.min(60));
        let expected = BINARY32.dot(&encode(&left), &encode(&right));
        permute(&mut order, 0, &mut |order| {
            let a: Vec<f32> = order.iter().map(|&i| left[i]).collect();
            let b: Vec<f32> = order.iter().map(|&i| right[i]).collect();
            assert_eq!(u64::from(f32::fused_dot(&a, &b).to_bits()), expected);
        });
    }
}

/// Random shuffles of long inputs give the same bits.
#[test]
fn shuffles_of_long_inputs_give_the_same_bits() {
    let mut random = Random::new(5);
    for (length, condition) in [(300, 20), (300, 100), (1000, 200)] {
        let (mut left, mut right) = gen_dot::<f64>(&mut random, length, condition);
        let expected = BINARY64.dot(&encode(&left), &encode(&right));
        for _ in 0..10 {
            random.shuffle_pair(&mut left, &mut right);
            assert_eq!(f64::fused_dot(&left, &right).to_bits(), expected);
        }
        let (mut left, mut right) = gen_dot::<f32>(&mut random, length, condition.min(60));
        let expected = BINARY32.dot(&encode(&left), &encode(&right));
        for _ in 0..10 {
            random.shuffle_pair(&mut left, &mut right);
            assert_eq!(u64::from(f32::fused_dot(&left, &right).to_bits()), expected);
        }
    }
}

/// Randomized differential test against the big-integer oracle.
fn differential<T: Element>(seed: u64, cases: usize, max_length: usize) {
    let mut random = Random::new(seed);
    let format = T::FORMAT;
    for case in 0..cases {
        let length = random.below(max_length as u64 + 1) as usize;
        let (left, right) = match case % 6 {
            // Ordinary well-scaled data.
            0 => (
                random.encodings(format, length, 4),
                random.encodings(format, length, 4),
            ),
            // Ill-conditioned `GenDot` data.
            2 if format.fraction >= 23 => {
                let condition = 2 + random.below(u64::from(format.fraction) * 4) as u32;
                gen_dot_bits(&mut random, format, length.max(2), condition)
            }
            // Wide exponent ranges, overflow and underflow included.
            1 | 2 => (
                random.encodings(format, length, u32::MAX),
                random.encodings(format, length, u32::MAX),
            ),
            // Exact cancellation of a random subset, plus a small remainder.
            3 => {
                let (mut left, mut right) = (
                    random.encodings(format, length / 2, 30),
                    random.encodings(format, length / 2, 30),
                );
                for index in 0..left.len() {
                    if random.below(3) != 0 {
                        left.push(left[index] ^ format.sign_bit());
                        right.push(right[index]);
                    }
                }
                left.push(random.encodings(format, 1, 60)[0]);
                right.push(random.encodings(format, 1, 60)[0]);
                random.shuffle_pair(&mut left, &mut right);
                (left, right)
            }
            // Near ties: a representable value plus half an ulp, perturbed.
            4 => random.near_tie(format),
            // Zeros, signed zeros and special values mixed in.
            _ => {
                let mut left = random.encodings(format, length, 8);
                let mut right = random.encodings(format, length, 8);
                for value in left.iter_mut().chain(right.iter_mut()) {
                    *value = match random.below(12) {
                        0 => 0,
                        1 => format.sign_bit(),
                        2 => random.special(format),
                        _ => *value,
                    };
                }
                (left, right)
            }
        };
        let expected = format.dot(&left, &right);
        check_dot::<T>(&left, &right, expected);
        if case % 3 == 0 {
            check_sum::<T>(&left, format.sum(&left));
        }
    }
}

#[test]
fn binary64_matches_the_oracle_on_random_inputs() {
    differential::<f64>(0x0316_0064, 4_000, 48);
}

#[test]
fn binary32_matches_the_oracle_on_random_inputs() {
    differential::<f32>(0x0316_0032, 4_000, 48);
}

#[test]
fn wrappers_match_the_oracle_on_random_inputs() {
    differential::<F64>(0x0316_F064, 1_000, 32);
    differential::<F32>(0x0316_F032, 1_000, 32);
}

#[test]
fn reduced_formats_match_the_oracle_on_random_inputs() {
    differential::<Bf16>(0x0316_B016, 1_500, 24);
    differential::<F16>(0x0316_F016, 1_500, 24);
    differential::<F8>(0x0316_F008, 1_500, 24);
}

/// Short rows of short significands, the shape of first-order uncertainty
/// propagation: exact zeros and their signs, cancellations against the
/// format's precision, products that underflow next to exact ones, and spans
/// across the exact accumulator's narrow window. Every format, `n = 1..=8`.
fn short_rows<T: Element>(seed: u64, cases: usize) {
    let mut random = Random::new(seed);
    let format = T::FORMAT;
    let bias = (1_i32 << (format.exponent - 1)) - 1;
    for case in 0..cases {
        let length = 1 + case % 8;
        let precision = format.fraction.min(2);
        let mut left: Vec<u64> = (0..length)
            .map(|_| {
                let exponent = random_exponent(&mut random, 3);
                random.uniform(format, exponent, precision)
            })
            .collect();
        let mut right: Vec<u64> = (0..length)
            .map(|_| {
                let exponent = random_exponent(&mut random, 3);
                random.uniform(format, exponent, precision)
            })
            .collect();
        match case % 7 {
            // An exact cancellation: a term and its negation.
            0 if length >= 2 => {
                left[length - 1] = left[0] ^ format.sign_bit();
                right[length - 1] = right[0];
            }
            // `2^p` against `-2^p` around a small residual.
            1 if length >= 3 => {
                let big = random.uniform(format, (format.fraction as i32 + 1).min(bias), 0);
                left[0] = big;
                left[length - 1] = big ^ format.sign_bit();
                right[length - 1] = right[0];
            }
            // Zero factors and signed zeros.
            2 => {
                for value in &mut left {
                    match random.below(3) {
                        0 => *value = 0,
                        1 => *value = format.sign_bit(),
                        _ => {}
                    }
                }
            }
            // A product below the least subnormal next to exact ones.
            3 => {
                // Each factor below `2^((q_min - 2)/2)`, `q_min` the least
                // subnormal's exponent.
                let low = (1 - bias - format.fraction as i32) / 2 - 2;
                left[0] = random.uniform(format, low, precision);
                right[0] = random.uniform(format, low, precision);
                for value in right.iter_mut().skip(1) {
                    if random.below(2) == 0 {
                        *value = 0;
                    }
                }
            }
            // Products spread across the narrow window and past it.
            4 => {
                let span = 1 + random.below(u64::from(bias.unsigned_abs())) as i32;
                left[0] = random.uniform(format, span, precision);
                right[length - 1] = random.uniform(format, -span, precision);
            }
            _ => {}
        }
        check_dot::<T>(&left, &right, format.dot(&left, &right));
        check_sum::<T>(&left, format.sum(&left));
    }
}

fn random_exponent(random: &mut Random, spread: u64) -> i32 {
    random.below(2 * spread + 1) as i32 - spread as i32
}

#[test]
fn short_rows_match_the_oracle() {
    short_rows::<f64>(0x0316_5064, 20_000);
    short_rows::<f32>(0x0316_5032, 20_000);
    short_rows::<F64>(0x0316_5F64, 4_000);
    short_rows::<F32>(0x0316_5F32, 4_000);
    short_rows::<Bf16>(0x0316_5B16, 8_000);
    short_rows::<F16>(0x0316_5F16, 8_000);
    short_rows::<F8>(0x0316_5F08, 8_000);
}

/// The exact zero of a short row is `+0` unless every term is `-0`, on every
/// path (the fast path's replay included).
#[test]
fn short_exact_zeros_keep_the_ieee_sign() {
    for length in 1..=8_usize {
        let left: Vec<f64> = (1..=length).map(|value| value as f64).collect();
        let mut right = vec![0.0; length];
        right[0] = length as f64;
        right[length - 1] -= 1.0;
        assert_eq!(f64::fused_dot(&left, &right).to_bits(), 0.0_f64.to_bits());
        let negative = vec![-0.0; length];
        assert_eq!(
            f64::fused_dot(&negative, &left).to_bits(),
            (-0.0_f64).to_bits()
        );
        assert_eq!(f64::fused_sum(&negative).to_bits(), (-0.0_f64).to_bits());
        let narrow =
            |values: &[f64]| -> Vec<f32> { values.iter().map(|&value| value as f32).collect() };
        assert_eq!(
            f32::fused_dot(&narrow(&left), &narrow(&right)).to_bits(),
            0.0_f32.to_bits()
        );
        assert_eq!(
            f32::fused_dot(&narrow(&negative), &narrow(&left)).to_bits(),
            (-0.0_f32).to_bits()
        );
        // Every term is `-0` but one, which underflows below zero: `-0` by
        // the rounding of a negative total, not by the zero rule.
        let mut tiny = negative.clone();
        tiny[0] = -1.0e-300;
        let mut factors = left.clone();
        factors[0] = 1.0e-300;
        assert_eq!(
            f64::fused_dot(&tiny, &factors).to_bits(),
            (-0.0_f64).to_bits()
        );
        tiny[0] = 1.0e-300;
        assert_eq!(f64::fused_dot(&tiny, &factors).to_bits(), 0.0_f64.to_bits());
    }
}

/// Many large terms: the accumulator's carries grow far past one product.
#[test]
fn long_inputs_keep_their_carries() {
    let length = 100_000;
    let mut left = vec![f64::MAX; length];
    left.extend(vec![-f64::MAX; length]);
    left.push(0.75);
    let right = vec![2.0; 2 * length + 1];
    assert_eq!(f64::fused_dot(&left, &right), 1.5);
    assert_eq!(
        f64::fused_dot(&left[..length], &right[..length]),
        f64::INFINITY
    );
    let mut values = vec![f32::MAX; length];
    values.extend(vec![-f32::MAX; length - 1]);
    assert_eq!(f32::fused_sum(&values), f32::MAX);
}

// --- input generation -------------------------------------------------------

fn encode<T: Element>(values: &[T]) -> Vec<u64> {
    values.iter().map(|&value| value.encoding()).collect()
}

/// Calls `visit` with every permutation of `order[start..]` (Heap-free
/// recursive swap).
fn permute(order: &mut Vec<usize>, start: usize, visit: &mut dyn FnMut(&[usize])) {
    if start == order.len() {
        visit(order);
        return;
    }
    for index in start..order.len() {
        order.swap(start, index);
        permute(order, start + 1, visit);
        order.swap(start, index);
    }
}

/// Ogita, Rump and Oishi's `GenDot` (SIAM J. Sci. Comput. 26(6), 2005,
/// Algorithm 6.1) with the exact partial sums taken from the oracle: a dot
/// product of `length` terms with condition number about `2^condition`.
fn gen_dot_bits(
    random: &mut Random,
    format: Format,
    length: usize,
    condition: u32,
) -> (Vec<u64>, Vec<u64>) {
    let half = length / 2;
    let precision = format.fraction;
    let mut left = Vec::with_capacity(length);
    let mut right = Vec::with_capacity(length);
    let exponent = |random: &mut Random, index: usize| -> i32 {
        if index == 0 {
            (condition / 2 + 1) as i32
        } else if index + 1 == half {
            0
        } else {
            random.below(u64::from(condition / 2 + 1)) as i32
        }
    };
    for index in 0..half {
        let e = exponent(random, index);
        left.push(random.uniform(format, e, precision));
        right.push(random.uniform(format, e, precision));
    }
    let tail = length - half;
    for index in 0..tail {
        let e = ((condition / 2) as usize * (tail - 1 - index) / (tail - 1).max(1)) as i32;
        let mut x = random.uniform(format, e, precision);
        if x & !format.sign_bit() == 0 {
            x = random.uniform(format, e, precision) | 1;
        }
        left.push(x);
        // y = (uniform - Σ x·y) / x, with the partial sum rounded once.
        let partial = format.dot(&left[..left.len() - 1], &right);
        let target = random.uniform(format, e, precision);
        let numerator = format.dot(&[target, partial], &[one(format), minus_one(format)]);
        right.push(divide(format, numerator, x));
    }
    random.shuffle_pair(&mut left, &mut right);
    (left, right)
}

fn gen_dot<T: Element>(random: &mut Random, length: usize, condition: u32) -> (Vec<T>, Vec<T>) {
    let (left, right) = gen_dot_bits(random, T::FORMAT, length, condition);
    (decode(&left), decode(&right))
}

fn one(format: Format) -> u64 {
    ((1_u64 << (format.exponent - 1)) - 1) << format.fraction
}

fn minus_one(format: Format) -> u64 {
    one(format) | format.sign_bit()
}

/// `numerator / divisor` in the format, rounded through native arithmetic:
/// the generator only needs a nearby quotient. Binary64 and binary32 only.
fn divide(format: Format, numerator: u64, divisor: u64) -> u64 {
    match format.fraction {
        52 => (f64::from_bits(numerator) / f64::from_bits(divisor)).to_bits(),
        23 => {
            u64::from((f32::from_bits(numerator as u32) / f32::from_bits(divisor as u32)).to_bits())
        }
        _ => unreachable!("GenDot inputs are generated for binary64 and binary32"),
    }
}

/// xorshift64*: a fixed-seed generator for reproducible inputs.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            0
        } else {
            self.next() % bound
        }
    }

    /// A random finite encoding whose unbiased exponent is within `spread`
    /// of zero (`u32::MAX`: anywhere, subnormals included).
    fn encodings(&mut self, format: Format, length: usize, spread: u32) -> Vec<u64> {
        (0..length)
            .map(|_| {
                let fields = (1_u64 << format.exponent) - 1;
                let bias = fields / 2;
                let field = if spread == u32::MAX {
                    self.below(fields)
                } else {
                    let spread = u64::from(spread).min(bias - 1);
                    bias - spread + self.below(2 * spread + 1)
                };
                let fraction = self.next() & ((1 << format.fraction) - 1);
                let sign = (self.next() & 1) * format.sign_bit();
                sign | (field << format.fraction) | fraction
            })
            .collect()
    }

    /// `(2·rand - 1)·2^exponent` with `precision` random bits, rounded into
    /// the format.
    fn uniform(&mut self, format: Format, exponent: i32, precision: u32) -> u64 {
        let bias = (1_i32 << (format.exponent - 1)) - 1;
        let exponent = exponent.clamp(1 - bias, bias - 1);
        let fraction = self.next() & ((1 << precision) - 1);
        let field = (exponent - 1 + bias) as u64;
        let sign = (self.next() & 1) * format.sign_bit();
        // A value in [2^(exponent-1), 2^exponent).
        sign | (field << format.fraction) | (fraction << (format.fraction - precision))
    }

    fn special(&mut self, format: Format) -> u64 {
        let top = ((1_u64 << format.exponent) - 1) << format.fraction;
        let sign = (self.next() & 1) * format.sign_bit();
        if format.infinity && self.below(2) == 0 {
            sign | top
        } else {
            sign | top | 1
        }
    }

    /// A short sum whose exact value is a midpoint of the format, nudged by
    /// a tiny term (or not).
    fn near_tie(&mut self, format: Format) -> (Vec<u64>, Vec<u64>) {
        let base = self.encodings(format, 1, 6)[0] & !format.sign_bit();
        let field = (base >> format.fraction) & ((1 << format.exponent) - 1);
        // Half an ulp of `base`: 2^(field - bias - fraction - 1).
        let half_field = field.saturating_sub(u64::from(format.fraction) + 1);
        let half = half_field << format.fraction;
        let nudge = match self.below(3) {
            0 => 0,
            1 => half_field.saturating_sub(10).max(1) << format.fraction,
            _ => (half_field.saturating_sub(10).max(1) << format.fraction) | format.sign_bit(),
        };
        let left = vec![base, half, nudge];
        let right = vec![one(format); 3];
        (left, right)
    }

    fn shuffle_pair<T>(&mut self, left: &mut [T], right: &mut [T]) {
        for index in (1..left.len()).rev() {
            let other = self.below(index as u64 + 1) as usize;
            left.swap(index, other);
            right.swap(index, other);
        }
    }

    /// A random binary64 value with exponent in `[-spread, spread]`.
    fn wide_f64(&mut self, spread: i32) -> f64 {
        let exponent = self.below(2 * spread as u64 + 1) as i32 - spread;
        let fraction = (self.next() >> 11) as f64 / (1_u64 << 53) as f64;
        let sign = if self.next() & 1 == 0 { 1.0 } else { -1.0 };
        sign * (1.0 + fraction) * 2.0_f64.powi(exponent)
    }
}

#[path = "fused_dot/double_word.rs"]
mod double_word;

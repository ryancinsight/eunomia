//! Differential sweep: the native component kernel (certified path plus
//! fallback) against the exact wide-accumulator kernel alone, bit for bit.
//!
//! The always-on sweep runs a few hundred thousand cases per format. The
//! heavy sweep is `#[ignore]`d; run it in release:
//!
//! ```text
//! cargo test --release -p eunomia --lib native_fused -- --ignored
//! ```

extern crate std;

use super::{certified_fmadd, certified_product, product, NativeBinary};
use crate::convert::Ieee;
use crate::ops::{fused_limbs, fused_sum};
use crate::traits::private::ComplexComponent;
use crate::Complex;

/// The exact kernel, called directly with no fast path in front of it.
trait Exact: NativeBinary + ComplexComponent + crate::FloatElement {
    const BITS: u32;
    const FRACTION: u32;
    fn exact<const SUBTRACT: bool>(left: [Self; 2], right: [Self; 2], addend: Self) -> Self;
    fn to_raw(self) -> u64;
    fn from_raw(bits: u64) -> Self;
    /// Every residual strategy's whole product, where the format has more
    /// than one.
    /// Whether the product kernel certifies every finite product with a
    /// finite result (`f32`, exact in `f64`).
    const CERTIFIES_FINITE: bool = false;
    fn residual_strategies(_left: [Self; 2], _right: [Self; 2]) -> Option<[[Option<Self>; 2]; 2]> {
        None
    }
}

impl Exact for f64 {
    const BITS: u32 = 64;
    const FRACTION: u32 = 52;
    fn exact<const SUBTRACT: bool>(left: [Self; 2], right: [Self; 2], addend: Self) -> Self {
        f64::from_bits(fused_sum::<
            Ieee,
            11,
            52,
            { fused_limbs(11, 52) },
            SUBTRACT,
            u64,
        >(
            left.map(f64::to_bits),
            right.map(f64::to_bits),
            addend.to_bits(),
        ))
    }
    fn to_raw(self) -> u64 {
        self.to_bits()
    }
    fn from_raw(bits: u64) -> Self {
        f64::from_bits(bits)
    }
    fn residual_strategies(left: [Self; 2], right: [Self; 2]) -> Option<[[Option<Self>; 2]; 2]> {
        let marked = |pair: [f64; 2]| pair.map(|value| (!value.is_nan()).then_some(value));
        Some([
            marked(product::split_pair(left, right)),
            #[cfg(feature = "std")]
            marked(product::fused_pair(left, right)),
            #[cfg(not(feature = "std"))]
            [None, None],
        ])
    }
}

impl Exact for f32 {
    const BITS: u32 = 32;
    const CERTIFIES_FINITE: bool = true;
    const FRACTION: u32 = 23;
    fn exact<const SUBTRACT: bool>(left: [Self; 2], right: [Self; 2], addend: Self) -> Self {
        f32::from_bits(fused_sum::<
            Ieee,
            8,
            23,
            { fused_limbs(8, 23) },
            SUBTRACT,
            u32,
        >(
            left.map(f32::to_bits),
            right.map(f32::to_bits),
            addend.to_bits(),
        ))
    }
    fn to_raw(self) -> u64 {
        u64::from(self.to_bits())
    }
    fn from_raw(bits: u64) -> Self {
        f32::from_bits(u32::try_from(bits).expect("test invariant: binary32 encoding"))
    }
}

/// `splitmix64`: a deterministic, seedable stream for reproducible sweeps.
struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    /// A uniform integer in `0..bound`, for a small positive `bound`.
    fn index(&mut self, bound: i64) -> i64 {
        let bound = u64::try_from(bound).expect("test invariant: positive bound");
        i64::try_from(self.next() % bound).expect("test invariant: small bound")
    }

    fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

/// `±(1 + fraction)·2^exponent`, a normal encoding with a random significand.
fn normal<T: Exact>(stream: &mut Stream, exponent: i64) -> T {
    let bias = (1_i64 << (T::BITS - T::FRACTION - 2)) - 1;
    let fraction = stream.next() & ((1 << T::FRACTION) - 1);
    let biased = u64::try_from(exponent + bias).expect("test invariant: normal exponent");
    let sign = u64::from(stream.coin()) << (T::BITS - 1);
    T::from_raw(sign | (biased << T::FRACTION) | fraction)
}

/// A random normal with an exponent drawn from `low..=high`.
fn normal_in<T: Exact>(stream: &mut Stream, low: i64, high: i64) -> T {
    let span = u64::try_from(high - low + 1).expect("test invariant: span");
    let exponent = low + i64::try_from(stream.below(span)).expect("test invariant: offset");
    normal(stream, exponent)
}

fn emin<T: Exact>() -> i64 {
    2 - (1_i64 << (T::BITS - T::FRACTION - 2))
}

fn emax<T: Exact>() -> i64 {
    (1_i64 << (T::BITS - T::FRACTION - 2)) - 1
}

/// One case's inputs: `[a₀, a₁]`, `[b₀, b₁]`, `c`.
type Case<T> = ([T; 2], [T; 2], T);

/// Per-sweep tallies, so a sweep that stops exercising the certified path
/// (every case falling back) is visible as well as a wrong bit.
#[derive(Default)]
struct Tally {
    cases: u64,
    certified: u64,
    products: u64,
    products_certified: u64,
}

fn check<T: Exact, const SUBTRACT: bool>(tally: &mut Tally, (left, right, addend): Case<T>) {
    let expected = T::exact::<SUBTRACT>(left, right, addend).to_raw();
    let dispatched = T::component_fmadd::<SUBTRACT>(left, right, addend).to_raw();
    let raw = |pair: [T; 2]| pair.map(T::to_raw);
    assert_eq!(
        dispatched,
        expected,
        "subtract={SUBTRACT} left={:x?} right={:x?} addend={:x}",
        raw(left),
        raw(right),
        addend.to_raw()
    );
    tally.cases += 1;
    if let Some(fast) = certified_fmadd::<T, SUBTRACT>(left, right, addend) {
        assert_eq!(fast.to_raw(), expected, "certified path diverged");
        tally.certified += 1;
    }
}

fn check_both<T: Exact>(tally: &mut Tally, case: Case<T>) {
    check::<T, true>(tally, case);
    check::<T, false>(tally, case);
    check_product(tally, case);
}

/// The whole-product kernels against the exact kernel's two components:
/// `Complex::mul_correctly_rounded`, the format's kernel, and for `f64` both residual
/// strategies whatever the target selects (`mul_add` is correctly rounded
/// with or without hardware fused multiply-add, so the fused kernel is exact
/// everywhere, only slower without it).
fn check_product<T: Exact>(tally: &mut Tally, (left, right, _): Case<T>) {
    let minus_zero = -T::ZERO;
    let expected = [
        T::exact::<true>(left, right, minus_zero).to_raw(),
        T::exact::<false>(left, [right[1], right[0]], minus_zero).to_raw(),
    ];
    let raw = |pair: [T; 2]| pair.map(T::to_raw);
    let operator =
        Complex::new(left[0], left[1]).mul_correctly_rounded(Complex::new(right[0], right[1]));
    assert_eq!(
        [operator.re.to_raw(), operator.im.to_raw()],
        expected,
        "product left={:x?} right={:x?}",
        raw(left),
        raw(right)
    );
    tally.products += 1;
    let certified = certified_product(left, right);
    for (fast, expected) in certified.into_iter().zip(expected) {
        if let Some(fast) = fast {
            assert_eq!(fast.to_raw(), expected, "product kernel diverged");
        }
    }
    if certified.iter().all(Option::is_some) {
        tally.products_certified += 1;
    }
    let finite = left.iter().chain(&right).all(|value| value.is_finite())
        && operator.re.is_finite()
        && operator.im.is_finite();
    if T::CERTIFIES_FINITE && finite {
        assert!(
            certified.iter().all(Option::is_some),
            "finite product not certified"
        );
    }
    if let Some(strategies) = T::residual_strategies(left, right) {
        for strategy in strategies {
            for (fast, expected) in strategy.into_iter().zip(expected) {
                if let Some(fast) = fast {
                    assert_eq!(
                        fast.to_raw(),
                        expected,
                        "product residual strategy diverged"
                    );
                }
            }
        }
    }
}

/// The addend of a product is `-0`; of `norm_sqr`, `+0`; of `mul_add`, any.
fn addend<T: Exact>(stream: &mut Stream, scale: i64) -> T {
    match stream.below(4) {
        0 => -T::ZERO,
        1 => T::ZERO,
        _ => normal_in(stream, scale - 60, scale + 4),
    }
}

/// Uniformly random encodings: mostly extreme exponents, NaN and infinity.
fn random_bits<T: Exact>(stream: &mut Stream) -> Case<T> {
    let mut any = || {
        let bits = stream.next() >> (64 - T::BITS);
        T::from_raw(bits)
    };
    ([any(), any()], [any(), any()], any())
}

/// Random normals with exponents across the whole range.
fn wide_normals<T: Exact>(stream: &mut Stream) -> Case<T> {
    let (low, high) = (emin::<T>(), emax::<T>());
    let mut any = || normal_in::<T>(stream, low, high);
    let left = [any(), any()];
    let right = [any(), any()];
    let c = any();
    (left, right, c)
}

/// Random normals at ordinary magnitudes, the common case.
fn ordinary<T: Exact>(stream: &mut Stream) -> Case<T> {
    let left = [normal_in(stream, -20, 20), normal_in(stream, -20, 20)];
    let right = [normal_in(stream, -20, 20), normal_in(stream, -20, 20)];
    let c = addend(stream, 0);
    (left, right, c)
}

/// Shift an encoding by a few units in the last place.
fn nudge<T: Exact>(stream: &mut Stream, value: T) -> T {
    let steps = stream.below(9);
    let bits = value.to_raw();
    T::from_raw(if stream.coin() {
        bits + steps
    } else {
        bits - steps
    })
}

/// `a₀·b₀ ≈ a₁·b₁` (or its negation), so one component cancels to the
/// product residuals, and optionally a tiny addend at the residual scale.
fn cancellation<T: Exact>(stream: &mut Stream) -> Case<T> {
    let a0: T = normal_in(stream, -40, 40);
    let b0: T = normal_in(stream, -40, 40);
    let (a1, b1) = if stream.coin() {
        (nudge(stream, a0), nudge(stream, b0))
    } else {
        (nudge(stream, b0), nudge(stream, a0))
    };
    let b1 = if stream.coin() { -b1 } else { b1 };
    let scale = i64::from(T::FRACTION) + 1;
    let c = match stream.below(3) {
        0 => -T::ZERO,
        1 => T::ZERO,
        _ => normal_in(stream, -2 * scale - 40, -scale + 40),
    };
    ([a0, a1], [b0, b1], c)
}

/// Exact midpoints and their nearest neighbours: `x = r ± ulp(r)/2 + ε`,
/// with the half unit carried by the second product, by the addend, or by a
/// product residual, and `ε` zero or one tiny unit on either side.
fn ties<T: Exact>(stream: &mut Stream) -> Case<T> {
    let exponent = stream.index(80) - 40;
    let r: T = normal(stream, exponent);
    let half = T::from_raw(r.abs().to_raw() & !((1 << T::FRACTION) - 1))
        * normal_power::<T>(-i64::from(T::FRACTION) - 1);
    let half = if stream.coin() { -half } else { half };
    let tiny = half * normal_power::<T>(-i64::from(T::FRACTION) - 4);
    let epsilon = match stream.below(3) {
        0 => T::ZERO,
        1 => tiny,
        _ => -tiny,
    };
    let one = T::ONE;
    match stream.below(3) {
        // Second product is the half unit; the addend nudges.
        0 => ([r, half], [one, one], epsilon),
        // The addend is the half unit; the second product nudges.
        1 => ([r, epsilon], [one, one], half),
        // The half unit hides in the first product's residual: choose
        // `a₁·b₁ = ulp/2 - l₀`, exact, so `x = h₀ + ulp(h₀)/2 + ε`.
        _ => {
            let a0: T = normal_in(stream, exponent / 2 - 2, exponent / 2 + 2);
            let b0: T = normal_in(stream, exponent / 2 - 2, exponent / 2 + 2);
            let h = a0 * b0;
            let residual = a0.scalar_fmadd(b0, -h);
            let half = T::from_raw(h.abs().to_raw() & !((1 << T::FRACTION) - 1))
                * normal_power::<T>(-i64::from(T::FRACTION) - 1);
            let half = if stream.coin() { -half } else { half };
            let second = half - residual;
            let tiny = half * normal_power::<T>(-i64::from(T::FRACTION) - 4);
            let epsilon = match stream.below(3) {
                0 => T::ZERO,
                1 => tiny,
                _ => -tiny,
            };
            ([a0, second], [b0, one], epsilon)
        }
    }
}

/// `2^exponent` for a normal exponent.
fn normal_power<T: Exact>(exponent: i64) -> T {
    let bias = (1_i64 << (T::BITS - T::FRACTION - 2)) - 1;
    T::from_raw(u64::try_from(exponent + bias).expect("test invariant: normal") << T::FRACTION)
}

/// Products and results around the certified range's edges: subnormal
/// inputs, products straddling `LOW` and the subnormal range, and products
/// and sums straddling `HIGH` and overflow.
fn range_edges<T: Exact>(stream: &mut Stream) -> Case<T> {
    let (low, high) = (emin::<T>(), emax::<T>());
    let p = i64::from(T::FRACTION) + 1;
    // Target product exponent near one of the edges.
    let target = match stream.below(4) {
        0 => low + p + 1 + stream.index(9) - 4,
        1 => low - stream.index(p),
        2 => high - 3 + stream.index(7) - 3,
        _ => high - stream.index(3),
    };
    let near = |stream: &mut Stream, exponent: i64| -> T {
        normal_in(stream, (exponent - 3).max(low), (exponent + 3).min(high))
    };
    let factor = |stream: &mut Stream| -> [T; 2] {
        let first = (target / 2).clamp(low, high);
        let a = near(stream, first);
        let b = if stream.below(8) == 0 {
            // A subnormal factor.
            T::from_raw(stream.next() & ((1 << T::FRACTION) - 1))
        } else {
            near(stream, (target - first).clamp(low, high))
        };
        [a, b]
    };
    let [a0, b0] = factor(stream);
    let [a1, b1] = factor(stream);
    let c = match stream.below(4) {
        0 => -T::ZERO,
        1 => T::ZERO,
        2 => -(a0 * b0),
        _ => near(stream, target.clamp(low, high)),
    };
    ([a0, a1], [b0, b1], c)
}

/// Every combination of a small set of special and boundary values,
/// including both zeros, infinities, NaN and the subnormal range.
fn special_values<T: Exact>() -> [T; 14] {
    let one = T::ONE;
    let low = T::LOW;
    [
        T::ZERO,
        -T::ZERO,
        one,
        -one,
        T::from_raw(1),
        -T::from_raw(1),
        low,
        -(low * normal_power::<T>(-1)),
        T::HIGH,
        -(T::HIGH + T::HIGH),
        T::INFINITY,
        -T::INFINITY,
        T::NAN,
        one + one + one,
    ]
}

fn exhaustive_specials<T: Exact>() -> Tally {
    let mut tally = Tally::default();
    let values = special_values::<T>();
    for &a0 in &values {
        for &a1 in &values {
            for &b0 in &values {
                for &b1 in &values {
                    for &c in &values {
                        check_both(&mut tally, ([a0, a1], [b0, b1], c));
                    }
                }
            }
        }
    }
    tally
}

type Generator<T> = fn(&mut Stream) -> Case<T>;

fn generators<T: Exact>() -> [(&'static str, Generator<T>); 8] {
    [
        ("random bits", random_bits::<T>),
        ("wide normals", wide_normals::<T>),
        ("ordinary", ordinary::<T>),
        ("cancellation", cancellation::<T>),
        ("ties", ties::<T>),
        ("range edges", range_edges::<T>),
        ("zero factors", zero_factors::<T>),
        ("rounding error", rounding_error::<T>),
    ]
}

/// Ordinary operands with zero factors in random positions: the real-axis
/// and imaginary-axis products that a Hermitian kernel is full of, and their
/// signed-zero results.
fn zero_factors<T: Exact>(stream: &mut Stream) -> Case<T> {
    let (left, right, c) = ordinary::<T>(stream);
    let mut slots = [left[0], left[1], right[0], right[1], c];
    for slot in &mut slots {
        if stream.below(3) == 0 {
            *slot = if stream.coin() { T::ZERO } else { -T::ZERO };
        }
    }
    let [a0, a1, b0, b1, c] = slots;
    let (left, mut right) = ([a0, a1], [b0, b1]);
    // `z·conj(z)`: an imaginary part that cancels exactly.
    if stream.below(4) == 0 {
        right = [left[0], -left[1]];
    }
    (left, right, c)
}

/// The addend cancels the rounded sum of products, `c = -RN(a₀·b₀ ± a₁·b₁)`,
/// optionally nudged by a few units: the result is the products' own
/// rounding error, where the leading terms cancel and the residual tails are
/// as large as the result's spacing. With nearly equal products the leading
/// terms cancel twice.
fn rounding_error<T: Exact>(stream: &mut Stream) -> Case<T> {
    let (left, right, _) = if stream.coin() {
        // Nearly equal products first: the rounding error of their
        // difference sits about `u²` below the products.
        cancellation::<T>(stream)
    } else {
        ordinary::<T>(stream)
    };
    let rounded = if stream.coin() {
        T::exact::<true>(left, right, -T::ZERO)
    } else {
        T::exact::<false>(left, right, -T::ZERO)
    };
    let c = if stream.below(4) == 0 {
        nudge(stream, -rounded)
    } else {
        -rounded
    };
    (left, right, c)
}

fn sweep<T: Exact>(seed: u64, cases: u64) -> [(&'static str, Tally); 8] {
    let mut stream = Stream(seed);
    generators::<T>().map(|(name, generate)| {
        let mut tally = Tally::default();
        for _ in 0..cases {
            check_both(&mut tally, generate(&mut stream));
        }
        (name, tally)
    })
}

/// The certified path must carry the ordinary and zero-factor cases, or the
/// fix has silently regressed to the slow kernel.
fn assert_coverage(tallies: &[(&'static str, Tally)]) {
    for (name, tally) in tallies {
        let share = tally.certified as f64 / tally.cases as f64;
        if matches!(*name, "ordinary" | "zero factors") {
            assert!(share > 0.999, "{name}: certified share {share}");
            let products = tally.products_certified as f64 / tally.products as f64;
            assert!(
                products > 0.999,
                "{name}: product certified share {products}"
            );
        }
        // Every family must exercise both paths except the ordinary ones.
        if matches!(*name, "cancellation" | "ties" | "range edges") {
            assert!(
                tally.certified > 0 && tally.certified < tally.cases,
                "{name}"
            );
        }
    }
}

#[test]
fn binary64_matches_the_exact_kernel() {
    let tallies = sweep::<f64>(0x0349_0064, 20_000);
    assert_coverage(&tallies);
}

#[test]
fn binary32_matches_the_exact_kernel() {
    let tallies = sweep::<f32>(0x0349_0032, 20_000);
    assert_coverage(&tallies);
}

#[test]
fn special_values_match_the_exact_kernel_exhaustively() {
    // 14^5 operand tuples, each for both signs of the second product, and
    // each also as a whole product (the addend unused).
    assert_eq!(exhaustive_specials::<f64>().cases, 2 * 14_u64.pow(5));
    assert_eq!(exhaustive_specials::<f32>().cases, 2 * 14_u64.pow(5));
}

#[test]
#[ignore = "heavy differential sweep; run in release with --ignored"]
fn heavy_sweep_matches_the_exact_kernel() {
    // 2^22 cases per family and sign of the second product, eight families,
    // two formats: about 134 million comparisons, under a minute in release.
    for (format, tallies) in [
        ("f64", sweep::<f64>(0x3490_6400, 1 << 22)),
        ("f32", sweep::<f32>(0x3490_3200, 1 << 22)),
    ] {
        assert_coverage(&tallies);
        for (name, tally) in &tallies {
            std::println!(
                "{format} {name}: {} cases, {} certified; {} products, {} by the product kernel",
                tally.cases,
                tally.certified,
                tally.products,
                tally.products_certified
            );
        }
    }
}

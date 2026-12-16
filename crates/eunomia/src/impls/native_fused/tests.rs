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

use super::{binary32, binary64, NativeBinary};
use crate::convert::Ieee;
use crate::ops::{fused_limbs, fused_sum};
use crate::traits::private::ComplexComponent;

/// The exact kernel, called directly with no fast path in front of it.
trait Exact: NativeBinary + ComplexComponent + whole_product::Whole {
    const BITS: u32;
    const FRACTION: u32;
    fn exact<const SUBTRACT: bool>(left: [Self; 2], right: [Self; 2], addend: Self) -> Self;
    /// The certified path alone, `None` where it falls back.
    fn certified_fmadd<const SUBTRACT: bool>(
        left: [Self; 2],
        right: [Self; 2],
        addend: Self,
    ) -> Option<Self>;
    /// The certified complex product alone.
    fn certified_product(left: [Self; 2], right: [Self; 2], zero: Self) -> [Option<Self>; 2];
    fn to_raw(self) -> u64;
    fn from_raw(bits: u64) -> Self;
}

impl Exact for f64 {
    fn certified_fmadd<const SUBTRACT: bool>(
        left: [Self; 2],
        right: [Self; 2],
        addend: Self,
    ) -> Option<Self> {
        binary64::certified_fmadd::<SUBTRACT>(left, right, addend)
    }
    fn certified_product(left: [Self; 2], right: [Self; 2], zero: Self) -> [Option<Self>; 2] {
        binary64::certified_product(left, right, zero)
    }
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
}

impl Exact for f32 {
    fn certified_fmadd<const SUBTRACT: bool>(
        left: [Self; 2],
        right: [Self; 2],
        addend: Self,
    ) -> Option<Self> {
        binary32::certified_fmadd::<SUBTRACT>(left, right, addend)
    }
    fn certified_product(left: [Self; 2], right: [Self; 2], zero: Self) -> [Option<Self>; 2] {
        binary32::certified_product(left, right, zero)
    }
    const BITS: u32 = 32;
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
    /// Complex-product components checked, and those the certified product
    /// placed.
    product_components: u64,
    product_certified: u64,
    /// Whole products checked, and those the selected kernel placed whole.
    whole_products: u64,
    whole_certified: u64,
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
    if let Some(fast) = T::certified_fmadd::<SUBTRACT>(left, right, addend) {
        assert_eq!(fast.to_raw(), expected, "certified path diverged");
        tally.certified += 1;
    }
}

/// The complex product of the case's factors, with either signed zero for
/// its addend, against two exact-kernel components: the shared-split product
/// kernel must agree with `component_fmadd` bit for bit.
fn check_product<T: Exact>(tally: &mut Tally, (left, right, _): Case<T>) {
    let [first, second] = right;
    for zero in [-T::ZERO, T::ZERO] {
        let expected = [
            T::exact::<true>(left, right, zero).to_raw(),
            T::exact::<false>(left, [second, first], zero).to_raw(),
        ];
        if zero.to_raw() != 0 {
            whole_product::check(tally, left, right, expected);
        }
        let dispatched = T::component_product(left, right, zero).map(T::to_raw);
        let raw = |pair: [T; 2]| pair.map(T::to_raw);
        assert_eq!(
            dispatched,
            expected,
            "product left={:x?} right={:x?} zero={:x}",
            raw(left),
            raw(right),
            zero.to_raw()
        );
        for (certified, expected) in T::certified_product(left, right, zero)
            .into_iter()
            .zip(expected)
        {
            tally.product_components += 1;
            if let Some(certified) = certified {
                assert_eq!(certified.to_raw(), expected, "certified product diverged");
                tally.product_certified += 1;
            }
        }
    }
}

fn check_both<T: Exact>(tally: &mut Tally, case: Case<T>) {
    check::<T, true>(tally, case);
    check::<T, false>(tally, case);
}

mod cases;
mod whole_product;
use cases::{exhaustive_specials, generators};

fn sweep<T: Exact>(seed: u64, cases: u64) -> [(&'static str, Tally); 8] {
    let mut stream = Stream(seed);
    generators::<T>().map(|(name, generate)| {
        let mut tally = Tally::default();
        for _ in 0..cases {
            let case = generate(&mut stream);
            check_both(&mut tally, case);
            check_product(&mut tally, case);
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
        }
        // Every family's factors are also multiplied as complex numbers; the
        // ordinary ones must stay on the certified product.
        let share = tally.product_certified as f64 / tally.product_components as f64;
        if *name == "ordinary" {
            assert!(share > 0.999, "{name}: certified product share {share}");
        }
        whole_product::assert_coverage(name, tally);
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
    // the complex product of every 14^4 factor pair with both signed zeros.
    for tally in [exhaustive_specials::<f64>(), exhaustive_specials::<f32>()] {
        assert_eq!(tally.cases, 2 * 14_u64.pow(5));
        assert_eq!(tally.product_components, 4 * 14_u64.pow(4));
    }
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
                "{format} {name}: {} cases, {} certified; {} product components, {} certified",
                tally.cases,
                tally.certified,
                tally.product_components,
                tally.product_certified
            );
        }
    }
}

//! Input families for the differential kernel checks.

use super::*;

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

pub(super) fn exhaustive_specials<T: Exact>() -> Tally {
    let mut tally = Tally::default();
    let values = special_values::<T>();
    for &a0 in &values {
        for &a1 in &values {
            for &b0 in &values {
                for &b1 in &values {
                    for &c in &values {
                        check_both(&mut tally, ([a0, a1], [b0, b1], c));
                    }
                    check_product(&mut tally, ([a0, a1], [b0, b1], T::ZERO));
                }
            }
        }
    }
    tally
}

type Generator<T> = fn(&mut Stream) -> Case<T>;

pub(super) fn generators<T: Exact>() -> [(&'static str, Generator<T>); 8] {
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

//! `NumericElement` impls for the wrapper scalar types (via the
//! `impl_numeric_element!` / `impl_numeric_for_byte_float!` macros).

use crate::convert::{Finite, Ieee, SpecialValues};
use crate::ops::{fused_limbs, fused_sum};
use crate::traits::{private, NumericElement};
use crate::types::{Bf16, Bf4, Bf8, F16, F32, F4, F64, F8, I16, I32, I8};

/// Single-rounding `a * b + c` for a narrow format: the exact fused sum of
/// one product and the addend. The second product lane is a signed zero
/// carrying the product's sign, so an exact zero sum keeps the IEEE sign
/// (`+0` unless both the product and the addend are negative). `LIMBS` is
/// the caller-evaluated [`fused_limbs`] capacity for the format, kept as a
/// parameter (rather than derived here) because generic const parameters
/// cannot drive const operations.
#[inline]
fn fmadd_once<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize, Bits>(
    a: Bits,
    b: Bits,
    c: Bits,
) -> Bits
where
    Bits: Copy + Into<u64> + TryFrom<u64>,
    <Bits as TryFrom<u64>>::Error: core::fmt::Debug,
{
    let shift = E + M;
    let sign = |v: Bits| {
        let bits: u64 = v.into();
        Bits::try_from((bits >> shift) << shift).expect("invariant: the sign bit fits the storage")
    };
    fused_sum::<P, E, M, LIMBS, false, Bits>([a, sign(a)], [b, sign(b)], c)
}

// `impl_numeric_element!` declares the wrapper-level NumericElement body. The
// trailing eight closure args (`$sat_add`/`$sat_mul`/`$chk_add`/`$chk_mul`/
// `$wrap_add`/`$wrap_sub`/`$wrap_mul`/`$chk_div`) are OPTIONAL via `$( ... )?`
// — floats (F16/F32/F64/Bf16/Bf8/Bf4/F8/F4) inherit the trait's float-default
// behaviour (`Some(self OP rhs)`/plain op, identity protection already
// handled by IEEE 754), while integer wrappers (I8/I16/I32) provide native
// checked/saturating/wrapping overrides so overflow is detected or wraps
// explicitly instead of silently wrapping under `+`/`*` or panicking under
// debug overflow checks.
macro_rules! impl_numeric_element {
    (
        $t:ident,
        $zero:expr,
        $one:expr,
        $nan:expr,
        $inf:expr,
        $min:expr,
        $max:expr,
        $width:expr,
        $ones:expr,
        $sign_mask:expr,
        $to_f64:expr,
        $fmadd:expr,
        $abs:expr,
        $sqrt:expr,
        $finite:expr,
        $nan_check:expr,
        $and:expr,
        $or:expr,
        $xor:expr,
        $count_ones:expr
        $(, $signed:ty, $sat_add:expr, $sat_mul:expr, $chk_add:expr, $chk_mul:expr, $wrap_add:expr, $wrap_sub:expr, $wrap_mul:expr, $chk_div:expr)?
    ) => {
        impl private::Sealed for $t {
            $(
                #[inline]
                fn to_signed_integer(self) -> Option<i128> {
                    Some(i128::from(self.0))
                }

                #[inline]
                fn from_signed_integer(value: i128) -> Option<Self> {
                    <$signed>::try_from(value).ok().map(Self)
                }
            )?
        }

        impl NumericElement for $t {
            const ZERO: Self = $zero;
            const ONE: Self = $one;
            const NAN: Self = $nan;
            const INFINITY: Self = $inf;
            const MIN_VALUE: Self = $min;
            const MAX_VALUE: Self = $max;
            const BYTE_WIDTH: usize = $width;
            const ALL_ONES: Self = $ones;
            const SIGN_MASK: Self = $sign_mask;

            #[inline(always)]
            fn abs(self) -> Self {
                $abs(self)
            }
            #[inline(always)]
            fn scalar_fmadd(self, b: Self, c: Self) -> Self {
                $fmadd(self, b, c)
            }
            #[inline(always)]
            fn sqrt(self) -> Self {
                $sqrt(self)
            }
            #[inline(always)]
            fn is_finite(self) -> bool {
                $finite(self)
            }
            #[inline(always)]
            fn is_nan(self) -> bool {
                $nan_check(self)
            }
            #[inline(always)]
            fn to_f64(self) -> f64 {
                $to_f64(self)
            }
            #[inline(always)]
            fn bitand(self, rhs: Self) -> Self {
                $and(self, rhs)
            }
            #[inline(always)]
            fn bitor(self, rhs: Self) -> Self {
                $or(self, rhs)
            }
            #[inline(always)]
            fn bitxor(self, rhs: Self) -> Self {
                $xor(self, rhs)
            }
            #[inline(always)]
            fn count_ones(self) -> u32 {
                $count_ones(self)
            }
            $(
                /// Native `saturating_add` replacement for the float-default
                /// `self + rhs` (which silently wraps on integer overflow in
                /// release / panics in debug). Caps at `MAX_VALUE`/`MIN_VALUE`.
                #[inline(always)]
                fn saturating_add(self, rhs: Self) -> Self {
                    $sat_add(self, rhs)
                }
                /// Native `saturating_mul`; see [`Self::saturating_add`].
                #[inline(always)]
                fn saturating_mul(self, rhs: Self) -> Self {
                    $sat_mul(self, rhs)
                }
                /// Native `checked_add` returning `None` on integer overflow
                /// instead of the float-default `Some(self + rhs)`, which
                /// silently wraps.
                #[inline(always)]
                fn checked_add(self, rhs: Self) -> Option<Self> {
                    $chk_add(self, rhs)
                }
                /// Native `checked_mul`; see [`Self::checked_add`].
                #[inline(always)]
                fn checked_mul(self, rhs: Self) -> Option<Self> {
                    $chk_mul(self, rhs)
                }
                /// Native `wrapping_add` replacement for the float-default
                /// `self + rhs`, which has no wraparound semantics for
                /// integers.
                #[inline(always)]
                fn wrapping_add(self, rhs: Self) -> Self {
                    $wrap_add(self, rhs)
                }
                /// Native `wrapping_sub`; see [`Self::wrapping_add`].
                #[inline(always)]
                fn wrapping_sub(self, rhs: Self) -> Self {
                    $wrap_sub(self, rhs)
                }
                /// Native `wrapping_mul`; see [`Self::wrapping_add`].
                #[inline(always)]
                fn wrapping_mul(self, rhs: Self) -> Self {
                    $wrap_mul(self, rhs)
                }
                /// Native `checked_div` returning `None` on a zero divisor
                /// or on `MIN / -1`, instead of the float-default
                /// `Some(self / rhs)`, which would panic on either.
                #[inline(always)]
                fn checked_div(self, rhs: Self) -> Option<Self> {
                    $chk_div(self, rhs)
                }
            )?
        }

        const _: () = {
            assert!(
                core::mem::size_of::<$t>() == $width,
                "Byte width assertion failed"
            );
        };
    };
}

impl_numeric_element!(
    F16,
    F16::ZERO,
    F16::ONE,
    F16::NAN,
    F16::INFINITY,
    F16::NEG_INFINITY,
    F16::INFINITY,
    2,
    F16(0xFFFF),
    F16(0x8000), // sign bit
    |x: F16| x.to_f32() as f64,
    |x: F16, b: F16, c: F16| F16(fmadd_once::<Ieee, 5, 10, { fused_limbs(5, 10) }, _>(
        x.0, b.0, c.0
    )),
    |x: F16| F16::from_f32(x.to_f32().abs()),
    |x: F16| F16::from_f32(x.to_f32().sqrt()),
    |x: F16| x.is_finite(),
    |x: F16| x.is_nan(),
    |x: F16, y: F16| F16(x.0 & y.0),
    |x: F16, y: F16| F16(x.0 | y.0),
    |x: F16, y: F16| F16(x.0 ^ y.0),
    |x: F16| x.0.count_ones()
);

impl_numeric_element!(
    F32,
    F32(0.0),
    F32(1.0),
    F32(f32::NAN),
    F32(f32::INFINITY),
    F32(f32::NEG_INFINITY),
    F32(f32::INFINITY),
    4,
    F32(f32::from_bits(0xFFFF_FFFF)),
    F32(f32::from_bits(0x8000_0000)), // sign bit
    |x: F32| x.0 as f64,
    |x: F32, b: F32, c: F32| F32(x.0.scalar_fmadd(b.0, c.0)),
    |x: F32| F32(x.0.abs()),
    |x: F32| F32(x.0.sqrt()),
    |x: F32| x.0.is_finite(),
    |x: F32| x.0.is_nan(),
    |x: F32, y: F32| F32(f32::from_bits(x.0.to_bits() & y.0.to_bits())),
    |x: F32, y: F32| F32(f32::from_bits(x.0.to_bits() | y.0.to_bits())),
    |x: F32, y: F32| F32(f32::from_bits(x.0.to_bits() ^ y.0.to_bits())),
    |x: F32| x.0.to_bits().count_ones()
);

impl_numeric_element!(
    F64,
    F64(0.0),
    F64(1.0),
    F64(f64::NAN),
    F64(f64::INFINITY),
    F64(f64::NEG_INFINITY),
    F64(f64::INFINITY),
    8,
    F64(f64::from_bits(0xFFFF_FFFF_FFFF_FFFF)),
    F64(f64::from_bits(0x8000_0000_0000_0000)), // sign bit
    |x: F64| x.0,
    |x: F64, b: F64, c: F64| F64(x.0.scalar_fmadd(b.0, c.0)),
    |x: F64| F64(x.0.abs()),
    |x: F64| F64(x.0.sqrt()),
    |x: F64| x.0.is_finite(),
    |x: F64| x.0.is_nan(),
    |x: F64, y: F64| F64(f64::from_bits(x.0.to_bits() & y.0.to_bits())),
    |x: F64, y: F64| F64(f64::from_bits(x.0.to_bits() | y.0.to_bits())),
    |x: F64, y: F64| F64(f64::from_bits(x.0.to_bits() ^ y.0.to_bits())),
    |x: F64| x.0.to_bits().count_ones()
);

impl_numeric_element!(
    Bf16,
    Bf16::ZERO,
    Bf16::ONE,
    Bf16::NAN,
    Bf16::INFINITY,
    Bf16::NEG_INFINITY,
    Bf16::INFINITY,
    2,
    Bf16(0xFFFF),
    Bf16(0x8000), // sign bit
    |x: Bf16| x.to_f32() as f64,
    |x: Bf16, b: Bf16, c: Bf16| Bf16(fmadd_once::<Ieee, 8, 7, { fused_limbs(8, 7) }, _>(
        x.0, b.0, c.0
    )),
    |x: Bf16| Bf16::from_f32(x.to_f32().abs()),
    |x: Bf16| Bf16::from_f32(x.to_f32().sqrt()),
    |x: Bf16| x.is_finite(),
    |x: Bf16| x.is_nan(),
    |x: Bf16, y: Bf16| Bf16(x.0 & y.0),
    |x: Bf16, y: Bf16| Bf16(x.0 | y.0),
    |x: Bf16, y: Bf16| Bf16(x.0 ^ y.0),
    |x: Bf16| x.0.count_ones()
);

macro_rules! impl_numeric_for_byte_float {
    ($t:ident, $zero:expr, $one:expr, $nan:expr, $inf:expr, $min:expr, $max:expr, $sign_mask:expr, $policy:ty, $exp:literal, $mant:literal) => {
        impl_numeric_element!(
            $t,
            $zero,
            $one,
            $nan,
            $inf,
            $min,
            $max,
            1,
            $t(0xFF),
            $sign_mask,
            |x: $t| x.to_f32() as f64,
            |x: $t, b: $t, c: $t| $t(fmadd_once::<
                $policy,
                $exp,
                $mant,
                { fused_limbs($exp, $mant) },
                _,
            >(x.0, b.0, c.0)),
            |x: $t| $t::from_f32(x.to_f32().abs()),
            |x: $t| $t::from_f32(x.to_f32().sqrt()),
            |x: $t| x.to_f32().is_finite(),
            |x: $t| x.encoded_is_nan(),
            |x: $t, y: $t| $t(x.0 & y.0),
            |x: $t, y: $t| $t(x.0 | y.0),
            |x: $t, y: $t| $t(x.0 ^ y.0),
            |x: $t| x.0.count_ones()
        );
    };
}

// Bf8: E5M2 format — sign bit is bit 7 (0x80)
impl_numeric_for_byte_float!(
    Bf8,
    Bf8(0),
    Bf8(0x3C),
    Bf8(0x7F),
    Bf8(0x7C),
    Bf8(0xFC),
    Bf8(0x7C),
    Bf8(0x80),
    Ieee,
    5,
    2
);
// Bf4: 4-bit packed in u8 — sign bit is bit 3 (0x08)
impl_numeric_for_byte_float!(
    Bf4,
    Bf4(0),
    Bf4(0x02),
    Bf4(0x07),
    Bf4(0x05),
    Bf4(0x0D),
    Bf4(0x05),
    Bf4(0x08),
    Finite,
    2,
    1
);
// F8: 1.4.3 format — sign bit is bit 7 (0x80)
impl_numeric_for_byte_float!(
    F8,
    F8(0),
    F8(0x38),
    F8(0x7F),
    F8(0x77),
    F8(0xF7),
    F8(0x77),
    F8(0x80),
    Finite,
    4,
    3
);
// F4: 4-bit packed in u8 — sign bit is bit 3 (0x08)
impl_numeric_for_byte_float!(
    F4,
    F4(0),
    F4(0x03),
    F4(0x07),
    F4(0x06),
    F4(0x0E),
    F4(0x06),
    F4(0x08),
    Finite,
    3,
    0
);

impl_numeric_element!(
    I8,
    I8(0),
    I8(1),
    I8(0),
    I8(0),
    I8(i8::MIN),
    I8(i8::MAX),
    1,
    I8(-1),
    I8(i8::MIN), // sign bit = 0x80 as two's complement = i8::MIN
    |x: I8| x.0 as f64,
    |x: I8, b: I8, c: I8| I8(x.0.wrapping_mul(b.0).wrapping_add(c.0)),
    |x: I8| I8(x.0.saturating_abs()),
    // Exact integer floor sqrt; negative inputs return 0 (no NaN to signal
    // domain error). Avoids the f32 round-trip, which lost precision for
    // wider integer types.
    |x: I8| if x.0 < 0 { I8(0) } else { I8(x.0.isqrt()) },
    |_| true,
    |_| false,
    |x: I8, y: I8| I8(x.0 & y.0),
    |x: I8, y: I8| I8(x.0 | y.0),
    |x: I8, y: I8| I8(x.0 ^ y.0),
    |x: I8| x.0.count_ones(),
    i8,
    // Integer checked/saturating overrides — match primitive i8 semantics
    // instead of the trait float-default `Some(self OP self)` which silently
    // wraps on overflow in release / panics in debug.
    |x: I8, y: I8| I8(x.0.saturating_add(y.0)),
    |x: I8, y: I8| I8(x.0.saturating_mul(y.0)),
    |x: I8, y: I8| x.0.checked_add(y.0).map(I8),
    |x: I8, y: I8| x.0.checked_mul(y.0).map(I8),
    |x: I8, y: I8| I8(x.0.wrapping_add(y.0)),
    |x: I8, y: I8| I8(x.0.wrapping_sub(y.0)),
    |x: I8, y: I8| I8(x.0.wrapping_mul(y.0)),
    |x: I8, y: I8| x.0.checked_div(y.0).map(I8)
);

impl_numeric_element!(
    I16,
    I16(0),
    I16(1),
    I16(0),
    I16(0),
    I16(i16::MIN),
    I16(i16::MAX),
    2,
    I16(-1),
    I16(i16::MIN), // sign bit = bit 15
    |x: I16| x.0 as f64,
    |x: I16, b: I16, c: I16| I16(x.0.wrapping_mul(b.0).wrapping_add(c.0)),
    |x: I16| I16(x.0.saturating_abs()),
    // Exact integer floor sqrt; negative inputs return 0 (no NaN to signal
    // domain error). Avoids the f32 round-trip, which lost precision for
    // wider integer types.
    |x: I16| if x.0 < 0 { I16(0) } else { I16(x.0.isqrt()) },
    |_| true,
    |_| false,
    |x: I16, y: I16| I16(x.0 & y.0),
    |x: I16, y: I16| I16(x.0 | y.0),
    |x: I16, y: I16| I16(x.0 ^ y.0),
    |x: I16| x.0.count_ones(),
    i16,
    // Integer checked/saturating overrides — match primitive i16 semantics
    // instead of the trait float-default `Some(self OP self)` which silently
    // wraps on overflow in release / panics in debug.
    |x: I16, y: I16| I16(x.0.saturating_add(y.0)),
    |x: I16, y: I16| I16(x.0.saturating_mul(y.0)),
    |x: I16, y: I16| x.0.checked_add(y.0).map(I16),
    |x: I16, y: I16| x.0.checked_mul(y.0).map(I16),
    |x: I16, y: I16| I16(x.0.wrapping_add(y.0)),
    |x: I16, y: I16| I16(x.0.wrapping_sub(y.0)),
    |x: I16, y: I16| I16(x.0.wrapping_mul(y.0)),
    |x: I16, y: I16| x.0.checked_div(y.0).map(I16)
);

impl_numeric_element!(
    I32,
    I32(0),
    I32(1),
    I32(0),
    I32(0),
    I32(i32::MIN),
    I32(i32::MAX),
    4,
    I32(-1),
    I32(i32::MIN), // sign bit = bit 31
    |x: I32| x.0 as f64,
    |x: I32, b: I32, c: I32| I32(x.0.wrapping_mul(b.0).wrapping_add(c.0)),
    |x: I32| I32(x.0.saturating_abs()),
    // Exact integer floor sqrt via `i32::isqrt()` instead of the previous
    // `(x.0 as f64).sqrt() as i32`, which could lose precision for large
    // operands (above 2^53 the f64 round-trip can change the root). Negative
    // inputs return 0 because integers have no NaN sentinel.
    |x: I32| if x.0 < 0 { I32(0) } else { I32(x.0.isqrt()) },
    |_| true,
    |_| false,
    |x: I32, y: I32| I32(x.0 & y.0),
    |x: I32, y: I32| I32(x.0 | y.0),
    |x: I32, y: I32| I32(x.0 ^ y.0),
    |x: I32| x.0.count_ones(),
    i32,
    // Integer checked/saturating overrides — match primitive i32 semantics
    // instead of the trait float-default `Some(self OP self)` which silently
    // wraps on overflow in release / panics in debug.
    |x: I32, y: I32| I32(x.0.saturating_add(y.0)),
    |x: I32, y: I32| I32(x.0.saturating_mul(y.0)),
    |x: I32, y: I32| x.0.checked_add(y.0).map(I32),
    |x: I32, y: I32| x.0.checked_mul(y.0).map(I32),
    |x: I32, y: I32| I32(x.0.wrapping_add(y.0)),
    |x: I32, y: I32| I32(x.0.wrapping_sub(y.0)),
    |x: I32, y: I32| I32(x.0.wrapping_mul(y.0)),
    |x: I32, y: I32| x.0.checked_div(y.0).map(I32)
);

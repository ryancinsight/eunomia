use crate::convert::{
    compare_encoded, is_nan_encoded, is_normal_encoded, narrow, narrow_finite, odd_rounded, widen,
    widen_finite, Finite, Ieee,
};
use core::cmp::Ordering;

/// IEEE 754 binary16 (half precision), stored as its raw `u16` bit pattern.
///
/// Conversions run through the native [`convert`](crate::convert) kernel;
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct F16(pub u16);

/// Transparent wrapper for f32.
#[derive(Copy, Clone, Default, PartialEq, PartialOrd, Debug)]
#[repr(transparent)]
pub struct F32(pub f32);

/// Transparent wrapper for f64.
#[derive(Copy, Clone, Default, PartialEq, PartialOrd, Debug)]
#[repr(transparent)]
pub struct F64(pub f64);

/// bfloat16 (E8M7), stored as its raw `u16` bit pattern.
///
/// Conversions run through the native [`convert`](crate::convert) kernel;
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct Bf16(pub u16);

/// Brain Float 8: IEEE-style E5M2 with infinity and NaN.
///
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default, Debug)]
#[repr(transparent)]
pub struct Bf8(pub u8);

/// Brain Float 4: finite-only E2M1 with the top exponent reserved for NaN.
///
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default, Debug)]
#[repr(transparent)]
pub struct Bf4(pub u8);

/// Finite-only 8-bit float: E4M3 with the top exponent reserved for NaN.
///
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default, Debug)]
#[repr(transparent)]
pub struct F8(pub u8);

/// Finite-only 4-bit float: E3M0 with the top exponent reserved for NaN.
///
/// `PartialEq`/`PartialOrd` are float-semantic, preserving unordered NaNs and equal signed zeros.
#[derive(Copy, Clone, Default, Debug)]
#[repr(transparent)]
pub struct F4(pub u8);

// The conversion kernel's special-value policy also governs comparisons.
// Raw storage equality would order NaNs and distinguish equal signed zeros.
macro_rules! float_semantic_cmp {
    ($(($type:ident, $policy:ty, $exp:literal, $mant:literal)),+ $(,)?) => {$(
        impl $type {
            #[inline]
            pub(crate) fn encoded_is_nan(self) -> bool {
                is_nan_encoded::<$policy, $exp, $mant>(u16::from(self.0))
            }

            #[inline(always)]
            pub(crate) fn encoded_is_normal(self) -> bool {
                is_normal_encoded::<$exp, $mant>(u16::from(self.0))
            }
        }

        impl PartialEq for $type {
            #[inline]
            fn eq(&self, other: &Self) -> bool {
                self.partial_cmp(other) == Some(Ordering::Equal)
            }
        }

        impl PartialOrd for $type {
            #[inline]
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                compare_encoded::<$policy, $exp, $mant>(u16::from(self.0), u16::from(other.0))
            }
        }
    )+};
}

float_semantic_cmp!(
    (F16, Ieee, 5, 10),
    (Bf16, Ieee, 8, 7),
    (Bf8, Ieee, 5, 2),
    (Bf4, Finite, 2, 1),
    (F8, Finite, 4, 3),
    (F4, Finite, 3, 0),
);

impl F16 {
    /// The value `+0.0`.
    pub const ZERO: Self = Self(0x0000);
    /// The value `1.0`.
    pub const ONE: Self = Self(0x3C00);
    /// The distance from `1.0` to the next larger binary16 value.
    pub const EPSILON: Self = Self(0x1400);
    /// The smallest positive normal binary16 value.
    pub const MIN_POSITIVE: Self = Self(0x0400);
    /// A quiet not-a-number.
    pub const NAN: Self = Self(0x7E00);
    /// Positive infinity.
    pub const INFINITY: Self = Self(0x7C00);
    /// Negative infinity.
    pub const NEG_INFINITY: Self = Self(0xFC00);

    /// Construct from an IEEE 754 binary16 bit pattern without conversion.
    ///
    /// # Examples
    ///
    /// ```
    /// let one = eunomia::F16::from_bits(0x3C00);
    /// assert_eq!(one.to_f32(), 1.0);
    /// ```
    #[inline]
    #[must_use]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    /// Return the unchanged IEEE 754 binary16 bit pattern.
    ///
    /// # Examples
    ///
    /// ```
    /// let negative_zero = eunomia::F16::from_bits(0x8000);
    /// assert_eq!(negative_zero.to_bits(), 0x8000);
    /// ```
    #[inline]
    #[must_use]
    pub const fn to_bits(self) -> u16 {
        self.0
    }

    /// Widen to `f32` (exact).
    #[inline]
    #[must_use]
    pub fn to_f32(self) -> f32 {
        #[cfg(target_arch = "aarch64")]
        {
            let out: f32;
            // SAFETY: baseline ARMv8-A provides scalar `fcvt s, h`; all
            // registers are compiler-allocated and no memory or flags are touched.
            unsafe {
                core::arch::asm!(
                    "fmov {tmp:s}, {in_bits:w}",
                    "fcvt {tmp:s}, {tmp:h}",
                    in_bits = in(reg) u32::from(self.0),
                    tmp = out(vreg) out,
                    options(pure, nomem, nostack, preserves_flags),
                );
            }
            out
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            f32::from_bits(widen::<5, 10>(self.0 as u32))
        }
    }
    /// Narrow from `f32`, rounding to nearest with ties to even.
    #[inline]
    #[must_use]
    pub fn from_f32(value: f32) -> Self {
        #[cfg(target_arch = "aarch64")]
        {
            let bits: u32;
            // SAFETY: baseline ARMv8-A provides scalar `fcvt h, s` (round to
            // nearest, ties to even under the ABI default `FPCR.RMode = RN`).
            unsafe {
                core::arch::asm!(
                    "fcvt {val:h}, {val:s}",
                    "fmov {out:w}, {val:s}",
                    val = inout(vreg) value => _,
                    out = out(reg) bits,
                    options(pure, nomem, nostack, preserves_flags),
                );
            }
            Self(bits as u16)
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            Self(narrow::<5, 10>(value.to_bits()) as u16)
        }
    }
    /// Narrow from `f64`, rounding to nearest with ties to even.
    ///
    /// The result is the correctly rounded binary16 value of every `f64`: the
    /// value is rounded to odd at 24 bits, which is exact in `f32`, and then
    /// narrowed once. Rounding to nearest at the `f32` step would round twice —
    /// an `f64` just above a binary16 midpoint can round onto the midpoint in
    /// `f32`, and the tie then goes to the even neighbour, which may be the
    /// wrong one. Round-to-odd is sound for any format of precision at most 22
    /// bits (binary16 has 11).
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::F16;
    ///
    /// // `1 + 2^-11 + 2^-52` lies just above the midpoint of `1` and `1 + 2^-10`.
    /// let above_midpoint = f64::from_bits(0x3FF0_0200_0000_0001);
    /// assert_eq!(F16::from_f64(above_midpoint), F16::from_bits(0x3C01));
    /// ```
    #[inline]
    #[must_use]
    pub fn from_f64(value: f64) -> Self {
        Self::from_f32(odd_rounded(value))
    }
    /// Whether `self` is finite (neither infinite nor NaN).
    #[inline]
    #[must_use]
    pub fn is_finite(self) -> bool {
        (self.0 & 0x7C00) != 0x7C00
    }
    /// Whether `self` is NaN.
    #[inline]
    #[must_use]
    pub fn is_nan(self) -> bool {
        self.encoded_is_nan()
    }

    /// Widen a slice of `F16` into `f32` — F16C-accelerated on x86-64, scalar
    /// elsewhere. Finite values and infinities are bit-exact; hardware may
    /// quiet signaling NaNs while preserving their NaN value class. Writes
    /// `min(src.len(), dst.len())` elements.
    #[inline]
    pub fn widen_slice(src: &[Self], dst: &mut [f32]) {
        // `F16` is `#[repr(transparent)]` over `u16`, so the reinterpret is a
        // layout no-op (same size and alignment).
        crate::convert::widen_f16(crate::layout::cast_slice::<Self, u16>(src), dst);
    }

    /// Narrow a slice of `f32` into `F16`, rounding to nearest with ties to even
    /// — F16C-accelerated on x86-64. Writes `min(src.len(), dst.len())` elements.
    #[inline]
    pub fn narrow_slice(src: &[f32], dst: &mut [Self]) {
        crate::convert::narrow_f16(src, crate::layout::cast_slice_mut::<Self, u16>(dst));
    }
}

impl core::fmt::Debug for F16 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "F16({})", self.to_f32())
    }
}

impl Bf16 {
    /// The value `+0.0`.
    pub const ZERO: Self = Self(0x0000);
    /// The value `1.0`.
    pub const ONE: Self = Self(0x3F80);
    /// The distance from `1.0` to the next larger bfloat16 value.
    pub const EPSILON: Self = Self(0x3C00);
    /// The smallest positive normal bfloat16 value.
    pub const MIN_POSITIVE: Self = Self(0x0080);
    /// A quiet not-a-number.
    pub const NAN: Self = Self(0x7FC0);
    /// Positive infinity.
    pub const INFINITY: Self = Self(0x7F80);
    /// Negative infinity.
    pub const NEG_INFINITY: Self = Self(0xFF80);

    /// Construct from a bfloat16 bit pattern without conversion.
    ///
    /// # Examples
    ///
    /// ```
    /// let one = eunomia::Bf16::from_bits(0x3F80);
    /// assert_eq!(one.to_f32(), 1.0);
    /// ```
    #[inline]
    #[must_use]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    /// Return the unchanged bfloat16 bit pattern.
    ///
    /// # Examples
    ///
    /// ```
    /// let payload = eunomia::Bf16::from_bits(0x7FC5);
    /// assert_eq!(payload.to_bits(), 0x7FC5);
    /// ```
    #[inline]
    #[must_use]
    pub const fn to_bits(self) -> u16 {
        self.0
    }

    /// Widen to `f32` (exact).
    #[inline]
    #[must_use]
    pub fn to_f32(self) -> f32 {
        f32::from_bits(widen::<8, 7>(self.0 as u32))
    }
    /// Narrow from `f32`, rounding to nearest with ties to even.
    #[inline]
    #[must_use]
    pub fn from_f32(value: f32) -> Self {
        Self(narrow::<8, 7>(value.to_bits()) as u16)
    }
    /// Narrow from `f64`, rounding to nearest with ties to even.
    ///
    /// The result is the correctly rounded bfloat16 value of every `f64`: the
    /// value is rounded to odd at 24 bits, which is exact in `f32`, and then
    /// narrowed once. Rounding to nearest at the `f32` step would round twice
    /// and can break a tie the wrong way. Round-to-odd is sound for any format
    /// of precision at most 22 bits (bfloat16 has 8).
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::Bf16;
    ///
    /// // `1 + 2^-8 + 2^-52` lies just above the midpoint of `1` and `1 + 2^-7`.
    /// let above_midpoint = f64::from_bits(0x3FF0_1000_0000_0001);
    /// assert_eq!(Bf16::from_f64(above_midpoint), Bf16::from_bits(0x3F81));
    /// ```
    #[inline]
    #[must_use]
    pub fn from_f64(value: f64) -> Self {
        Self::from_f32(odd_rounded(value))
    }
    /// Whether `self` is finite (neither infinite nor NaN).
    #[inline]
    #[must_use]
    pub fn is_finite(self) -> bool {
        (self.0 & 0x7F80) != 0x7F80
    }
    /// Whether `self` is NaN.
    #[inline]
    #[must_use]
    pub fn is_nan(self) -> bool {
        self.encoded_is_nan()
    }

    /// Widen a slice of `Bf16` into `f32` (a shift — exact). Writes
    /// `min(src.len(), dst.len())` elements; the loop autovectorizes.
    #[inline]
    pub fn widen_slice(src: &[Self], dst: &mut [f32]) {
        crate::convert::widen_bf16(crate::layout::cast_slice::<Self, u16>(src), dst);
    }

    /// Narrow a slice of `f32` into `Bf16`, rounding to nearest with ties to
    /// even. Writes `min(src.len(), dst.len())` elements; the loop autovectorizes.
    #[inline]
    pub fn narrow_slice(src: &[f32], dst: &mut [Self]) {
        crate::convert::narrow_bf16(src, crate::layout::cast_slice_mut::<Self, u16>(dst));
    }
}

impl core::fmt::Debug for Bf16 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Bf16({})", self.to_f32())
    }
}

impl Bf8 {
    /// Convert to `f32` exactly.
    #[inline]
    pub fn to_f32(self) -> f32 {
        f32::from_bits(widen::<5, 2>(u32::from(self.0)))
    }

    /// Convert from `f32` with round-to-nearest, ties-to-even.
    #[inline]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the width invariant in the expect message is proven by the narrow_* return range"
    )]
    pub fn from_f32(val: f32) -> Self {
        Self(
            u8::try_from(narrow::<5, 2>(val.to_bits()))
                .expect("invariant: E5M2 encoding occupies exactly eight bits"),
        )
    }
}

impl Bf4 {
    /// Convert to `f32` exactly.
    #[inline]
    pub fn to_f32(self) -> f32 {
        f32::from_bits(widen_finite::<2, 1>(u32::from(self.0)))
    }

    /// Convert from `f32` with round-to-nearest, ties-to-even.
    ///
    /// Infinity and finite overflow saturate to the signed maximum finite
    /// value. NaN maps to the canonical all-ones magnitude encoding.
    #[inline]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the width invariant in the expect message is proven by the narrow_* return range"
    )]
    pub fn from_f32(val: f32) -> Self {
        Self(
            u8::try_from(narrow_finite::<2, 1>(val.to_bits()))
                .expect("invariant: E2M1 encoding occupies four bits"),
        )
    }

    /// Pack two Bf4 values into one byte.
    #[inline]
    pub fn pack_pair(low: Self, high: Self) -> u8 {
        (low.0 & 0x0F) | ((high.0 & 0x0F) << 4)
    }

    /// Unpack one byte into two Bf4 values.
    #[inline]
    pub fn unpack_pair(packed: u8) -> (Self, Self) {
        (Self(packed & 0x0F), Self((packed >> 4) & 0x0F))
    }
}

impl F8 {
    /// Convert to `f32` exactly.
    #[inline]
    pub fn to_f32(self) -> f32 {
        f32::from_bits(widen_finite::<4, 3>(u32::from(self.0)))
    }

    /// Convert from `f32` with round-to-nearest, ties-to-even.
    ///
    /// Infinity and finite overflow saturate to the signed maximum finite
    /// value. NaN maps to the canonical all-ones magnitude encoding.
    #[inline]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the width invariant in the expect message is proven by the narrow_* return range"
    )]
    pub fn from_f32(val: f32) -> Self {
        Self(
            u8::try_from(narrow_finite::<4, 3>(val.to_bits()))
                .expect("invariant: E4M3 encoding occupies exactly eight bits"),
        )
    }
}

impl F4 {
    /// Convert to `f32` exactly.
    #[inline]
    pub fn to_f32(self) -> f32 {
        f32::from_bits(widen_finite::<3, 0>(u32::from(self.0)))
    }

    /// Convert from `f32` with round-to-nearest, ties-to-even.
    ///
    /// Infinity and finite overflow saturate to the signed maximum finite
    /// value. NaN maps to the reserved top exponent.
    #[inline]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the width invariant in the expect message is proven by the narrow_* return range"
    )]
    pub fn from_f32(val: f32) -> Self {
        Self(
            u8::try_from(narrow_finite::<3, 0>(val.to_bits()))
                .expect("invariant: E3M0 encoding occupies four bits"),
        )
    }

    /// Pack two F4 values into one byte.
    #[inline]
    pub fn pack_pair(low: Self, high: Self) -> u8 {
        (low.0 & 0x0F) | ((high.0 & 0x0F) << 4)
    }

    /// Unpack one byte into two F4 values.
    #[inline]
    pub fn unpack_pair(packed: u8) -> (Self, Self) {
        (Self(packed & 0x0F), Self((packed >> 4) & 0x0F))
    }
}

impl core::str::FromStr for F32 {
    type Err = core::num::ParseFloatError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<f32>().map(Self)
    }
}

impl core::str::FromStr for F64 {
    type Err = core::num::ParseFloatError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<f64>().map(Self)
    }
}

impl core::str::FromStr for F16 {
    type Err = core::num::ParseFloatError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<f32>().map(Self::from_f32)
    }
}

impl core::str::FromStr for Bf16 {
    type Err = core::num::ParseFloatError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<f32>().map(Self::from_f32)
    }
}

impl core::fmt::Display for F32 {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
    }
}

impl core::fmt::Display for F64 {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
    }
}

impl core::fmt::Display for F16 {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.to_f32(), f)
    }
}

impl core::fmt::Display for Bf16 {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.to_f32(), f)
    }
}

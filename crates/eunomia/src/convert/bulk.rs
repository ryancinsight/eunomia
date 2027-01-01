//! Bulk `binary16`/`bfloat16` ↔ `f32` slice conversion — the vectorized
//! companion to the scalar [`widen`](super::widen)/[`narrow`](super::narrow)
//! kernel.
//!
//! `binary16` uses F16C on x86-64 (one `vcvtph2ps`/`vcvtps2ph` per eight lanes)
//! and ARMv8-A NEON on enabled `AArch64` targets with default FP controls,
//! falling back to the scalar kernel elsewhere. `bfloat16` is the high 16 bits
//! of an `f32`: its widen is a shift the plain loop already autovectorizes
//! (eight lanes of unpack-with-zero), while its narrow is a round-and-truncate
//! whose loop already autovectorizes on `AArch64` and only four-wide at the SSE2
//! baseline on x86-64, so it gets an AVX2 dispatch (eight lanes) with the
//! scalar loop as fallback. Every path rounds `f32`→reduced to nearest, ties to
//! even, including at the transition from the vector prefix to the scalar tail.

use super::{narrow, widen};

/// Widen a slice of `binary16` bit patterns into `f32`, writing
/// `min(src.len(), dst.len())` elements.
/// The dispatch is `#[inline]` on purpose: it is a feature probe and a call,
/// and a consumer that already runs inside a matching `#[target_feature]`
/// scope can then inline the accelerated body itself, keeping the converted
/// lanes in registers instead of round-tripping them through the caller's
/// buffer. Nothing about the conversion changes; only where it may be placed.
#[inline]
pub(crate) fn widen_f16(src: &[u16], dst: &mut [f32]) {
    #[cfg(target_arch = "x86_64")]
    {
        if has_f16c() {
            // SAFETY: `has_f16c()` confirmed F16C support at runtime; the kernel
            // bounds its reads/writes to the shorter of the two slices.
            unsafe {
                widen_f16_x86(src, dst);
            }
            return;
        }
    }
    let n = src.len().min(dst.len());
    #[cfg(not(all(target_arch = "aarch64", target_feature = "neon", not(miri))))]
    let start = 0;
    #[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
    let start = neon_prefix(n, |i| {
        // SAFETY: each iteration covers eight lanes inside both slices.
        unsafe { widen_eight(src.as_ptr().add(i), dst.as_mut_ptr().add(i)) }
    });
    for i in start..n {
        dst[i] = f32::from_bits(widen::<5, 10>(u32::from(src[i])));
    }
}

/// Narrow a slice of `f32` into `binary16` bit patterns (round to nearest, ties
/// to even), writing `min(src.len(), dst.len())` elements.
/// The dispatch is `#[inline]` on purpose: it is a feature probe and a call,
/// and a consumer that already runs inside a matching `#[target_feature]`
/// scope can then inline the accelerated body itself, keeping the converted
/// lanes in registers instead of round-tripping them through the caller's
/// buffer. Nothing about the conversion changes; only where it may be placed.
#[inline]
pub(crate) fn narrow_f16(src: &[f32], dst: &mut [u16]) {
    #[cfg(target_arch = "x86_64")]
    {
        if has_f16c() {
            // SAFETY: `has_f16c()` confirmed F16C support at runtime; the kernel
            // bounds its reads/writes to the shorter of the two slices.
            unsafe {
                narrow_f16_x86(src, dst);
            }
            return;
        }
    }
    let n = src.len().min(dst.len());
    #[cfg(not(all(target_arch = "aarch64", target_feature = "neon", not(miri))))]
    let start = 0;
    #[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
    let start = neon_prefix(n, |i| {
        // SAFETY: each iteration covers eight lanes inside both slices.
        unsafe { narrow_eight(src.as_ptr().add(i), dst.as_mut_ptr().add(i)) }
    });
    for i in start..n {
        dst[i] = narrow::<5, 10>(src[i].to_bits()) as u16;
    }
}

/// Widen a slice of `bfloat16` bit patterns into `f32`. `bfloat16` is the high
/// 16 bits of the `f32`, so widening is a left shift — exact for every
/// non-NaN value (normals, subnormals, infinity) — and a NaN additionally gets
/// the `f32` quiet bit, bit-identical to the scalar `to_f32` (the hardware
/// conversion rule). The loop autovectorizes to an unpack/shift/compare/or, no
/// F16C needed.
/// The dispatch is `#[inline]` on purpose: it is a feature probe and a call,
/// and a consumer that already runs inside a matching `#[target_feature]`
/// scope can then inline the accelerated body itself, keeping the converted
/// lanes in registers instead of round-tripping them through the caller's
/// buffer. Nothing about the conversion changes; only where it may be placed.
#[inline]
pub(crate) fn widen_bf16(src: &[u16], dst: &mut [f32]) {
    let n = src.len().min(dst.len());
    for i in 0..n {
        let wide = u32::from(src[i]) << 16;
        // Branchless quieting: a NaN is a magnitude above infinity's.
        let is_nan = wide & 0x7FFF_FFFF > 0x7F80_0000;
        dst[i] = f32::from_bits(wide | (u32::from(is_nan) << 22));
    }
}

/// Narrow a slice of `f32` into `bfloat16` bit patterns (round to nearest, ties
/// to even). Branchless per element; on x86-64 with AVX2 the conversion runs
/// eight lanes per iteration, everywhere else the scalar loop (which itself
/// autovectorizes four-wide at the SSE2 baseline).
/// The dispatch is `#[inline]` on purpose: it is a feature probe and a call,
/// and a consumer that already runs inside a matching `#[target_feature]`
/// scope can then inline the accelerated body itself, keeping the converted
/// lanes in registers instead of round-tripping them through the caller's
/// buffer. Nothing about the conversion changes; only where it may be placed.
#[inline]
pub(crate) fn narrow_bf16(src: &[f32], dst: &mut [u16]) {
    #[cfg(target_arch = "x86_64")]
    {
        if has_avx2() {
            // SAFETY: `has_avx2()` confirmed AVX2 support at runtime; the
            // kernel bounds its reads/writes to the shorter of the two slices.
            unsafe {
                narrow_bf16_x86(src, dst);
            }
            return;
        }
    }
    let n = src.len().min(dst.len());
    for i in 0..n {
        dst[i] = round_f32_to_bf16(src[i].to_bits());
    }
}

/// Round an `f32` bit pattern to a `bfloat16` bit pattern, ties to even —
/// bit-identical to `narrow::<8, 7>`.
#[inline]
fn round_f32_to_bf16(bits: u32) -> u16 {
    // Round to nearest, ties to even: add `0x7FFF` plus the retained LSB, then
    // truncate. `wrapping_add` avoids a debug overflow panic on the (discarded)
    // NaN path; no wrap occurs for finite/infinite inputs.
    let rounded = bits.wrapping_add(0x7FFF).wrapping_add((bits >> 16) & 1) >> 16;
    // A NaN keeps its retained payload and is quieted (the bfloat16 quiet bit,
    // `0x40`, is set) — the kernel's rule, which also guarantees a nonzero
    // mantissa so the NaN never collapses to infinity.
    let nan = (bits >> 16) | 0x40;
    let is_nan = (bits & 0x7F80_0000 == 0x7F80_0000) && (bits & 0x007F_FFFF != 0);
    (if is_nan { nan } else { rounded }) as u16
}

/// Runtime AVX2 detection (mirrors `packed::unpack::arch`).
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn has_avx2() -> bool {
    #[cfg(feature = "std")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(feature = "std"))]
    {
        cfg!(target_feature = "avx2")
    }
}

/// Runtime F16C detection (mirrors `packed::unpack::arch`).
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn has_f16c() -> bool {
    #[cfg(feature = "std")]
    {
        std::is_x86_feature_detected!("f16c")
    }
    #[cfg(not(feature = "std"))]
    {
        cfg!(target_feature = "f16c")
    }
}

/// # Safety
/// The running CPU must support F16C. Handles eight lanes per iteration with a
/// scalar remainder; reads/writes stay within the shorter of the two slices.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "f16c")]
unsafe fn widen_f16_x86(src: &[u16], dst: &mut [f32]) {
    use core::arch::x86_64::{_mm256_cvtph_ps, _mm256_storeu_ps, _mm_loadu_si128};

    let n = src.len().min(dst.len());
    let mut i = 0;
    while i + 8 <= n {
        let packed = _mm_loadu_si128(src.as_ptr().add(i).cast());
        let widened = _mm256_cvtph_ps(packed);
        _mm256_storeu_ps(dst.as_mut_ptr().add(i), widened);
        i += 8;
    }
    while i < n {
        dst[i] = f32::from_bits(widen::<5, 10>(u32::from(src[i])));
        i += 1;
    }
}

/// # Safety
/// The running CPU must support F16C. Rounds to nearest (ties to even) via the
/// immediate; scalar remainder; reads/writes stay within the shorter slice.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "f16c")]
unsafe fn narrow_f16_x86(src: &[f32], dst: &mut [u16]) {
    use core::arch::x86_64::{
        _mm256_cvtps_ph, _mm256_loadu_ps, _mm_storeu_si128, _MM_FROUND_TO_NEAREST_INT,
    };

    let n = src.len().min(dst.len());
    let mut i = 0;
    while i + 8 <= n {
        let values = _mm256_loadu_ps(src.as_ptr().add(i));
        // `_MM_FROUND_TO_NEAREST_INT` (0) rounds to nearest, ties to even —
        // matching the scalar kernel and `half`.
        let narrowed = _mm256_cvtps_ph::<{ _MM_FROUND_TO_NEAREST_INT }>(values);
        _mm_storeu_si128(dst.as_mut_ptr().add(i).cast(), narrowed);
        i += 8;
    }
    while i < n {
        dst[i] = narrow::<5, 10>(src[i].to_bits()) as u16;
        i += 1;
    }
}

/// # Safety
/// The running CPU must support AVX2. Handles eight lanes per iteration with a
/// scalar remainder; reads/writes stay within the shorter of the two slices.
/// Bit-identical to [`round_f32_to_bf16`] per lane: the same `0x7FFF`-plus-LSB
/// round-to-nearest-even add and truncation, and the same NaN rule (keep the
/// retained payload and set the bfloat16 quiet bit), replicated branchlessly
/// with compare masks.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn narrow_bf16_x86(src: &[f32], dst: &mut [u16]) {
    use core::arch::x86_64::{
        _mm256_add_epi32, _mm256_and_si256, _mm256_blendv_epi8, _mm256_castsi256_si128,
        _mm256_cmpeq_epi32, _mm256_loadu_si256, _mm256_or_si256, _mm256_packus_epi32,
        _mm256_permute4x64_epi64, _mm256_set1_epi32, _mm256_srli_epi32, _mm256_xor_si256,
        _mm_storeu_si128,
    };

    let n = src.len().min(dst.len());
    let zero = _mm256_set1_epi32(0);
    let ones = _mm256_cmpeq_epi32(zero, zero);
    let round_bias = _mm256_set1_epi32(0x7FFF);
    let one = _mm256_set1_epi32(1);
    let quiet_bit = _mm256_set1_epi32(0x40);
    let exp_mask = _mm256_set1_epi32(0x7F80_0000);
    let mant_mask = _mm256_set1_epi32(0x007F_FFFF);
    let mut i = 0;
    while i + 8 <= n {
        // SAFETY: the loop guard keeps eight lanes inside both slices.
        let bits = unsafe { _mm256_loadu_si256(src.as_ptr().add(i).cast()) };
        let high = _mm256_srli_epi32(bits, 16);
        let lsb = _mm256_and_si256(high, one);
        let rounded = _mm256_srli_epi32(
            _mm256_add_epi32(_mm256_add_epi32(bits, round_bias), lsb),
            16,
        );
        // NaN substitute: `high` with the bfloat16 quiet bit set, as in
        // `round_f32_to_bf16`.
        let nan = _mm256_or_si256(high, quiet_bit);
        let exp_full = _mm256_cmpeq_epi32(_mm256_and_si256(bits, exp_mask), exp_mask);
        let mant_zero = _mm256_cmpeq_epi32(_mm256_and_si256(bits, mant_mask), zero);
        let is_nan = _mm256_and_si256(exp_full, _mm256_xor_si256(mant_zero, ones));
        let selected = _mm256_blendv_epi8(rounded, nan, is_nan);
        // Values fit `u16` exactly, so the saturating pack is lossless;
        // packing a vector with itself then permuting qwords undoes the
        // 128-bit-lane interleave, leaving lanes 0..8 in the low half.
        let packed = _mm256_permute4x64_epi64(_mm256_packus_epi32(selected, selected), 0xD8);
        // SAFETY: the loop guard keeps eight lanes inside both slices.
        unsafe {
            _mm_storeu_si128(
                dst.as_mut_ptr().add(i).cast(),
                _mm256_castsi256_si128(packed),
            );
        }
        i += 8;
    }
    while i < n {
        dst[i] = round_f32_to_bf16(src[i].to_bits());
        i += 1;
    }
}

/// Convert complete blocks only in the default floating-point environment.
/// FCVTN honors rounding direction, and both instructions observe DN and AHP.
/// Reject all nonzero controls (including trap enables) without changing FPCR.
/// Save and restore sticky flags once per slice, never once per block.
#[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
#[inline]
fn neon_prefix(n: usize, mut block: impl FnMut(usize)) -> usize {
    use core::arch::asm;

    let end = n & !7;
    if end == 0 {
        return 0;
    }
    let control: u64;
    // SAFETY: read-only access to the current thread's control register.
    unsafe { asm!("mrs {}, fpcr", out(reg) control, options(nostack, preserves_flags)) };
    if control != 0 {
        return 0;
    }

    let status: u64;
    // SAFETY: the two private block operations below cannot unwind. Keep
    // the asm barriers around them, even when this function is inlined.
    unsafe { asm!("mrs {}, fpsr", out(reg) status, options(nostack, preserves_flags)) };
    let mut i = 0;
    while i < end {
        block(i);
        i += 8;
    }
    // SAFETY: restore exactly this thread's incoming status, including QC.
    unsafe { asm!("msr fpsr, {}", in(reg) status, options(nostack)) };
    end
}

/// # Safety
/// The pointers must allow nonoverlapping reads and writes of eight lanes.
#[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
#[inline]
unsafe fn widen_eight(src: *const u16, dst: *mut f32) {
    // SAFETY: LD1 and ST1 access exactly the specified lanes. All vector
    // temporaries are declared clobbered. Conversion may set FPSR flags.
    unsafe {
        core::arch::asm!(
            "ld1 {{v0.8h}}, [{src}]",
            "fcvtl v1.4s, v0.4h",
            "fcvtl2 v2.4s, v0.8h",
            "st1 {{v1.4s, v2.4s}}, [{dst}]",
            src = in(reg) src,
            dst = in(reg) dst,
            out("v0") _,
            out("v1") _,
            out("v2") _,
            options(nostack),
        );
    }
}

/// # Safety
/// The pointers must allow nonoverlapping reads and writes of eight lanes.
#[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
#[inline]
unsafe fn narrow_eight(src: *const f32, dst: *mut u16) {
    // SAFETY: LD1 and ST1 access exactly the specified lanes. All vector
    // temporaries are declared clobbered. Conversion may set FPSR flags.
    unsafe {
        core::arch::asm!(
            "ld1 {{v0.4s, v1.4s}}, [{src}]",
            "fcvtn v2.4h, v0.4s",
            "fcvtn2 v2.8h, v1.4s",
            "st1 {{v2.8h}}, [{dst}]",
            src = in(reg) src,
            dst = in(reg) dst,
            out("v0") _,
            out("v1") _,
            out("v2") _,
            options(nostack),
        );
    }
}

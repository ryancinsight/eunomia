//! Baseline NEON binary16 conversion. Avoid a serializing FPSR write for
//! small buffers. The short kernels load the first and last four lanes of
//! a 4..=8 lane span. Overlapping stores always write the same result.

use core::arch::{aarch64::*, asm};

#[inline]
fn default_controls() -> bool {
    let control: u64;
    // SAFETY: read-only access to the current thread's control register.
    unsafe { asm!("mrs {}, fpcr", out(reg) control, options(nostack, preserves_flags)) };
    control == 0
}

#[inline]
pub(super) fn widen(src: &[u16], dst: &mut [f32]) -> usize {
    let n = src.len().min(dst.len());
    if n < 4 || !default_controls() {
        return 0;
    }
    if n < 12 {
        let count = n.min(8);
        let last = count - 4;
        // SAFETY: both four-lane ranges end at or before count. Quiet any
        // signaling NaNs before FCVTL. All other conversions are exact,
        // including subnormals, so no floating-point exception is possible.
        unsafe {
            let bits = vcombine_u16(vld1_u16(src.as_ptr()), vld1_u16(src.as_ptr().add(last)));
            let nan = vcgtq_u16(vshlq_n_u16::<1>(bits), vdupq_n_u16(0xf800));
            let quiet = vorrq_u16(bits, vandq_u16(nan, vdupq_n_u16(0x0200)));
            let (lo, hi): (float32x4_t, float32x4_t);
            asm!(
                "fcvtl {lo:v}.4s, {bits:v}.4h",
                "fcvtl2 {hi:v}.4s, {bits:v}.8h",
                bits = in(vreg) quiet,
                lo = out(vreg) lo,
                hi = out(vreg) hi,
                options(nostack),
            );
            vst1q_f32(dst.as_mut_ptr(), lo);
            vst1q_f32(dst.as_mut_ptr().add(last), hi);
        }
        return count;
    }
    blocks(n, |i| {
        // SAFETY: blocks provides eight lanes inside each slice. Declare all
        // vector temporaries and allow the conversion to set sticky flags.
        unsafe {
            asm!(
                "ld1 {{v0.8h}}, [{src}]",
                "fcvtl v1.4s, v0.4h",
                "fcvtl2 v2.4s, v0.8h",
                "st1 {{v1.4s, v2.4s}}, [{dst}]",
                src = in(reg) src.as_ptr().add(i),
                dst = in(reg) dst.as_mut_ptr().add(i),
                out("v0") _, out("v1") _, out("v2") _,
                options(nostack),
            );
        }
    });
    n
}

/// Round four normal-range magnitudes. RSHRN adds half a unit before
/// shifting. Subtracting one when the retained bit is even changes only
/// exact ties. The caller rebiases after combining both halves.
#[inline]
#[target_feature(enable = "neon")]
fn round_four(x: uint32x4_t) -> uint16x4_t {
    let even = vbicq_u32(vdupq_n_u32(1), vshrq_n_u32::<13>(x));
    vrshrn_n_u32::<13>(vsubq_u32(x, even))
}

#[inline]
pub(super) fn narrow(src: &[f32], dst: &mut [u16]) -> usize {
    let n = src.len().min(dst.len());
    if n < 4 {
        return 0;
    }
    if n < 12 {
        let count = n.min(8);
        let last = count - 4;
        // SAFETY: both loads and both stores are wholly inside count.
        // Integer-only conversion neither reads nor modifies the FP state.
        unsafe {
            let x = vreinterpretq_u32_f32(vld1q_f32(src.as_ptr()));
            let y = vreinterpretq_u32_f32(vld1q_f32(src.as_ptr().add(last)));
            let high = vcombine_u16(vshrn_n_u32::<16>(x), vshrn_n_u32::<16>(y));
            let mag = vandq_u16(high, vdupq_n_u16(0x7fff));
            // Raw exponents 113..=142. Unsigned subtraction rejects smaller
            // magnitudes by wraparound. Rounding may carry into infinity.
            if vmaxvq_u16(vsubq_u16(mag, vdupq_n_u16(0x3880))) < 0x0f00 {
                let rounded = vcombine_u16(round_four(x), round_four(y));
                // Subtract (127 - 15) << 10 modulo 2^15, then replace bit
                // 15 with the original sign. -0x1c000 mod 0x8000 = 0x4000.
                let biased = vaddq_u16(rounded, vdupq_n_u16(0x4000));
                let bits = vbslq_u16(vdupq_n_u16(0x8000), high, biased);
                vst1_u16(dst.as_mut_ptr(), vget_low_u16(bits));
                vst1_u16(dst.as_mut_ptr().add(last), vget_high_u16(bits));
                return count;
            }
        }
    }
    if n < 8 || !default_controls() {
        return 0;
    }
    blocks(n, |i| {
        // SAFETY: blocks provides eight lanes inside each slice.
        unsafe {
            asm!(
                "ld1 {{v0.4s, v1.4s}}, [{src}]",
                "fcvtn v2.4h, v0.4s",
                "fcvtn2 v2.8h, v1.4s",
                "st1 {{v2.8h}}, [{dst}]",
                src = in(reg) src.as_ptr().add(i),
                dst = in(reg) dst.as_mut_ptr().add(i),
                out("v0") _, out("v1") _, out("v2") _,
                options(nostack),
            );
        }
    });
    n
}

/// For n >= 8, cover an incomplete suffix with a final in-bounds block.
/// Repeated lanes read the same immutable source. Save FPSR once per call.
#[inline]
fn blocks(n: usize, mut block: impl FnMut(usize)) {
    let status: u64;
    // SAFETY: both private block operations are non-unwinding.
    unsafe { asm!("mrs {}, fpsr", out(reg) status, options(nostack, preserves_flags)) };
    let mut i = 0;
    while i + 16 <= n {
        block(i);
        block(i + 8);
        i += 16;
    }
    if i + 8 <= n {
        block(i);
        i += 8;
    }
    if i < n {
        block(n - 8);
    }
    // SAFETY: restore exactly the saved thread-local flags, including QC.
    unsafe { asm!("msr fpsr, {}", in(reg) status, options(nostack)) };
}

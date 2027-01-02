//! Bit-level bulk checks, independent of the production conversion kernel.
mod support;
use eunomia::F16;

fn wide(h: u16) -> u32 {
    let bits = u32::from(h);
    if support::is_nan::<5, 10>(bits) {
        ((bits & 0x8000) << 16) | 0x7fc0_0000 | ((bits & 0x03ff) << 13)
    } else {
        support::widen::<5, 10>(bits)
    }
}

fn half(bits: u32) -> u16 {
    if bits & 0x7fff_ffff > 0x7f80_0000 {
        (((bits >> 16) & 0x8000) | 0x7e00 | ((bits >> 13) & 0x03ff)) as u16
    } else {
        support::narrow::<5, 10>(bits) as u16
    }
}

#[test]
fn every_encoding_and_signed_rounding_boundary() {
    let src: Vec<_> = (0..=u16::MAX).map(F16).collect();
    let mut dst = vec![0.0; src.len()];
    F16::widen_slice(&src, &mut dst);
    // Exercise the short converters separately, including signaling NaNs.
    for (input, expected) in src.chunks_exact(8).zip(dst.chunks_exact(8)) {
        let mut small = [0.0; 8];
        F16::widen_slice(input, &mut small);
        for (a, b) in small.iter().zip(expected) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
    for (x, y) in src.iter().zip(&dst) {
        assert_eq!(y.to_bits(), wide(x.0), "half={:04x}", x.0);
    }

    let mut inputs = Vec::new();
    for sign in [0, 1 << 31] {
        for h in 0..0x7c00 {
            // Adjacent finite values and their midpoint are exact in f32.
            // The hypothetical next binade starts at 65536.
            let lo = f32::from_bits(wide(h));
            let hi = if h == 0x7bff {
                65536.0
            } else {
                f32::from_bits(wide(h + 1))
            };
            let mid = ((lo + hi) * 0.5).to_bits();
            for bits in [mid - 1, mid, mid + 1] {
                inputs.push(f32::from_bits(sign | bits));
            }
        }
        for payload in 0..1024 {
            for low in [0, 1, 0x1fff] {
                inputs.push(f32::from_bits(sign | 0x7f80_0000 | (payload << 13) | low));
            }
        }
    }
    let mut out = vec![F16(0); inputs.len()];
    F16::narrow_slice(&inputs, &mut out);
    for (input, expected) in inputs.chunks_exact(8).zip(out.chunks_exact(8)) {
        let mut small = [F16(0); 8];
        F16::narrow_slice(input, &mut small);
        for (a, b) in small.iter().zip(expected) {
            assert_eq!(a.0, b.0);
        }
    }
    for (x, y) in inputs.iter().zip(out) {
        assert_eq!(y.0, half(x.to_bits()), "single={:08x}", x.to_bits());
    }
}

#[test]
fn unequal_offset_slices_leave_canaries_intact() {
    let mut seed = 0x86a9_41efu32;
    let floats: [f32; 40] = core::array::from_fn(|_| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f32::from_bits(seed)
    });
    let halves = floats.map(|x| F16(x.to_bits() as u16));
    for offset in 0..8 {
        for n in 0..=32 {
            for (a, b) in [(n, n), (n, n + 1), (n + 1, n)] {
                let mut w = [f32::from_bits(42); 36];
                let mut h = [F16(42); 36];
                F16::widen_slice(&halves[offset..offset + a], &mut w[1..=b]);
                F16::narrow_slice(&floats[offset..offset + a], &mut h[1..=b]);
                for j in 0..36 {
                    let expected = if (1..=n).contains(&j) {
                        let k = offset + j - 1;
                        (wide(halves[k].0), half(floats[k].to_bits()))
                    } else {
                        (42, 42)
                    };
                    assert_eq!((w[j].to_bits(), h[j].0), expected);
                }
            }
        }
    }
}

#[cfg(all(target_arch = "aarch64", target_feature = "neon", not(miri)))]
mod arm {
    use super::{half, wide, F16};
    use core::arch::asm;

    #[derive(Debug, PartialEq)]
    struct State(u64, u64);

    fn read() -> State {
        let (fpcr, fpsr);
        // SAFETY: only read the current thread's registers.
        unsafe {
            asm!("mrs {}, fpcr", "mrs {}, fpsr", out(reg) fpcr, out(reg) fpsr, options(nostack, preserves_flags));
        }
        State(fpcr, fpsr)
    }

    struct Restore(State);
    impl Drop for Restore {
        fn drop(&mut self) {
            // SAFETY: same thread, exact incoming control and sticky flags.
            unsafe {
                asm!("msr fpcr, {}", "msr fpsr, {}", in(reg) self.0.0, in(reg) self.0.1, options(nostack));
            }
        }
    }

    #[test]
    fn vector_and_tail_preserve_bits_controls_and_sticky_flags() {
        let h = [
            0xfe35, 0x7c00, 0x7c01, 1, 0x8000, 0x03ff, 0x7bff, 0x7fff, 0xfe35,
        ]
        .map(F16);
        let f = [
            0x3f80_1000,
            0x3f80_3000,
            0xbf80_1000,
            0xffc6_6000,
            0x7f80_0001,
            0x477f_f000,
            1,
            0x3380_0000,
            0x3f80_1000,
        ]
        .map(f32::from_bits);
        let h: [F16; 35] = core::array::from_fn(|i| h[i % h.len()]);
        let f: [f32; 35] = core::array::from_fn(|i| f[i % f.len()]);
        let expected_w = h.map(|v| wide(v.0));
        let expected_n = f.map(|v| half(v.to_bits()));
        for mode in [
            0u64,
            1 << 22,
            2 << 22,
            3 << 22,
            1 << 25,
            1 << 26,
            1 << 24,
            1 << 19,
            1,
            2,
        ] {
            for len in [4, 7, 8, 9, 12, 16, 31, 35] {
                let mut w = [0.; 35];
                let mut n = [F16(0); 35];
                let restore = Restore(read());
                // SAFETY: no trap enables. Only bit transport and the functions
                // under test run before restoration. Unsupported bits read as zero.
                unsafe {
                    asm!("msr fpcr, {}", "msr fpsr, {}", in(reg) mode, in(reg) 0x0800_0002u64, options(nostack));
                }
                let before = read();
                F16::widen_slice(&h[..len], &mut w);
                let after_w = read();
                F16::narrow_slice(&f[..len], &mut n);
                let after_n = read();
                drop(restore);
                assert_eq!(before, after_w);
                assert_eq!(before, after_n);
                assert_eq!(w.map(f32::to_bits)[..len], expected_w[..len], "{before:?}");
                assert_eq!(n.map(|v| v.0)[..len], expected_n[..len], "{before:?}");
            }
        }
    }
}

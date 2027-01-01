use eunomia::F16;
use std::ffi::c_void;
unsafe extern "C" {
    fn mmap(p: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: i64)
        -> *mut c_void;
    fn mprotect(p: *mut c_void, len: usize, prot: i32) -> i32;
    fn munmap(p: *mut c_void, len: usize) -> i32;
    fn getpagesize() -> i32;
}
struct Pages(*mut u8, usize);
impl Pages {
    fn new() -> Self {
        unsafe {
            let sz = getpagesize() as usize;
            let p = mmap(std::ptr::null_mut(), 3 * sz, 0, 0x22, -1, 0).cast::<u8>();
            assert_ne!(p.addr(), usize::MAX);
            assert_eq!(mprotect(p.add(sz).cast(), sz, 3), 0);
            Self(p, sz)
        }
    }
    fn view<T: Copy>(&mut self, n: usize, right: bool, fill: T) -> &mut [T] {
        let len = n * size_of::<T>();
        assert!(len < self.1);
        unsafe {
            let offset = if right { self.1 - len } else { 0 };
            let addr = self.0.add(self.1 + offset).cast::<T>();
            for i in 0..n {
                addr.add(i).write(fill)
            }
            std::slice::from_raw_parts_mut(addr, n)
        }
    }
}
impl Drop for Pages {
    fn drop(&mut self) {
        unsafe { assert_eq!(munmap(self.0.cast(), self.1 * 3), 0) }
    }
}
fn main() {
    let (mut a, mut b) = (Pages::new(), Pages::new());
    let mut count = 0;
    for x in [false, true] {
        for y in [false, true] {
            for n in 0..=129 {
                for (s, d) in [(n, n), (n + 1, n), (n, n + 1)] {
                    let h = a.view(s, x, F16(0x3c01));
                    let f = b.view(d, y, 42.);
                    F16::widen_slice(h, f);
                    for (j, w) in f.iter().enumerate() {
                        assert_eq!(
                            w.to_bits(),
                            if j < n { 0x3f802000 } else { 42f32.to_bits() }
                        );
                    }
                    let f = a.view(s, x, f32::from_bits(0x3f801000));
                    let h = b.view(d, y, F16(42));
                    F16::narrow_slice(f, h);
                    for (j, w) in h.iter().enumerate() {
                        assert_eq!(w.0, if j < n { 0x3c00 } else { 42 });
                    }
                    count += 2;
                }
            }
        }
    }
    println!("{count} Linux PROT_NONE boundary calls passed");
    let mut inputs = [0f32; 4096];
    let mut outputs = [F16(0); 4096];
    for sign in [0, 1 << 31] {
        for high in 0..2048 {
            for (i, x) in inputs.iter_mut().enumerate() {
                *x = f32::from_bits(sign | 0x7f800000 | (high << 12) | i as u32);
            }
            F16::narrow_slice(&inputs, &mut outputs);
            for (x, y) in inputs.iter().zip(&outputs) {
                let frac = x.to_bits() & 0x7fffff;
                let expected =
                    (sign >> 16) | 0x7c00 | if frac == 0 { 0 } else { 0x200 | (frac >> 13) };
                assert_eq!(u32::from(y.0), expected);
            }
        }
    }
    println!("16777216 binary32 exponent-255 patterns passed (all NaNs and both infinities)");
}

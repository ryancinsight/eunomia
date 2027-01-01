use eunomia::F16;
use std::hint::black_box;
fn main() {
    let mut xs = [0.; 4096];
    let mut out = [F16(0); 4096];
    let mut count = 0u64;
    for sign in [0u32, 1 << 31] {
        for start in (0x38800000..0x47800000).step_by(4096) {
            for (i, v) in xs.iter_mut().enumerate() {
                *v = f32::from_bits(sign | (start + i as u32));
            }
            for (src, dst) in xs.chunks_exact(8).zip(out.chunks_exact_mut(8)) {
                F16::narrow_slice(black_box(src), black_box(dst));
            }
            for (v, y) in xs.iter().zip(out.iter()) {
                let bits = v.to_bits();
                let reference = eunomia::convert::narrow::<5, 10>(bits);
                assert_eq!(reference, u32::from(y.0), "{bits:08x}");
            }
            count += 4096;
        }
        println!("sign {sign:08x} successful, {count} so far");
    }
}

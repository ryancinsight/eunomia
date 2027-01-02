//! Standalone consumer, built once per provider by qualify_binary16.sh.
use eunomia::F16;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
static CALLS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static GLOBAL: Counter = Counter;

// SAFETY: forward the original layout and pointer unchanged. The default
// realloc and alloc_zeroed methods use this allocator's counted alloc.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn measure(label: &str, n: usize, mut run: impl FnMut()) {
    let reps = if cfg!(emulated) {
        3
    } else {
        (1_048_576 / n).max(8)
    };
    let before = CALLS.load(Relaxed);
    run();
    assert_eq!(CALLS.load(Relaxed), before, "first {label} allocated");
    let start = Instant::now();
    for _ in 0..reps {
        run();
    }
    let elapsed = start.elapsed();
    assert_eq!(CALLS.load(Relaxed), before, "repeated {label} allocated");
    if cfg!(emulated) {
        println!("{label},{n},0,untimed");
    } else {
        println!(
            "{label},{n},0,{:.3}",
            elapsed.as_secs_f64() * 1e9 / reps as f64
        );
    }
}

fn main() {
    for n in [4096, 7, 8, 9, 31, 64, 257, 65536, 1048576] {
        let h: Vec<_> = (0..n).map(|i| F16(((i % 4096) * 7 + 1) as u16)).collect();
        let f: Vec<_> = (0..n)
            .map(|i| ((i % 4096) as f32).mul_add(0.013, -20.0))
            .collect();
        let mut w = vec![0.; n];
        let mut q = vec![F16(0); n];
        measure("widen", n, || {
            F16::widen_slice(black_box(&h), black_box(&mut w));
            black_box(&w);
        });
        measure("narrow", n, || {
            F16::narrow_slice(black_box(&f), black_box(&mut q));
            black_box(&q);
        });
        for i in 0..n {
            assert_eq!(
                w[i].to_bits(),
                eunomia::convert::widen::<5, 10>(h[i].0.into())
            );
            assert_eq!(
                u32::from(q[i].0),
                eunomia::convert::narrow::<5, 10>(f[i].to_bits())
            );
        }
        // Interleaved storage round trip, with caller-owned scratch.
        measure("roundtrip", n, || {
            F16::widen_slice(black_box(&h), black_box(&mut w));
            F16::narrow_slice(black_box(&w), black_box(&mut q));
            black_box(&q);
        });
        assert!(q.iter().zip(&h).all(|(a, b)| a.0 == b.0));
    }
}

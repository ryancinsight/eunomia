//! Isolated performance and allocation checks for the pinned Apollo bridge.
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

mod precision_bridge;
use eunomia::Complex;
use precision_bridge::run_via_complex32;
fn main() {
    for n in [4, 32, 2048, 2049, 32768] {
        let mut data: Vec<_> = (0..n)
            .map(|i| {
                Complex::new(
                    F16((i % 4096 * 7 + 1) as u16),
                    F16((i % 4096 * 5 + 1) as u16),
                )
            })
            .collect();
        let source = data.clone();
        let mut run = || {
            run_via_complex32(black_box(&mut data), |samples| {
                for v in samples {
                    let re = v.re;
                    v.re = -v.im;
                    v.im = re;
                }
            })
        };
        let cold = CALLS.load(Relaxed);
        run();
        let cold_count = CALLS.load(Relaxed) - cold;
        let reps = if cfg!(target_arch = "aarch64") && std::env::var_os("UNTIMED").is_some() {
            3
        } else {
            (2_097_152 / n).max(4) - 1
        };
        let before = CALLS.load(Relaxed);
        let start = Instant::now();
        for _ in 0..reps {
            run();
        }
        let t = start.elapsed();
        let calls = CALLS.load(Relaxed) - before;
        assert_eq!(calls, 0);
        for (a, b) in data.iter().zip(source) {
            let mut re = b.re.0;
            let mut im = b.im.0;
            for _ in 0..(reps + 1) % 4 {
                (re, im) = (im ^ 0x8000, re);
            }
            assert_eq!((a.re.0, a.im.0), (re, im));
        }
        if std::env::var_os("UNTIMED").is_some() {
            println!("{n},{cold_count},{calls},untimed");
        } else {
            println!(
                "{n},{cold_count},{calls},{:.3}",
                t.as_secs_f64() * 1e9 / reps as f64
            );
        }
    }
}

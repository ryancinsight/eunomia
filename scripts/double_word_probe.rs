use eunomia::{DoubleWord as D, RealElement};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

struct Count;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
// SAFETY: delegate each operation to System with the original pointer,
// layout and size. Counting uses a nonallocating atomic operation.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, s: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(p, l, s) }
    }
}
#[global_allocator]
static A: Count = Count;

fn main() {
    let t = |n| D::from_f64(f64::from_bits(n));
    let d = D::from_f64;
    let h = d(0.5);
    let u = 2f64.powi(-54);
    let calls = 100_000;
    let mixed = [D::from_raw(1., u), D::from_raw(1., -u)];
    for (case, x, y, z) in [
        ("promoted", [d(3.125), d(1.25)], [d(0.25); 2], d(1.25)),
        ("nonzero_lo", mixed, mixed, d(1.25)),
        ("subnormal", [t(3), t(1)], [h, h], t(1)),
        ("opposite", [d(f64::MAX); 2], [d(2.); 2], t(1)),
        (
            "rescaled_opposite",
            [d(f64::MAX), d(f64::MAX / 2.)],
            [d(2.), d(4.)],
            t(1),
        ),
        (
            "general_pair",
            mixed,
            [D::from_raw(1.5, -u), D::from_raw(1.25, u)],
            d(0.625),
        ),
        (
            "wide_spill",
            [d(f64::MAX), d(f64::MAX.next_down())],
            [d(2.); 2],
            t(1),
        ),
        (
            "dense",
            [D::from_raw(1.125, u.next_up()), D::from_raw(1.75, -u)],
            [D::from_raw(1.375, -u), D::from_raw(1.5, u.next_down())],
            d(0.375),
        ),
    ] {
        let mut runs = [0u128; 11];
        let mut alloc = 0;
        for r in &mut runs {
            let start = Instant::now();
            let before = ALLOCS.load(Relaxed);
            for _ in 0..calls {
                black_box(D::fused_product_difference(
                    black_box(x),
                    black_box(y),
                    black_box(z),
                ));
            }
            alloc += ALLOCS.load(Relaxed) - before;
            *r = start.elapsed().as_nanos();
        }
        runs.sort_unstable();
        println!(
            "{case} median ns/call {:.2}, allocation calls {alloc}",
            runs[5] as f64 / calls as f64
        );
        assert_eq!(alloc, 0);
    }
}

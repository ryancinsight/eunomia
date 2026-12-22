//! Error-free transformations shared by the native kernels.

/// Knuth's two-sum: `a + b = s + e` exactly, for finite `a`, `b` whose sum
/// does not overflow.
#[inline(always)]
pub(crate) fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let b_virtual = s - a;
    let a_virtual = s - b_virtual;
    (s, (a - a_virtual) + (b - b_virtual))
}

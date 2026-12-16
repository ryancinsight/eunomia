//! The whole-product kernels behind `mul_correctly_rounded` (#353), checked
//! against the exact kernel's two components for every case the sweeps draw.

use super::*;
use crate::impls::native_fused::product;

/// The formats' whole-product kernels, each strategy whatever the target
/// selects: `mul_add` is correctly rounded with or without hardware fused
/// multiply-add, so the fused residuals are exact everywhere, only slower
/// without it.
pub(super) trait Whole: Sized + Copy {
    /// Whether the kernel certifies every finite product with a finite
    /// result (`f32`, whose products are exact in `f64`).
    const CERTIFIES_FINITE: bool;
    /// The selected kernel first, then every other residual strategy. A NaN
    /// marks a component the kernel left to the per-component path.
    fn kernels(left: [Self; 2], right: [Self; 2]) -> std::vec::Vec<[Self; 2]>;
}

impl Whole for f64 {
    const CERTIFIES_FINITE: bool = false;
    fn kernels(left: [Self; 2], right: [Self; 2]) -> std::vec::Vec<[Self; 2]> {
        std::vec![
            product::binary64(left, right),
            product::split_pair(left, right),
            #[cfg(feature = "std")]
            product::fused_pair(left, right),
        ]
    }
}

impl Whole for f32 {
    const CERTIFIES_FINITE: bool = true;
    fn kernels(left: [Self; 2], right: [Self; 2]) -> std::vec::Vec<[Self; 2]> {
        std::vec![product::binary32(left, right)]
    }
}

/// Every kernel's certified components against `expected`, the exact
/// kernel's raw components for the `-0` addend of a product.
pub(super) fn check<T: Exact>(tally: &mut Tally, left: [T; 2], right: [T; 2], expected: [u64; 2]) {
    let kernels = T::kernels(left, right);
    let raw = |pair: [T; 2]| pair.map(T::to_raw);
    for (index, kernel) in kernels.iter().enumerate() {
        for (component, expected) in kernel.iter().zip(expected) {
            if !component.is_nan() {
                assert_eq!(
                    component.to_raw(),
                    expected,
                    "whole-product kernel {index} left={:x?} right={:x?}",
                    raw(left),
                    raw(right)
                );
            }
        }
    }
    let selected = kernels[0];
    tally.whole_products += 1;
    if selected.iter().all(|component| !component.is_nan()) {
        tally.whole_certified += 1;
    }
    let finite = left.iter().chain(&right).all(|value| value.is_finite())
        && expected.iter().all(|&bits| T::from_raw(bits).is_finite());
    if T::CERTIFIES_FINITE && finite {
        assert!(
            selected.iter().all(|component| !component.is_nan()),
            "finite product left={:x?} right={:x?} not certified",
            raw(left),
            raw(right)
        );
    }
}

/// The selected kernel must carry the ordinary and zero-factor products, or
/// the speed-up has silently regressed to the per-component path.
pub(super) fn assert_coverage(name: &str, tally: &Tally) {
    if matches!(name, "ordinary" | "zero factors") {
        let share = tally.whole_certified as f64 / tally.whole_products as f64;
        assert!(share > 0.999, "{name}: whole-product share {share}");
    }
}

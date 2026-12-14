//! Wrapper float methods must resolve under `use eunomia::*`.
//!
//! `F32` and `F64` implement both [`ComplexField`] (through the blanket impl for
//! real fields) and [`NumericElement`]/[`FloatElement`], so with every trait in
//! scope a bare method call used to be ambiguous (E0034). Inherent forwarding
//! methods resolve the call before trait lookup.

#![allow(clippy::float_cmp)]

use eunomia::*;

macro_rules! glob_method_contract {
    ($name:ident, $wrapper:ident, $prim:ty) => {
        #[test]
        fn $name() {
            let x = $wrapper(0.75);
            let y = $wrapper(1.5);

            // Square root is correctly rounded, so it matches the primitive exactly.
            assert_eq!(x.sqrt().0, <$prim>::sqrt(0.75));
            assert_eq!(x.exp().0, <$prim as FloatElement>::exp(0.75));
            assert_eq!(x.ln().0, <$prim as FloatElement>::ln(0.75));
            assert_eq!(x.sin().0, <$prim as FloatElement>::sin(0.75));
            assert_eq!(x.cos().0, <$prim as FloatElement>::cos(0.75));
            assert_eq!(x.powf(y).0, <$prim as FloatElement>::powf(0.75, 1.5));

            // The inherent methods are the trait implementations, not a second kernel.
            assert_eq!(x.sqrt(), <$wrapper as NumericElement>::sqrt(x));
            assert_eq!(x.sqrt(), <$wrapper as ComplexField>::sqrt(x));
            assert_eq!(x.exp(), <$wrapper as FloatElement>::exp(x));
            assert_eq!(x.ln(), <$wrapper as ComplexField>::ln(x));
            assert_eq!(x.powf(y), <$wrapper as FloatElement>::powf(x, y));
            assert_eq!(x.sin(), <$wrapper as ComplexField>::sin(x));
            assert_eq!(x.cos(), <$wrapper as FloatElement>::cos(x));
            assert!($wrapper(-1.0).sqrt().0.is_nan());
        }
    };
}

glob_method_contract!(f32_wrapper_methods_resolve_under_glob_import, F32, f32);
glob_method_contract!(f64_wrapper_methods_resolve_under_glob_import, F64, f64);

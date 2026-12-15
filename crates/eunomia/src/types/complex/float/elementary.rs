//! Principal branches. Work in the native width, promoting small formats once.
use super::{Complex, FloatElement, Neg};

macro_rules! elementary {
    ($($name:ident),*) => {
        impl<T: FloatElement + Neg<Output=T>> Complex<T> {
            $(
                #[doc = concat!("Principal complex `", stringify!($name), "`, preserving the signed side of branch cuts.")]
                #[inline]
                pub fn $name(self) -> Self {
                    if T::BYTE_WIDTH <= 4 {
                        let (x,y)=single::$name(self.re.to_f32(),self.im.to_f32());
                        Self::new(T::from_f32(x),T::from_f32(y))
                    } else {
                        let (x,y)=double::$name(self.re.to_f64(),self.im.to_f64());
                        Self::new(T::from_f64(x),T::from_f64(y))
                    }
                }
            )*
        }
    };
}
elementary!(
    exp2, exp_m1, ln_1p, log2, log10, tan, sinh, cosh, asin, acos, atan, asinh, acosh, atanh
);

mod single {
    use super::Complex;
    use core::f32::consts::{FRAC_PI_2, LN_10, LN_2};
    type F = f32;
    use libm::{
        asinhf as real_asinh, atan2f as atan2, exp2f as real_exp2, expf as exp, expm1f as expm1,
        hypotf as hypot, log1pf as log1p, logf as ln, sincosf as sincos, sinf as sin,
        sqrtf as sqrt, tanf as libm_tan, tanhf as real_tanh,
    };
    include!("elementary/kernels.rs");
}
mod double {
    use super::Complex;
    use core::f64::consts::{FRAC_PI_2, LN_10, LN_2};
    type F = f64;
    use libm::{
        asinh as real_asinh, atan2, exp, exp2 as real_exp2, expm1, hypot, log as ln, log1p, sin,
        sincos, sqrt, tan as libm_tan, tanh as real_tanh,
    };
    include!("elementary/kernels.rs");
}

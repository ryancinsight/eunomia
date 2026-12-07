//! `private::Sealed` impls for the primitive scalar types.

use crate::traits::private;

impl private::Sealed for f32 {}
impl private::Sealed for f64 {}
impl private::Sealed for u8 {}
impl private::Sealed for u16 {}
impl private::Sealed for u32 {}
impl private::Sealed for u64 {}
impl private::Sealed for usize {}

macro_rules! impl_signed_sealed {
    ($($ty:ty),+ $(,)?) => {$(
        impl private::Sealed for $ty {
            #[inline]
            fn to_signed_integer(self) -> Option<i128> {
                Some(self as i128)
            }

            #[inline]
            fn from_signed_integer(value: i128) -> Option<Self> {
                Self::try_from(value).ok()
            }
        }
    )+};
}

impl_signed_sealed!(i8, i16, i32, i64, isize);

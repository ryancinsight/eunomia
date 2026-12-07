use core::cmp::Ordering;

#[inline]
pub(super) fn relative_eq(a: f64, b: f64, absolute: f64, relative: f64) -> bool {
    if a == b {
        return true;
    }
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let diff = (a - b).abs();
    let scale = a.abs().max(b.abs());
    // Rounded values that differ are already strictly ordered by monotonic
    // IEEE rounding. Only a rounded tie needs the exact dyadic calculation.
    if diff < absolute
        || diff == absolute && (absolute.is_infinite() || absolute_tie(a, b, absolute, scale))
    {
        return true;
    }
    let limit = relative * scale;
    diff < limit || diff == limit && (relative.is_infinite() || relative_tie(a, b, relative, scale))
}

#[cold]
fn absolute_tie(a: f64, b: f64, tolerance: f64, scale: f64) -> bool {
    exact_within(a, b, scale, Dyadic::from_abs(tolerance))
}

#[cold]
fn relative_tie(a: f64, b: f64, tolerance: f64, scale: f64) -> bool {
    exact_within(
        a,
        b,
        scale,
        Dyadic::from_abs(tolerance).multiply(Dyadic::from_abs(scale)),
    )
}

fn exact_within(a: f64, b: f64, scale: f64, bound: Dyadic) -> bool {
    let large = Dyadic::from_abs(scale);
    let small = Dyadic::from_abs(a.abs().min(b.abs()));
    if a.is_sign_negative() == b.is_sign_negative() {
        // For equal signs, large - small <= bound iff large <= small + bound.
        compare_sum(small, bound, large) != Ordering::Less
    } else {
        compare_sum(large, small, bound) != Ordering::Greater
    }
}

#[derive(Clone, Copy)]
struct Dyadic {
    significand: u128,
    exponent: i32,
}

impl Dyadic {
    // Exact magnitude of a finite binary64 number, including subnormals.
    fn from_abs(value: f64) -> Self {
        let bits = value.abs().to_bits();
        let fraction = bits & ((1_u64 << 52) - 1);
        let field = i32::from(u16::try_from(bits >> 52).expect("binary64 exponent fits u16"));
        if field == 0 {
            Self {
                significand: u128::from(fraction),
                exponent: -1074,
            }
        } else {
            Self {
                significand: u128::from(fraction | (1_u64 << 52)),
                exponent: field - 1075,
            }
        }
    }

    fn multiply(self, rhs: Self) -> Self {
        Self {
            significand: self.significand * rhs.significand,
            exponent: self.exponent + rhs.exponent,
        }
    }

    fn top_bit(self) -> i32 {
        self.exponent + 127
            - i32::try_from(self.significand.leading_zeros()).expect("at most 128 bits")
    }

    fn cmp(self, rhs: Self) -> Ordering {
        if self.significand == 0 || rhs.significand == 0 {
            return self.significand.cmp(&rhs.significand);
        }
        self.top_bit().cmp(&rhs.top_bit()).then_with(|| {
            let left = self.significand << self.significand.leading_zeros();
            let right = rhs.significand << rhs.significand.leading_zeros();
            left.cmp(&right)
        })
    }
}

// Compare a + b with bound without materializing a potentially enormous
// exponent gap. Subtract the larger term from a nearby bound, then compare
// the remainder with the smaller term. Each original significand is at most
// 106 bits, so the aligned subtraction occupies at most 107 bits.
fn compare_sum(a: Dyadic, b: Dyadic, bound: Dyadic) -> Ordering {
    let (large, small) = if a.cmp(b) == Ordering::Less {
        (b, a)
    } else {
        (a, b)
    };
    match large.cmp(bound) {
        Ordering::Greater => Ordering::Greater,
        Ordering::Equal => small.significand.cmp(&0),
        Ordering::Less if large.significand == 0 || bound.top_bit() - large.top_bit() > 1 => {
            Ordering::Less
        }
        Ordering::Less => {
            let exponent = large.exponent.min(bound.exponent);
            let bound_aligned = bound.significand << (bound.exponent - exponent);
            let large_aligned = large.significand << (large.exponent - exponent);
            small.cmp(Dyadic {
                significand: bound_aligned - large_aligned,
                exponent,
            })
        }
    }
}

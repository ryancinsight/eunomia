//! Exercise both words against the independent sign-magnitude oracle.
//! Only finite operands here. Logical signed zeros and specials have
//! separate bit-level checks because zero padding has no numeric weight.
use super::{Random, BINARY64};
use eunomia::{DoubleWord as D, NumericElement, RealElement};

fn bits(x: D) -> [u64; 2] {
    [x.hi.to_bits(), x.lo.to_bits()]
}

fn oracle(left: &[D], right: &[D]) -> [u64; 2] {
    let mut a = vec![];
    let mut b = vec![];
    for (x, y) in left.iter().zip(right) {
        for u in [x.hi, x.lo] {
            for v in [y.hi, y.lo] {
                a.push(u.to_bits());
                b.push(v.to_bits());
            }
        }
    }
    let head = BINARY64.dot(&a, &b);
    let hi = f64::from_bits(head);
    if !hi.is_finite() || hi == 0.0 {
        return [head, 0];
    }
    a.push((-hi).to_bits());
    b.push(1f64.to_bits());
    let tail = BINARY64.dot(&a, &b);
    [head, if f64::from_bits(tail) == 0.0 { 0 } else { tail }]
}

#[test]
fn issue_407_both_orders_and_signs() {
    let t = |n| D::from_f64(f64::from_bits(n));
    let half = D::from_f64(0.5);
    for base in [0, (1 << 52) - 2, 1 << 52] {
        let (x, y) = (t(base + 1), t(base + 3));
        for (a, b) in [(x, y), (y, x), (-x, -y), (-y, -x)] {
            let expected = bits(D::from_f64(f64::from_bits(base + 2).copysign(a.hi)));
            assert_eq!(
                bits(D::fused_product_difference([a, b], [half, half], b)),
                expected
            );
            assert_eq!(
                bits(D::fused_product_sum([a, -b], [half, half], b)),
                expected
            );
        }
    }
}

#[test]
fn both_words_survive_cancellation_and_ties() {
    let one = D::ONE;
    let u = 2f64.powi(-54);
    let t = f64::from_bits(1);
    for (a, b, c, d, e) in [
        (D::from_raw(1., u), D::from_raw(1., -u), one, one, D::ZERO),
        (
            D::from_f64(f64::MAX),
            D::from_f64(2.),
            D::from_f64(f64::MAX),
            D::from_f64(2.),
            D::from_raw(1., t),
        ),
        (
            D::from_raw(1., t),
            D::from_raw(1., t),
            one,
            one,
            D::from_f64(-t),
        ),
        (D::from_f64(t), D::from_f64(0.5), one, one, one),
        (
            D::from_raw(1., u),
            one,
            D::from_f64(-u),
            D::from_f64(2f64.powi(-53)),
            D::ZERO,
        ),
        (
            D::from_raw(1., u.next_up()),
            one,
            D::from_f64(-u),
            D::from_f64(2f64.powi(-53)),
            D::ZERO,
        ),
        (
            D::from_f64(1.),
            D::from_f64(0.5),
            D::from_f64(-u),
            D::ONE,
            D::from_f64(t),
        ),
    ] {
        check([a, c], [b, d], e);
    }
}

fn check([a, c]: [D; 2], [b, d]: [D; 2], e: D) {
    for (second, actual) in [
        (c, D::fused_product_sum([a, c], [b, d], e)),
        (-c, D::fused_product_difference([a, c], [b, d], e)),
    ] {
        let l = [a, second, e];
        let r = [b, d, D::ONE];
        let expected = oracle(&l, &r);
        assert_eq!(bits(actual), expected, "{l:?} {r:?}");
        assert_eq!(bits(D::fused_dot(&l, &r)), expected);
    }
    assert_eq!(bits(a.scalar_fmadd(b, e)), oracle(&[a, e], &[b, D::ONE]));
}

#[test]
fn independent_dyadic_differential() {
    let mut rng = Random::new(0x4070_0684_0687);
    for i in 0..4096 {
        let mut operand = || {
            let mut finite = || f64::from_bits(rng.next() & !(1 << 52));
            match i % 4 {
                0 => D::from_raw(finite(), finite()),
                1 => D::from_f64(f64::from_bits(1 + rng.below(1 << 53))),
                2 => D::from_f64(rng.next() as f64 * 2f64.powi(-64)),
                _ => D::from_raw(
                    f64::from_bits((1023 << 52) | rng.below(1 << 52)),
                    finite_small(&mut rng),
                ),
            }
        };
        let (a, b, c, d, e) = (operand(), operand(), operand(), operand(), operand());
        check([a, c], [b, d], e);
        if i % 8 == 0 {
            check([a, a], [b, b], e);
        }
    }
}

fn finite_small(rng: &mut Random) -> f64 {
    f64::from_bits((968 << 52) | rng.below(1 << 52) | (rng.next() & (1 << 63)))
}

#[test]
fn long_sum_and_dot_keep_low_words_through_spills() {
    let x = D::from_raw(f64::MAX, 1.);
    let t = D::from_f64(f64::from_bits(1));
    let mut l = [x, t, -x, D::from_raw(1., 2f64.powi(-65))].repeat(257);
    let r = vec![D::ONE; l.len()];
    let expected = oracle(&l, &r);
    for _ in 0..2 {
        assert_eq!(bits(D::fused_sum(&l)), expected);
        assert_eq!(bits(D::fused_dot(&l, &r)), expected);
        l.reverse();
    }
}

#[test]
fn logical_zeros_and_nonfinite_operands() {
    let z = D::ZERO;
    let n = D::from_f64(-0.);
    let o = D::ONE;
    let inf = D::INFINITY;
    assert_eq!(bits(D::fused_dot(&[], &[])), bits(z));
    assert_eq!(bits(D::fused_sum(&[n, n])), bits(n));
    assert_eq!(bits(D::fused_sum(&[n, z])), bits(z));
    assert_eq!(bits(n.scalar_fmadd(o, n)), bits(n));
    assert_eq!(
        bits(D::fused_product_difference([n, z], [o, o], n)),
        bits(n)
    );
    assert_eq!(bits(D::fused_product_sum([n, n], [o, o], n)), bits(n));
    assert_eq!(
        bits(D::fused_product_difference([o, o], [o, o], n)),
        bits(z)
    );
    assert_eq!(
        bits(D::from_f64(-f64::from_bits(1)).scalar_fmadd(D::from_f64(0.5), z)),
        bits(n)
    );
    assert_eq!(bits(inf.scalar_fmadd(o, z)), bits(inf));
    assert!(inf.scalar_fmadd(z, o).is_nan());
    assert!(D::fused_product_difference([inf, inf], [o, o], z).is_nan());
    assert!(D::from_raw(1., f64::NAN).scalar_fmadd(o, z).is_nan());
    assert!(D::from_raw(1., -1.).scalar_fmadd(inf, o).is_nan());
}

#[test]
fn common_weights_and_opposite_products_match_the_integer_oracle() {
    let mut rng = Random::new(0x0407_0001);
    for i in 0..2048 {
        let mut tick = || {
            let sign = rng.next() & (1 << 63);
            D::from_f64(f64::from_bits(sign | (1 + rng.below((1 << 53) - 1))))
        };
        let (a, c, e) = (tick(), tick(), tick());
        let w = D::from_f64(match i % 5 {
            0 => 0.5,
            1 => 0.25,
            2 => 2f64.powi(-16),
            3 => 1f64.next_down(),
            _ => f64::from_bits((1021 << 52) | rng.below(1 << 52)),
        });
        check([a, c], [w, w], e);
        let (x, y) = (finite_small(&mut rng), finite_small(&mut rng));
        let (h, k) = (1.0 + f64::from(i), 2.0 - f64::from(i));
        check(
            [D::from_raw(h, x), D::from_raw(h, -x)],
            [D::from_raw(k, y), D::from_raw(k, -y)],
            D::from_f64(h),
        );
    }
    let m = D::from_f64(f64::MAX);
    for e in [
        D::from_raw(1., -0.75),
        D::from_raw(f64::MAX, f64::MAX),
        D::from_raw(-1., 1.),
    ] {
        check([m, m], [m, m], e);
    }
}

#[test]
fn rescaled_cancellation_and_exact_groups() {
    let u = 2f64.powi(-54);
    let t = D::from_f64(f64::from_bits(1));
    for h in [f64::MAX, f64::MAX.next_down(), 1., 2f64.powi(-600)] {
        for k in [h / 2., (h / 2.).next_down()] {
            check(
                [D::from_f64(h), D::from_f64(k)],
                [D::from_f64(2.), D::from_f64(4.)],
                t,
            );
        }
    }
    for x in [u, u.next_up(), u.next_down(), -u] {
        for y in [u, -u, 0.] {
            check(
                [D::from_raw(1., x), D::from_raw(1., -y)],
                [D::from_raw(1.5, -u), D::from_raw(1.25, u)],
                D::from_f64(0.625),
            );
        }
    }
}

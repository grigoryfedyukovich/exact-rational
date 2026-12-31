use num_bigint::BigInt as Z;
use num_integer::{Integer, RatioOp};
use num_rational::Ratio as Q;

#[test]
fn optimized_ratio_arithmetic_matches_direct_cross_products() {
    let mut seed = 0x7c2f_5b86_3d13_229du64;
    let mut word = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for limbs in [1, 2, 3, 12] {
        for _ in 0..80 {
            let mut value = || Z::from_words_le(false, (0..limbs).map(|_| word()).collect()) + 1u32;
            let (a, b, c, d) = (value(), value(), value(), value());
            for x in [a.clone(), -&a, Z::ZERO] {
                for y in [c.clone(), -&c, Z::ZERO] {
                    // Deliberately make raw inputs noncanonical.
                    let (x, b) = (&x * 6u32, &b * 6u32);
                    let (y, d) = (&y * 10u32, &d * 10u32);
                    let p = Q::new_raw(x.clone(), b.clone());
                    let q = Q::new_raw(y.clone(), d.clone());
                    let add = Q::new(&x * &d + &y * &b, &b * &d);
                    let sub = Q::new(&x * &d - &y * &b, &b * &d);
                    let mul = Q::new(&x * &y, &b * &d);
                    let results = [&p + &q, &p - &q, &p * &q];
                    for (result, expected) in results.iter().zip([&add, &sub, &mul]) {
                        assert_eq!(result.numer(), expected.numer());
                        assert_eq!(result.denom(), expected.denom());
                    }
                    let mut r = p.clone();
                    r += &q;
                    assert_eq!(r.into_raw(), add.clone().into_raw());
                    let mut r = p.clone();
                    r -= &q;
                    assert_eq!(r.into_raw(), sub.clone().into_raw());
                    let mut r = p.clone();
                    r *= &q;
                    assert_eq!(r.into_raw(), mul.clone().into_raw());
                    if !y.is_zero() {
                        let expected = Q::new(&x * &d, &b * &y);
                        let mut r = p.clone();
                        r /= &q;
                        assert_eq!(r.into_raw(), expected.clone().into_raw());
                        assert_eq!((&p / &q).into_raw(), expected.into_raw());
                    }
                    assert_eq!(
                        (p.clone() + &y).into_raw(),
                        Q::new(&x + &b * &y, b.clone()).into_raw()
                    );
                    assert_eq!(
                        (p.clone() * &y).into_raw(),
                        Q::new(&x * &y, b.clone()).into_raw()
                    );
                }
            }
        }
    }
}

#[test]
fn noncanonical_negative_denominators_keep_generic_semantics() {
    let x = Q::new_raw(Z::from(6), Z::from(-8));
    let y = Q::new_raw(Z::from(-10), Z::from(20));
    assert_eq!(
        (&x + &y).into_raw(),
        Q::new(Z::from(-5), Z::from(4)).into_raw()
    );
    assert_eq!(
        (&x * &y).into_raw(),
        Q::new(Z::from(3), Z::from(8)).into_raw()
    );
    assert_eq!(
        (&x / &y).into_raw(),
        Q::new(Z::from(3), Z::from(2)).into_raw()
    );
}

#[test]
fn native_arithmetic_recovers_overflowing_cross_products() {
    let scale = 1u128 << 96;
    let (a, b, c, d) = (
        Z::from(7 * scale),
        Z::from(3 * scale),
        Z::from(11 * scale),
        Z::from(5 * scale),
    );
    assert_eq!(
        a.ratio_arithmetic(&b, &c, &d, RatioOp::Add),
        Some((Z::from(68), Z::from(15)))
    );
    assert_eq!(
        a.ratio_arithmetic(&b, &c, &d, RatioOp::Sub),
        Some((Z::from(2), Z::from(15)))
    );

    let (a, b, c, d) = (
        Z::from(6 * scale),
        Z::from(9 * scale),
        Z::from(15 * scale),
        Z::from(10 * scale),
    );
    assert_eq!(
        (-&a).ratio_arithmetic(&b, &c, &d, RatioOp::Mul),
        Some((Z::MINUS_ONE, Z::ONE))
    );
    assert_eq!(
        a.ratio_arithmetic(&b, &(-c), &d, RatioOp::Div),
        Some((Z::from(-4), Z::from(9)))
    );
}

#[test]
fn native_reduction_keeps_positive_denominator() {
    for scale in [1u128, 1 << 96] {
        let a = Z::from(6 * scale);
        let b = Z::from(8 * scale);
        assert_eq!(Q::new(a.clone(), -&b).into_raw(), (Z::from(-3), Z::from(4)));
        assert_eq!(Q::new(-a, -&b).into_raw(), (Z::from(3), Z::from(4)));
        assert_eq!(Q::new(Z::ZERO, -b).into_raw(), (Z::ZERO, Z::ONE));
    }
}

#[test]
fn word_arithmetic_handles_signed_cross_products_at_its_width_limit() {
    let max = i64::from(i32::MAX);
    let (a, b, c, d) = (
        Z::from(max),
        Z::from(max - 1),
        Z::from(2 - max),
        Z::from(max - 3),
    );
    let p = Q::new_raw(a.clone(), b.clone());
    let q = Q::new_raw(c.clone(), d.clone());
    assert_eq!(
        (&p - &q).into_raw(),
        Q::new(&a * &d - &b * &c, &b * &d).into_raw()
    );
    assert_eq!((&p / &q).into_raw(), Q::new(&a * &d, &b * &c).into_raw());
}

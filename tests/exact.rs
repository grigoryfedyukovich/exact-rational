#![forbid(unsafe_code)]
use exact_rational::{ParseError, Rational as R};
use std::collections::{BTreeSet, HashSet};

fn q(s: &str) -> R {
    s.parse().unwrap()
}

#[test]
fn rejects_undefined_values() {
    assert_eq!(R::new(0, 0), None);
    assert_eq!(R::ONE.checked_div(&R::ZERO), None);
    assert_eq!("3/-00".parse::<R>(), Err(ParseError::ZeroDenominator));
    for invalid in ["", "2.3", "0x5", "-", "--2", " 8", "3 /5", "7/2/4", "3e2"] {
        assert!(invalid.parse::<R>().is_err());
    }
}

#[test]
fn canonical_identity() {
    let values=["+4/-6","-2/3","-0008/12","-200000000000000000000000000000000000000000000000/300000000000000000000000000000000000000000000000"].map(q);
    assert_eq!(values.clone().into_iter().collect::<HashSet<_>>().len(), 1);
    assert_eq!(values.into_iter().collect::<BTreeSet<_>>().len(), 1);
    assert_eq!(q("0/-3").to_string(), "0");
}

#[test]
fn inline_limits_and_sign_changes() {
    let x = R::new(i64::MIN as i128, u64::MAX as i128).unwrap();
    assert_eq!(x.as_inline(), Some((i64::MIN, u64::MAX)));
    assert!(!x.negated().is_inline());
    assert_eq!(x.negated().negated(), x);
    assert!(x < q("-1/2"));
    assert!(x > q("-2/3"));
    let min = R::new(i128::MIN, -1).unwrap();
    assert_eq!(min.to_string(), "170141183460469231731687303715884105728");
    assert_eq!(min.negated().to_string(), i128::MIN.to_string());
    assert_eq!(R::new(i128::MIN, i128::MIN), Some(R::ONE));
}

#[test]
fn word_transport() {
    assert!(R::from_words_le(false, vec![7], vec![0, 0]).is_none());
    assert_eq!(
        R::from_words_le(true, vec![0, 3, 0], vec![0, 6, 0, 0]),
        Some(q("-1/2"))
    );
    for x in [
        R::ZERO,
        R::ONE,
        R::MINUS_ONE,
        R::from(i64::MIN),
        q("18446744073709551616/18446744073709551617"),
        q("-1/340282366920938463463374607431768211457"),
    ] {
        x.with_words_le(|negative, n, d| {
            assert_ne!(d.last(), Some(&0));
            assert_ne!(n.last(), Some(&0));
            assert_eq!(n.is_empty(), x.is_zero());
            assert_eq!(negative, x < R::ZERO);
            assert_eq!(
                R::from_words_le(negative, n.to_vec(), d.to_vec()).unwrap(),
                x
            );
        });
    }
}

#[test]
fn promotions_and_cancellation() {
    let wide = q("1152921504606846975/1152921504606846976")
        .mul(&q("1152921504606846977/1152921504606846976"));
    assert!(!wide.is_inline());
    assert_eq!(wide.checked_div(&wide), Some(R::ONE));
    assert_eq!(wide.sub_mul(&wide, &R::ONE).as_inline(), Some((0, 1)));
    assert_eq!(wide.add(&q("3/7")).sub(&wide).as_inline(), Some((3, 7)));
    assert_eq!(wide.mul(&R::ZERO), R::ZERO);
    let high = R::from(i64::MAX);
    assert_eq!(high.sub_mul(&high, &high).add(&high.mul(&high)), high);
}

#[test]
fn close_order_across_precision_boundaries() {
    // Adjacent fractions (n−1)/n and n/(n+1). The cross products differ by one.
    for digits in [19, 20, 38, 39, 60, 77, 150, 155, 200, 305, 400, 1250] {
        let n = q(&format!("1{}", "0".repeat(digits)));
        let left = n.sub(&R::ONE).checked_div(&n).unwrap();
        let right = n.checked_div(&n.add(&R::ONE)).unwrap();
        assert!(left < right && right < R::ONE);
        assert!(left.negated() > right.negated());
        assert!(left.negated() < R::ZERO);
        assert_eq!(left.cmp(&left.clone()), std::cmp::Ordering::Equal);
        assert_eq!(left.sub_mul(&right, &R::ONE), right.sub(&left).negated());
    }
}

#[test]
fn finite_grid() {
    for i in -7..=7 {
        for j in 1..=7 {
            for k in -7..=7 {
                for l in 1..=7 {
                    let a = R::new(i, j).unwrap();
                    let b = R::new(k, l).unwrap();
                    assert_eq!(a.cmp(&b), (i * l).cmp(&(j * k)));
                    assert_eq!(a.add(&b), R::new(i * l + k * j, j * l).unwrap());
                    assert_eq!(a.sub(&b), R::new(i * l - k * j, j * l).unwrap());
                    assert_eq!(a.mul(&b), R::new(i * k, j * l).unwrap());
                    assert_eq!(a.checked_div(&b), R::new(i * l, j * k));
                    assert_eq!(a.sub_mul(&b, &a), R::new(i * (l - k), j * l).unwrap());
                }
            }
        }
    }
}

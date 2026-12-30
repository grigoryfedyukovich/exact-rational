use exact_rational::Rational as R;

fn from_words(n: &[u64], d: &[u64]) -> R {
    R::from_words_le(false, n.to_vec(), d.to_vec()).unwrap()
}

#[test]
fn whole_numbers_promote_cancel_and_demote() {
    let n = from_words(&[0, 0, 1], &[1]);
    let square = from_words(&[0, 0, 0, 0, 1], &[1]);
    let triple = from_words(&[0, 0, 3], &[1]);
    assert_eq!(n.add(&n), n.mul(&R::from(2)));
    assert_eq!(n.add(&R::from(-7)).sub(&n).as_inline(), Some((-7, 1)));
    assert_eq!(n.mul(&n), square);
    assert_eq!(square.sub_mul(&n, &n), R::ZERO);
    assert_eq!(square.negated().sub_mul(&n.negated(), &n), R::ZERO);
    assert_eq!(n.checked_div(&triple), R::new(1, 3));
    assert_eq!(n.checked_div(&n.negated()), Some(R::MINUS_ONE));

    let boundary = R::new(1i128 << 63, 1).unwrap();
    assert_eq!(boundary.mul(&R::MINUS_ONE).as_inline(), Some((i64::MIN, 1)));
    assert_eq!(boundary.checked_div(&R::MINUS_ONE), Some(R::from(i64::MIN)));
    assert!(boundary > R::from(i64::MAX));
}

#[test]
fn equal_denominators_and_mixed_integer_sums_stay_reduced() {
    let d = [0, 0, 1];
    let a = from_words(&[1], &d);
    let b = from_words(&[u64::MAX, u64::MAX], &d);
    let difference = from_words(&[u64::MAX, i64::MAX as u64], &[0, 1 << 63]);
    assert_eq!(a.add(&b), R::ONE);
    assert_eq!(a.sub(&b), difference.negated());
    assert_eq!(b.sub(&b), R::ZERO);
    assert_eq!(
        b.checked_div(&a),
        Some(from_words(&[u64::MAX, u64::MAX], &[1]))
    );

    let n = from_words(&d, &[1]);
    let expected = from_words(&[1, 0, 0, 0, 1], &d);
    assert_eq!(n.add(&a), expected);
    assert_eq!(a.add(&n), expected);
    assert_eq!(expected.sub(&n), a);
    assert_eq!(n.sub(&expected), a.negated());
}

#[test]
fn mixed_comparisons_resolve_cross_products_differing_by_one() {
    let x = i64::MAX as u64;
    let y = u64::MAX;
    let middle = R::new(x as i128, y as i128).unwrap();
    let lower = from_words(&[u64::MAX, x - 1], &[u64::MAX - 1, y - 1]);
    let upper = from_words(&[1, x], &[2, y]);
    assert!(lower < middle && middle > lower);
    assert!(middle < upper && upper > middle);
    assert!(lower.negated() > middle.negated());
    assert!(middle.negated() > upper.negated());

    let same_denominator = from_words(&[u64::MAX], &[2]);
    let half = R::new(1, 2).unwrap();
    assert!(half < same_denominator);
    assert!(half.negated() > same_denominator.negated());
}

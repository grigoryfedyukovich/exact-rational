use exact_rational::Rational as R;

#[test]
fn fused_matches_separate_operations_across_representations() {
    let operands = [
        R::ZERO,
        R::ONE,
        R::MINUS_ONE,
        R::new(2, 3).unwrap(),
        R::new(-7, 15).unwrap(),
        R::new(11, 5).unwrap(),
        R::from(i64::MIN),
        R::new(i64::MAX as i128, u64::MAX as i128).unwrap(),
        R::new(-3, (1i128 << 63) + 1).unwrap(),
        R::new(1i128 << 90, 9).unwrap(),
        R::from_words_le(true, vec![1, 2, 3], vec![3, 2, 1]).unwrap(),
        R::from_words_le(false, vec![7, 0, 1], vec![13, 0, 1]).unwrap(),
    ];
    for a in &operands {
        for b in &operands {
            for c in &operands {
                let product = b.mul(c);
                assert_eq!(a.add_mul(b, c), a.add(&product), "{a} + {b} * {c}");
                assert_eq!(a.sub_mul(b, c), a.sub(&product), "{a} - {b} * {c}");
            }
        }
    }
}

#[test]
fn wide_products_cancel_to_canonical_inline_results() {
    let a = R::from_words_le(false, vec![3, 0, 0, 1], vec![7, 0, 1]).unwrap();
    let b = R::from_words_le(false, vec![7, 0, 1], vec![3, 0, 0, 1]).unwrap();
    let half = R::new(1, 2).unwrap();
    assert_eq!(half.add_mul(&a, &b).as_inline(), Some((3, 2)));
    assert_eq!(half.sub_mul(&a, &b).as_inline(), Some((-1, 2)));

    let minimum = R::from(i64::MIN);
    assert_eq!(minimum.sub_mul(&minimum, &R::ONE), R::ZERO);
    assert_eq!(minimum.add_mul(&minimum, &R::MINUS_ONE), R::ZERO);
}

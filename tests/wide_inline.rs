use exact_rational::{Integer as Z, Rational as R};

#[test]
fn two_word_magnitudes_preserve_all_native_operations() {
    #[cfg(target_pointer_width = "64")]
    assert_eq!(core::mem::size_of::<R>(), 16);
    let n = (1u128 << 100) + 11;
    let d = (1u128 << 93) + 19;
    let a = R::from_integers(Z::from(n), Z::from(d)).unwrap();
    assert!(!a.is_inline());
    let one = R::ONE;
    assert_eq!(a.add(&one).sub(&one), a);
    assert_eq!(a.mul(&a).checked_div(&a).unwrap(), a);
    assert_eq!(a.sub_mul(&one, &a), R::ZERO);
    assert_eq!(a.negated().negated(), a);
    let (an, ad) = a.clone().into_integers();
    assert_eq!(R::from_integers(an, ad).unwrap(), a);
    assert_eq!(a.checked_div(&a).unwrap(), R::ONE);
    let neg = a.negated();
    assert!(neg < R::ZERO);
    assert_eq!(neg.floor(), -a.ceil());
    assert_eq!(neg.ceil(), -a.floor());
    assert_eq!(a.to_string().parse::<R>().unwrap(), a);
}

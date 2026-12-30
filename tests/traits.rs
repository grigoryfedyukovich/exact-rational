#![cfg(feature = "num-compat")]

use exact_rational::{BigUint, Integer};
use num_integer::{Integer as NumInteger, Roots};
use num_traits::{
    CheckedAdd, CheckedDiv, CheckedEuclid, CheckedMul, CheckedNeg, CheckedRem, CheckedSub,
    ConstOne, ConstZero, Euclid, FromPrimitive, NumAssign, Pow, Signed, ToPrimitive, Unsigned,
};

fn identity_and_arithmetic<T>()
where
    T: NumAssign + NumInteger + ConstOne + ConstZero + std::fmt::Debug,
    T::FromStrRadixErr: std::fmt::Debug,
{
    let mut value = T::from_str_radix("ff", 16).unwrap();
    value += T::ONE;
    value *= T::from_str_radix("10", 16).unwrap();
    value /= T::from_str_radix("10", 16).unwrap();
    value -= T::ONE;
    assert_eq!(value, T::from_str_radix("255", 10).unwrap());
    value %= T::from_str_radix("5", 10).unwrap();
    assert_eq!(value, T::ZERO);
    assert!(value.is_zero());
    value.set_one();
    assert!(value.is_one());
    value.set_zero();
    assert!(value.is_zero());
    assert!(T::from_str_radix("ff", 10).is_err());
}

#[test]
fn generic_num_assign_and_identities() {
    identity_and_arithmetic::<Integer>();
    identity_and_arithmetic::<BigUint>();

    fn require_unsigned<T: Unsigned>(_: &T) {}
    require_unsigned(&BigUint::ONE);

    let negative = Integer::from(-7);
    assert!(Signed::is_negative(&negative));
    assert!(Signed::is_positive(&Integer::ONE));
    assert_eq!(Signed::signum(&Integer::ZERO), Integer::ZERO);
    assert_eq!(Signed::signum(&negative), Integer::MINUS_ONE);
    assert_eq!(Signed::signum(&Integer::from(7)), Integer::ONE);
    assert_eq!(Signed::abs(&negative), Integer::from(7));
    assert_eq!(Signed::abs_sub(&negative, &Integer::ZERO), Integer::ZERO);
    assert_eq!(Signed::abs_sub(&Integer::ONE, &negative), Integer::from(8));
}

#[test]
fn integer_division_and_multiples() {
    let a = Integer::from(-7);
    let b = Integer::from(3);
    let negative_b = Integer::from(-3);
    assert_eq!(
        NumInteger::div_rem(&a, &b),
        (Integer::from(-2), Integer::MINUS_ONE)
    );
    assert_eq!(
        NumInteger::div_mod_floor(&a, &b),
        (Integer::from(-3), Integer::from(2))
    );
    assert_eq!(NumInteger::div_floor(&a, &b), Integer::from(-3));
    assert_eq!(NumInteger::div_ceil(&a, &b), Integer::from(-2));
    assert_eq!(
        NumInteger::mod_floor(&-a.clone(), &negative_b),
        Integer::from(-2)
    );
    assert_eq!(
        Euclid::div_rem_euclid(&a, &negative_b),
        (Integer::from(3), Integer::from(2))
    );
    assert_eq!(Euclid::div_euclid(&a, &negative_b), Integer::from(3));
    assert_eq!(Euclid::rem_euclid(&a, &negative_b), Integer::from(2));
    assert_eq!(
        CheckedEuclid::checked_div_rem_euclid(&a, &Integer::ZERO),
        None
    );

    let a = BigUint::from(7u32);
    let b = BigUint::from(3u32);
    let expected = (BigUint::from(2u32), BigUint::ONE);
    assert_eq!(NumInteger::div_mod_floor(&a, &b), expected);
    assert_eq!(Euclid::div_rem_euclid(&a, &b), expected);
    assert_eq!(NumInteger::div_ceil(&a, &b), b);
    assert_eq!(
        CheckedEuclid::checked_div_rem_euclid(&a, &BigUint::ZERO),
        None
    );

    fn check_multiples<T: NumInteger>(value: &T, factor: &T) {
        assert!(NumInteger::is_multiple_of(value, factor));
        assert!(NumInteger::is_multiple_of(&T::zero(), &T::zero()));
        assert!(NumInteger::is_multiple_of(&T::zero(), value));
        assert!(!NumInteger::is_multiple_of(value, &T::zero()));
        #[allow(deprecated)]
        {
            assert!(NumInteger::divides(value, factor));
            assert!(!NumInteger::divides(factor, value));
        }
    }

    check_multiples(&Integer::from(-12), &Integer::from(-3));
    check_multiples(&BigUint::from(12u32), &BigUint::from(3u32));

    let a = Integer::from(-24);
    let b = Integer::from(18);
    let (coefficients, lcm) = NumInteger::extended_gcd_lcm(&a, &b);
    assert_eq!(coefficients.gcd, Integer::from(6));
    assert_eq!(
        &coefficients.x * &a + &coefficients.y * &b,
        coefficients.gcd
    );
    assert_eq!(lcm, Integer::from(72));
}

#[test]
fn checked_arithmetic_and_roots() {
    let base = Integer::from(-3);
    let power = Pow::pow(&base, 101u32);
    assert_eq!(Roots::nth_root(&power, 101), base);
    assert_eq!(Roots::cbrt(&Integer::from(-26)), Integer::from(-2));
    assert_eq!(CheckedNeg::checked_neg(&power), Some(-&power));
    assert_eq!(
        CheckedAdd::checked_add(&power, &-&power),
        Some(Integer::ZERO)
    );
    assert_eq!(CheckedSub::checked_sub(&power, &power), Some(Integer::ZERO));
    assert_eq!(CheckedDiv::checked_div(&power, &Integer::ZERO), None);
    assert_eq!(CheckedRem::checked_rem(&power, &Integer::ZERO), None);

    let base = BigUint::from(u128::MAX);
    let square = Pow::pow(base.clone(), 2u32);
    assert_eq!(CheckedMul::checked_mul(&base, &base), Some(square.clone()));
    assert_eq!(Roots::sqrt(&square), base);
    assert_eq!(CheckedSub::checked_sub(&BigUint::ZERO, &base), None);
    assert_eq!(CheckedNeg::checked_neg(&base), None);
    assert_eq!(CheckedNeg::checked_neg(&BigUint::ZERO), Some(BigUint::ZERO));
}

#[test]
fn primitive_conversions_keep_range_and_sign() {
    let signed: Integer = FromPrimitive::from_i128(i128::MIN).unwrap();
    assert_eq!(ToPrimitive::to_i128(&signed), Some(i128::MIN));
    assert_eq!(ToPrimitive::to_i64(&signed), None);
    assert_eq!(ToPrimitive::to_u128(&signed), None);

    let unsigned: BigUint = FromPrimitive::from_u128(u128::MAX).unwrap();
    assert_eq!(ToPrimitive::to_u128(&unsigned), Some(u128::MAX));
    assert_eq!(ToPrimitive::to_i128(&unsigned), None);
    assert_eq!(<BigUint as FromPrimitive>::from_i128(i128::MIN), None);

    let large = 2f64.powi(200);
    let signed: Integer = FromPrimitive::from_f64(-large).unwrap();
    let unsigned: BigUint = FromPrimitive::from_f64(large).unwrap();
    assert_eq!(ToPrimitive::to_f64(&signed), Some(-large));
    assert_eq!(ToPrimitive::to_f64(&unsigned), Some(large));
    assert_eq!(ToPrimitive::to_f32(&unsigned), Some(f32::INFINITY));
    assert_eq!(ToPrimitive::to_u128(&unsigned), None);
    assert_eq!(
        <BigUint as FromPrimitive>::from_f32(-0.75),
        Some(BigUint::ZERO)
    );
    assert_eq!(<BigUint as FromPrimitive>::from_f32(-1.0), None);
    assert_eq!(<Integer as FromPrimitive>::from_f64(f64::NAN), None);
}

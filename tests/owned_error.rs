use exact_rational::{BigInt, BigUint, OutOfRange, TryFromBigIntError};
use std::fmt::Debug;

fn check_primitive<T>()
where
    T: Debug
        + TryFrom<BigInt, Error = TryFromBigIntError<BigInt>>
        + TryFrom<BigUint, Error = TryFromBigIntError<BigUint>>
        + for<'a> TryFrom<&'a BigInt, Error = TryFromBigIntError<()>>
        + for<'a> TryFrom<&'a BigUint, Error = TryFromBigIntError<()>>,
{
    let signed = -(BigInt::ONE << 200u32);
    let unsigned = BigUint::ONE << 200u32;
    assert_eq!(T::try_from(&signed).unwrap_err(), OutOfRange);
    assert_eq!(T::try_from(&unsigned).unwrap_err(), OutOfRange);

    let signed_error = T::try_from(signed.clone()).unwrap_err();
    let unsigned_error = T::try_from(unsigned.clone()).unwrap_err();
    assert_eq!(signed_error.into_original(), signed);
    assert_eq!(unsigned_error.into_original(), unsigned);
}

#[test]
fn primitive_conversion_errors_have_the_upstream_associated_types() {
    check_primitive::<u8>();
    check_primitive::<u16>();
    check_primitive::<u32>();
    check_primitive::<u64>();
    check_primitive::<u128>();
    check_primitive::<usize>();
    check_primitive::<i8>();
    check_primitive::<i16>();
    check_primitive::<i32>();
    check_primitive::<i64>();
    check_primitive::<i128>();
    check_primitive::<isize>();

    assert_eq!(i8::try_from(BigInt::from(i8::MIN)), Ok(i8::MIN));
    assert_eq!(u128::try_from(BigUint::from(u128::MAX)), Ok(u128::MAX));
}

#[test]
fn negative_bigint_to_biguint_recovers_the_owned_input() {
    for signed in [BigInt::from(-1), -(BigInt::ONE << 200u32)] {
        let borrowed_error: TryFromBigIntError<()> = BigUint::try_from(&signed).unwrap_err();
        let owned_error: TryFromBigIntError<BigInt> =
            BigUint::try_from(signed.clone()).unwrap_err();
        assert_eq!(borrowed_error, OutOfRange);
        assert_eq!(owned_error.into_original(), signed);
    }

    for unsigned in [BigUint::ZERO, BigUint::ONE << 200u32] {
        let signed = BigInt::from(unsigned.clone());
        assert_eq!(BigUint::try_from(&signed), Ok(unsigned.clone()));
        assert_eq!(BigUint::try_from(signed), Ok(unsigned));
    }
}

#[test]
fn out_of_range_is_a_type_value_and_pattern() {
    fn narrow(signed: BigInt, unsigned: BigUint) -> Result<(u8, u8), OutOfRange> {
        Ok((u8::try_from(signed)?, u8::try_from(unsigned)?))
    }

    let primitive_error: TryFromBigIntError<()> = BigUint::try_from(-1i128).unwrap_err();
    #[allow(non_upper_case_globals)]
    let OutOfRange = primitive_error;
    assert_eq!(narrow(BigInt::from(-1), BigUint::ZERO), Err(OutOfRange));
    assert_eq!(narrow(BigInt::ZERO, BigUint::from(256u16)), Err(OutOfRange));

    let unsigned_error = i8::try_from(BigUint::from(128u8)).unwrap_err();
    let unit_error = OutOfRange::from(unsigned_error);
    let standard_error: &dyn std::error::Error = &unit_error;
    assert_eq!(
        standard_error.to_string(),
        "out of range conversion regarding big integer attempted"
    );
}

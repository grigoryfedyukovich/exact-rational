use exact_rational_alloc_consumer::{
    floor_parts, little_endian, parse_integer, parse_ratio, signed_magnitude, sum_products,
};
use num_bigint::{BigInt, BigUint, ParseBigIntError};
use num_rational::{BigRational, Ratio};
use num_traits::{CheckedDiv, FromBytes, One, Pow, ToBytes, Zero};

#[test]
fn allocated_integer_storage_supports_generic_arithmetic_and_bytes() {
    let magnitude = BigUint::one() << 257usize;
    let signed_magnitude_value = BigInt::from(magnitude.clone());
    let value = -&signed_magnitude_value - 1u8;

    assert_eq!(signed_magnitude(&value), (BigInt::from(-1), -&value));
    assert_eq!(signed_magnitude(&BigInt::zero()), (0.into(), 0.into()));
    assert_eq!(
        floor_parts(&value, &BigInt::from(8)),
        (-(signed_magnitude_value >> 3usize) - 1u8, 7.into()),
    );
    assert_eq!(Pow::pow(&BigInt::from(-2), &9u16), BigInt::from(-512));

    let signed_bytes = little_endian::<BigInt>(&value.to_be_bytes());
    assert_eq!(BigInt::from_le_bytes(&signed_bytes), value);
    let unsigned_bytes = little_endian::<BigUint>(&magnitude.to_be_bytes());
    assert_eq!(BigUint::from_le_bytes(&unsigned_bytes), magnitude);
    assert_eq!(little_endian::<BigInt>(&[0xff, 0x7f]), [0x7f, 0xff]);
    assert_eq!(little_endian::<BigUint>(&[0xff, 0x7f]), [0x7f, 0xff]);
    assert_eq!(BigInt::from_be_bytes(&[0xff, 0x7f]), BigInt::from(-129));
    assert_eq!(BigUint::from_be_bytes(&[0xff, 0x7f]), 65_407u32.into());

    let sum = sum_products([(value.clone(), 2.into()), (-&value, 3.into())]);
    assert_eq!(sum, -value);
}

#[test]
fn one_generic_operation_accepts_primitive_and_allocated_ratios() {
    let primitive = sum_products([
        (Ratio::new(5i64, 7), Ratio::one()),
        (Ratio::new(3, 7), Ratio::from_integer(3)),
    ]);
    assert_eq!(primitive, Ratio::from_integer(2));

    let scale = BigInt::one() << 257usize;
    let a: BigRational = Ratio::new(&scale * 5, &scale * 7);
    let b = parse_ratio("-3/-7").unwrap();
    let actual: Ratio<BigInt> = sum_products([
        (a, BigRational::one()),
        (b, BigRational::from_integer(3.into())),
    ]);
    assert_eq!(actual, BigRational::from_integer(2.into()));
    assert_eq!(
        BigRational::from_float(0.125f64),
        Some(BigRational::new(1.into(), 8.into())),
    );
}

#[test]
fn parse_and_checked_arithmetic_errors_are_available() {
    assert_eq!(parse_integer("123_456").unwrap(), 123_456.into());
    let empty = parse_integer("").unwrap_err();
    let invalid = parse_integer("not a number").unwrap_err();
    assert!(empty.is::<ParseBigIntError>());
    assert!(invalid.is::<ParseBigIntError>());
    assert_ne!(empty.to_string(), invalid.to_string());

    let wide = BigInt::one() << 257usize;
    assert_eq!(
        u64::try_from(wide.clone()).unwrap_err().into_original(),
        wide
    );

    let malformed = parse_ratio("x/3").unwrap_err();
    let zero_denominator = parse_ratio("1/0").unwrap_err();
    assert_ne!(malformed, zero_denominator);
    assert_eq!(CheckedDiv::checked_div(&wide, &BigInt::zero()), None);
    assert_eq!(
        CheckedDiv::checked_div(&BigRational::one(), &BigRational::zero()),
        None,
    );
}

#[test]
fn fraction_errors_survive_boxed_conversion() {
    use exact_rational_alloc_consumer::parse_boxed_ratio;
    let error = parse_boxed_ratio("1/0").unwrap_err();
    assert!(error.is::<num_rational::ParseRatioError>());
    assert_eq!(parse_boxed_ratio("-4/6").unwrap().to_string(), "-2/3");
}

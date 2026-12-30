#![forbid(unsafe_code)]
//! Example using only the four numeric crate names seen by consumers.
//! Dependency substitution is entirely in the top-level Cargo manifest.

use num_bigint::{BigInt, BigUint, Sign};
use num_integer::{Integer, Roots};
#[cfg(feature = "ratio-alias")]
use num_rational::BigRational;
use num_rational::Ratio;
#[cfg(not(feature = "ratio-alias"))]
pub type BigRational = Ratio<BigInt>;
use num_traits::Signed;
#[cfg(any(test, feature = "ratio-alias"))]
use num_traits::{One, ToPrimitive, Zero};

pub fn row_step(a: &BigRational, b: &BigRational, c: &BigRational) -> BigRational {
    a - b * c
}

pub fn solve_bezout(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let result = a.extended_gcd(b);
    (result.gcd, result.x, result.y)
}

pub fn factor_bound<T: Roots>(n: &T) -> T {
    n.sqrt()
}

pub fn signed_digits(bytes: &[u8]) -> (Sign, BigUint, u64) {
    let v = BigInt::from_signed_bytes_be(bytes);
    let bits: u64 = v.bits();
    let magnitude: &BigUint = v.magnitude();
    (v.sign(), magnitude.clone(), bits)
}

pub fn scaled_abs<T: Integer + Signed + Clone>(a: T, d: T) -> Ratio<T> {
    Ratio::new(a, d).abs()
}

#[cfg(feature = "ratio-alias")]
pub fn scalar(a: &BigRational) -> Option<f64> {
    if a.is_zero() {
        Some(0.0)
    } else if a.is_one() {
        Some(1.0)
    } else {
        a.to_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::{ToBigInt, ToBigUint};
    use num_traits::Num;

    #[test]
    fn sign_and_borrowed_operators() {
        use std::ops::{Add, Mul, Sub};
        for v in [-1_i64, 0, 1] {
            let n = BigInt::from(v) << 260usize;
            let sign: BigInt = n.signum();
            assert_eq!(sign, BigInt::from(v));
            let borrowed = &n;
            assert_eq!(borrowed.add(3u32), &n + 3u32);
            assert_eq!(borrowed.sub(4i64), &n - 4i64);
            assert_eq!(borrowed.mul(2u32), &n * 2u32);
            assert_eq!(Add::add(n.clone(), 3u32), &n + 3u32);
            assert_eq!(Sub::sub(n.clone(), 4i64), &n - 4i64);
            assert_eq!(Mul::mul(n.clone(), 2u32), &n * 2u32);
            let m = n.magnitude();
            assert_eq!(m.add(3u32), m + 3u32);
            assert_eq!(m.sub(0u8), m.clone());
            assert_eq!(m.mul(9u64), m * 9u64);
        }
    }

    #[test]
    fn original_input_on_conversion_failure() {
        use num_bigint::TryFromBigIntError;
        let n = BigInt::from(-257);
        let signed: TryFromBigIntError<BigInt> = i8::try_from(n.clone()).unwrap_err();
        assert_eq!(signed.into_original(), n);
        let unsigned: TryFromBigIntError<BigInt> = BigUint::try_from(n.clone()).unwrap_err();
        assert_eq!(unsigned.into_original(), n);
        let borrowed: TryFromBigIntError<()> = u8::try_from(&n).unwrap_err();
        assert_eq!(
            borrowed.to_string(),
            "out of range conversion regarding big integer attempted"
        );
        let large = BigUint::one() << 130usize;
        let err: TryFromBigIntError<BigUint> = i128::try_from(large.clone()).unwrap_err();
        assert_eq!(err.into_original(), large);
    }

    #[test]
    fn parse_failures_keep_their_kind() {
        use num_bigint::ParseBigIntError;
        let empty: ParseBigIntError = "".parse::<BigInt>().unwrap_err();
        let bad: ParseBigIntError = "_1".parse::<BigUint>().unwrap_err();
        assert_ne!(empty, bad);
        assert_eq!(empty.to_string(), "cannot parse integer from empty string");
        assert_eq!(bad.to_string(), "invalid digit found in string");
        assert_eq!("-".parse::<BigInt>().unwrap_err(), empty);
        assert_eq!("+".parse::<BigUint>().unwrap_err(), empty);
        assert_eq!(<BigInt as Num>::from_str_radix("-+1", 10).unwrap_err(), bad);
    }

    #[test]
    fn integer_modular_methods() {
        let a = BigInt::from(-7);
        let m = BigInt::from(13);
        assert_eq!(a.modpow(&BigInt::from(3), &m), BigInt::from(8));
        assert_eq!(a.modinv(&m), Some(BigInt::from(11)));
        assert_eq!(BigUint::from(12u32).modinv(&BigUint::from(18u32)), None);
    }

    #[test]
    fn ratio_and_integer_share_a_type() {
        let n: BigInt = BigInt::one() << 250usize;
        let a: BigRational = Ratio::new(&n * 5, &n * 7);
        let b = Ratio::new(BigInt::from(-3), BigInt::from(14));
        let c = Ratio::from_integer(BigInt::from(6));
        let q: Ratio<BigInt> = row_step(&a, &b, &c);
        assert_eq!(q, BigRational::from_integer(2.into()));
        #[cfg(feature = "ratio-alias")]
        assert_eq!(scalar(&q), Some(2.0));
        assert_eq!(
            scaled_abs((-18).to_bigint().unwrap(), (-24).into()).to_string(),
            "3/4"
        );
        let u = Ratio::<BigUint>::new(48u32.into(), 32u32.into());
        assert_eq!(u.to_string(), "3/2");
        #[cfg(feature = "ratio-alias")]
        assert_eq!(u.to_f64(), Some(1.5));
        #[cfg(feature = "ratio-alias")]
        assert_eq!(
            BigRational::from_float(0.125f64).unwrap().to_string(),
            "1/8"
        );
    }

    #[test]
    fn integer_certificate() {
        for (a, b) in [(-240, 46), (240, -46), (-240, -46), (0, 0)] {
            let (a, b) = (a.to_bigint().unwrap(), BigInt::from(b));
            let (g, x, y) = solve_bezout(&a, &b);
            assert_eq!(g, a.gcd(&b));
            assert_eq!(g, x * &a + y * &b);
        }
        let x = BigInt::from(-17);
        assert_eq!(
            x.div_mod_floor(&5.into()),
            (BigInt::from(-4), BigInt::from(3))
        );
        assert_eq!(
            factor_bound(&BigUint::from(123456u32)),
            BigUint::from(351u32)
        );
    }

    #[test]
    fn import_and_bit_positions() {
        let large = BigInt::one() << 4096u64;
        let value = &large - 1u32;
        assert!(value.bit(4095u64));
        assert!(!value.bit(4096u64));
        assert_eq!(value.bits(), 4096u64);
        assert_eq!(
            signed_digits(&[0xff, 0x7f]),
            (Sign::Minus, 129u64.into(), 8)
        );
        assert_eq!(
            BigInt::from_bytes_be(Sign::Minus, &[255]),
            BigInt::from(-255)
        );
        assert_eq!(
            BigInt::from_signed_bytes_le(&value.to_signed_bytes_le()),
            value
        );
        assert_eq!(BigInt::new(Sign::NoSign, vec![17]), BigInt::zero());
        assert_eq!(
            BigInt::from_biguint(Sign::Minus, 42u32.to_biguint().unwrap()),
            BigInt::from(-42)
        );
    }

    #[test]
    fn typed_primitive_exponents() {
        use num_traits::Pow;
        let signed = BigInt::from(-2);
        let unsigned = BigUint::from(2u32);
        assert_eq!(Pow::pow(&signed, 5u64), BigInt::from(-32));
        assert_eq!(Pow::pow(&unsigned, 5usize), BigUint::from(32u32));
        assert_eq!(Pow::pow(signed, &7u16), BigInt::from(-128));
        assert_eq!(Pow::pow(unsigned, 3u128), BigUint::from(8u32));
    }

    #[test]
    fn generic_bytes_and_multiple_boundaries() {
        use num_traits::{FromBytes, ToBytes};
        fn round_trip<
            T: FromBytes<Bytes = [u8]> + ToBytes<Bytes = Vec<u8>> + Eq + std::fmt::Debug,
        >(
            n: T,
        ) {
            assert_eq!(T::from_be_bytes(&n.to_be_bytes()), n);
            assert_eq!(T::from_le_bytes(&n.to_le_bytes()), n);
            assert_eq!(T::from_ne_bytes(&n.to_ne_bytes()), n);
        }

        let n = BigInt::from_be_bytes(&[0xff, 0x7f]);
        assert_eq!(n, BigInt::from(-129));
        assert_eq!(n.next_multiple_of(&10.into()), BigInt::from(-120));
        assert_eq!(n.prev_multiple_of(&10.into()), BigInt::from(-130));
        assert_eq!(BigInt::NEG_ONE, BigInt::from(-1));
        assert_eq!(
            BigUint::from_be_bytes(&[0xff, 0x7f]),
            BigUint::from(65_407u32)
        );
        for bits in [0u64, 1, 7, 8, 63, 64, 127, 128, 4097, 16385] {
            let x = BigUint::one() << bits;
            let y = &x - 1u8;
            assert_eq!(y.trailing_ones(), bits);
            round_trip(y);
            for z in [BigInt::from(x), BigInt::from(bits)] {
                round_trip(-&z);
                round_trip(-&z - 1u8);
                round_trip(z);
            }
        }
    }

    #[test]
    fn decimal_separators_and_radix() {
        assert_eq!("1_2".parse::<BigInt>().unwrap(), 12.into());
        assert_eq!(BigInt::parse_bytes(b"1_2", 10), Some(12.into()));
        assert_eq!(
            <BigInt as Num>::from_str_radix("-f_f", 16).unwrap(),
            (-255).into()
        );
        assert_eq!(
            "1_2/2".parse::<BigRational>().unwrap(),
            BigRational::from_integer(6.into())
        );
        assert!("_12".parse::<BigInt>().is_err());
        assert!("_1_".parse::<BigUint>().is_err());
    }

    #[test]
    fn safe_float_cast_boundaries() {
        assert_eq!((-1.5f32).to_biguint(), None);
        assert_eq!(format!("{:?}", (-1.5f64).to_bigint().unwrap()), "-1");
        assert_eq!(format!("{:?}", 2.25f32.to_biguint().unwrap()), "2");
        assert_eq!(f64::NAN.to_i64(), None);
        assert_eq!(f64::INFINITY.to_u128(), None);
        assert_eq!((-0.75f64).to_u64(), Some(0));
        assert_eq!((-1.0f64).to_u64(), None);
        assert_eq!(255.999f64.to_u8(), Some(255));
        assert_eq!(256f32.to_u8(), None);
        assert_eq!((-128.9f64).to_i8(), Some(-128));
        assert_eq!((-129f64).to_i8(), None);
        assert_eq!((2f64.powi(64)).to_u64(), None);
        assert_eq!(
            <BigInt as num_traits::FromPrimitive>::from_f64(-12.9),
            Some(BigInt::from(-12))
        );
    }
}

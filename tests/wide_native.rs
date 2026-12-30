//! Large numbers that cross the native fraction / integer boundary.
use exact_rational::{BigUint, Integer as Z, Rational as Q};

#[test]
fn large_native_fraction_text_round_trips_with_zero_runs() {
    for digits in [608, 609, 1216, 2433, 4097, 19_457, 39_231] {
        let n = format!("1{}7", "0".repeat(digits - 2));
        let canonical = format!("-{n}/2");
        let padded = format!("+000{n}/-00002");
        let fraction: Q = padded.parse().unwrap();
        assert_eq!(fraction.to_string(), canonical);
        assert_eq!(fraction.numerator().to_string(), format!("-{n}"));
        assert_eq!(fraction.floor(), (&fraction.numerator() - 1u8) / 2u8);
        let reciprocal: Q = format!("2/{n}").parse().unwrap();
        assert_eq!(reciprocal.to_string(), format!("2/{n}"));
        assert_eq!(fraction.mul(&reciprocal), Q::from(-1));
        assert_eq!(reciprocal.floor(), Z::ZERO);
        assert_eq!(reciprocal.ceil(), Z::ONE);
    }
}

#[test]
fn large_native_fraction_keeps_strict_decimal_grammar() {
    let n = "9".repeat(4097);
    for bad in [
        format!("{n}_1/3"),
        format!("{n}/2_0"),
        format!("--{n}/2"),
        format!("1/+_{n}"),
        format!("1/--{n}"),
        format!("{n} /2"),
        format!("3/{n}/5"),
        format!("1/{n}３"),
        format!("1/{}", "0".repeat(4097)),
    ] {
        assert!(bad.parse::<Q>().is_err());
    }
    assert!(format!("{n}_1").parse::<Z>().is_ok());
    assert_eq!(format!("+{n}/-{n}").parse::<Q>().unwrap(), Q::from(-1));
}

#[test]
fn single_result_unsigned_and_rounding_paths() {
    for width in [
        1usize, 63, 64, 127, 128, 129, 257, 511, 8191, 8192, 8193, 16433,
    ] {
        let d = (BigUint::ONE << width) + 3u8;
        let q = (BigUint::ONE << (width + 3usize)) - 1u8;
        for r in [BigUint::ZERO, BigUint::ONE, &d - 1u8] {
            let x = &q * &d + &r;
            assert_eq!(&x / &d, q);
            assert_eq!(&x % &d, r);
            assert_eq!(x.div_rem(&d), (q.clone(), r.clone()));
            assert_eq!(x.checked_div(&BigUint::ZERO), None);
            assert_eq!(x.checked_rem(&BigUint::ZERO), None);
            let (z, b) = (Z::from(x), Z::from(d.clone()));
            for a in [&z, &-&z] {
                for k in [&b, &-&b] {
                    let floor = a.div_floor(k);
                    let ceil = a.div_ceil(k);
                    assert_eq!(floor, a.div_mod_floor(k).0);
                    assert_eq!(ceil, -(-a).div_floor(k));
                    assert_eq!(ceil - floor, Z::from(!r.is_zero()));
                }
            }
        }
    }
}

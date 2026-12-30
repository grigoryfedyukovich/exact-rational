use exact_rational::{BigUint, Integer, OutOfRange};

#[test]
fn conversions_preserve_sign_and_range() {
    const NEG_ONE: Integer = Integer::NEG_ONE;
    assert_eq!(NEG_ONE, Integer::MINUS_ONE);
    assert_eq!(NEG_ONE.signum_i8(), -1i8);
    assert_eq!(NEG_ONE.signum(), Integer::MINUS_ONE);
    assert_eq!(Integer::from(true), Integer::ONE);
    assert_eq!(Integer::from(false), Integer::ZERO);
    assert_eq!(BigUint::from(true), BigUint::ONE);
    assert_eq!(BigUint::from(false), BigUint::ZERO);
    assert_eq!(BigUint::try_from(42i8), Ok(BigUint::from(42u8)));
    assert_eq!(BigUint::try_from(-1i16), Err(OutOfRange));
    assert_eq!(BigUint::try_from(-1i32), Err(OutOfRange));
    assert_eq!(
        BigUint::try_from(i64::MAX),
        Ok(BigUint::from(i64::MAX as u64))
    );
    assert_eq!(
        BigUint::try_from(i128::MAX),
        Ok(BigUint::from(i128::MAX as u128))
    );
    assert_eq!(BigUint::try_from(i128::MIN), Err(OutOfRange));
    assert_eq!(BigUint::try_from(-1isize), Err(OutOfRange));
}

#[test]
fn trailing_ones_cross_word_boundaries() {
    assert_eq!(BigUint::ZERO.trailing_ones(), 0);
    assert_eq!(BigUint::from(6u32).trailing_ones(), 0);
    assert_eq!(BigUint::from(u128::MAX).trailing_ones(), 128);
    assert_eq!(
        BigUint::from_words_le(vec![u64::MAX, u64::MAX, 0b10111]).trailing_ones(),
        131
    );
    assert_eq!(
        BigUint::from_words_le(vec![u64::MAX, u64::MAX, 0, 7]).trailing_ones(),
        128
    );
}

#[test]
fn multiples_follow_signed_divisor_direction() {
    for (value, divisor, next, previous) in [
        (23, 8, 24, 16),
        (23, -8, 16, 24),
        (-23, 8, -16, -24),
        (-23, -8, -24, -16),
        (24, 8, 24, 24),
        (24, -8, 24, 24),
        (0, -8, 0, 0),
    ] {
        let value = Integer::from(value);
        let divisor = Integer::from(divisor);
        assert_eq!(value.next_multiple_of(&divisor), Integer::from(next));
        assert_eq!(value.prev_multiple_of(&divisor), Integer::from(previous));
    }

    let divisor = BigUint::ONE.shl_bits(191);
    let value = &divisor + 23u32;
    assert_eq!(value.next_multiple_of(&divisor), divisor.shl_bits(1));
    assert_eq!(value.prev_multiple_of(&divisor), divisor);
}

#[test]
#[should_panic(expected = "remainder by zero")]
fn multiple_with_zero_divisor_panics() {
    BigUint::ONE.next_multiple_of(&BigUint::ZERO);
}

#[cfg(feature = "num-compat")]
mod num_compat {
    use super::{BigUint, Integer};
    use num_traits::{Pow, bounds::LowerBounded};

    #[test]
    fn powers_and_bounds_match_compatibility_traits() {
        let signed = Integer::from(-2);
        let unsigned = BigUint::from(2u32);
        assert_eq!(Pow::pow(&signed, 5), Integer::from(-32));
        assert_eq!(Pow::pow(&unsigned, 5), BigUint::from(32u32));
        assert_eq!(signed.clone().pow(5), Integer::from(-32));
        assert_eq!(unsigned.clone().pow(5), BigUint::from(32u32));
        assert_eq!(Pow::pow(&signed, &70u64), Integer::ONE.shl_bits(70));
        assert_eq!(Pow::pow(signed, &71usize), -Integer::ONE.shl_bits(71));
        assert_eq!(Pow::pow(&unsigned, &8u8), BigUint::from(256u32));
        assert_eq!(
            Pow::pow(unsigned, BigUint::from(32u32)),
            BigUint::ONE.shl_bits(32)
        );
        assert_eq!(<BigUint as LowerBounded>::min_value(), BigUint::ZERO);
    }

    #[test]
    #[should_panic(expected = "negative integer exponent")]
    fn integer_powers_do_not_truncate_negative_exponents() {
        Pow::pow(Integer::from(3), -1i32);
    }

    #[test]
    fn huge_exponents_preserve_zero_unit_and_parity_cases() {
        let even = BigUint::ONE.shl_bits(200);
        let odd = &even + 1u32;
        assert_eq!(Pow::pow(BigUint::ZERO, &odd), BigUint::ZERO);
        assert_eq!(Pow::pow(BigUint::ONE, &odd), BigUint::ONE);
        assert_eq!(Pow::pow(Integer::NEG_ONE, even), Integer::ONE);
        assert_eq!(Pow::pow(Integer::NEG_ONE, odd), Integer::NEG_ONE);
        assert_eq!(Pow::pow(BigUint::ZERO, BigUint::ZERO), BigUint::ONE);
    }

    #[test]
    #[should_panic(expected = "integer power bit length overflow")]
    fn impossible_exponent_panics_before_multiplication() {
        Pow::pow(BigUint::from(2u32), &u128::MAX);
    }
}

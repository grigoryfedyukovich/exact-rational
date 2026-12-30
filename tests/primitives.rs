#![allow(clippy::op_ref)]

use exact_rational::{BigUint, Integer};

macro_rules! check_arithmetic {
    ($big:ty, $primitive:ty, $op:tt, $assign:tt, $left:expr, $scalar:expr, $right:expr,
     $expected:expr, $reverse:expr) => {{
        let big = |value: u8| <$big>::from(value);
        let left = big($left);
        let scalar: $primitive = $scalar;
        let right = big($right);
        let expected = big($expected);
        let reverse = big($reverse);

        assert_eq!(left.clone() $op scalar, expected);
        assert_eq!(left.clone() $op &scalar, expected);
        assert_eq!(&left $op scalar, expected);
        assert_eq!(&left $op &scalar, expected);

        assert_eq!(scalar $op right.clone(), reverse);
        assert_eq!(&scalar $op right.clone(), reverse);
        assert_eq!(scalar $op &right, reverse);
        assert_eq!(&scalar $op &right, reverse);

        let mut assigned = left.clone();
        assigned $assign scalar;
        assert_eq!(assigned, expected);
        let mut assigned = left;
        assigned $assign &scalar;
        assert_eq!(assigned, expected);
    }};
}

macro_rules! check_arithmetic_for {
    ($big:ty; $($primitive:ty),+ $(,)?) => {
        $(
            check_arithmetic!($big, $primitive, +, +=, 17, 5, 3, 22, 8);
            check_arithmetic!($big, $primitive, -, -=, 17, 5, 3, 12, 2);
            check_arithmetic!($big, $primitive, *, *=, 17, 5, 3, 85, 15);
            check_arithmetic!($big, $primitive, /, /=, 17, 5, 3, 3, 1);
            check_arithmetic!($big, $primitive, %, %=, 17, 5, 3, 2, 2);
        )+
    };
}

#[test]
fn primitive_arithmetic_accepts_every_supported_width_and_operand_form() {
    check_arithmetic_for!(Integer; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    check_arithmetic_for!(BigUint; u8, u16, u32, u64, u128, usize);
}

#[test]
fn primitive_arithmetic_handles_signed_minimum_and_large_magnitudes() {
    let negative = Integer::from(-7i8);
    assert_eq!(&negative / 3u32, Integer::from(-2i8));
    assert_eq!(&negative % 3u32, Integer::from(-1i8));
    assert_eq!(7u32 / &negative, Integer::MINUS_ONE);
    assert_eq!(7u32 % &negative, Integer::ZERO);
    assert_eq!(i128::MIN * Integer::MINUS_ONE, Integer::from(1u128 << 127));
    assert_eq!(&Integer::ONE + u128::MAX, Integer::ONE << 128i32);

    let wide = BigUint::from(1u8) << 128i32;
    assert_eq!(&wide + u128::MAX, (&wide << 1u8) - 1u8);
    assert_eq!(&wide / u128::MAX, BigUint::from(1u8));
    assert_eq!(&wide % u128::MAX, BigUint::from(1u8));

    let mut scalar = -17i32;
    scalar %= &wide;
    assert_eq!(scalar, -17);
    scalar %= BigUint::from(5u8);
    assert_eq!(scalar, -2);
    let mut scalar = 17u128;
    scalar %= &BigUint::from(5u8);
    assert_eq!(scalar, 2);
}

macro_rules! check_shift {
    ($big:ty, $primitive:ty, $op:tt, $assign:tt, $expected:expr) => {{
        let value = <$big>::from(15u8);
        let amount: $primitive = 2;
        let expected: u8 = $expected;
        let expected = <$big>::from(expected);
        assert_eq!(value.clone() $op amount, expected);
        assert_eq!(value.clone() $op &amount, expected);
        assert_eq!(&value $op amount, expected);
        assert_eq!(&value $op &amount, expected);

        let mut assigned = value.clone();
        assigned $assign amount;
        assert_eq!(assigned, expected);
        let mut assigned = value;
        assigned $assign &amount;
        assert_eq!(assigned, expected);
    }};
}

macro_rules! check_shifts_for {
    ($big:ty; $($primitive:ty),+ $(,)?) => {
        $(
            check_shift!($big, $primitive, <<, <<=, 60);
            check_shift!($big, $primitive, >>, >>=, 3);
        )+
    };
}

#[test]
fn primitive_shifts_accept_every_width_and_operand_form() {
    check_shifts_for!(Integer; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    check_shifts_for!(BigUint; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
}

#[test]
fn primitive_shifts_handle_negative_values_and_huge_counts() {
    let mut negative = Integer::from(-15i8);
    negative >>= &2i8;
    assert_eq!(negative, Integer::from(-4i8));
    negative >>= u128::MAX;
    assert_eq!(negative, Integer::MINUS_ONE);
    assert_eq!(&Integer::ONE >> i128::MAX, Integer::ZERO);
    assert_eq!(Integer::ZERO << u128::MAX, Integer::ZERO);

    let mut unsigned = BigUint::from(15u8);
    unsigned >>= &u128::MAX;
    assert_eq!(unsigned, BigUint::from(0u8));
    unsigned <<= i128::MAX;
    assert_eq!(unsigned, BigUint::from(0u8));
}

#[test]
#[should_panic(expected = "attempt to shift left with negative")]
fn left_shift_rejects_negative_counts_even_for_zero() {
    let _ = Integer::ZERO << -1i8;
}

#[test]
#[should_panic(expected = "attempt to shift right with negative")]
fn right_shift_assignment_rejects_negative_counts_even_for_zero() {
    let mut zero = BigUint::from(0u8);
    zero >>= &-1i128;
}

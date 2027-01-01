//! Optional adapters for the num ecosystem.
use alloc::vec::Vec;

use super::{BigUint, Integer};
use crate::ParseBigIntError;
use num_integer::{Integer as NumInteger, Roots};
use num_traits::{
    CheckedAdd, CheckedDiv, CheckedEuclid, CheckedMul, CheckedNeg, CheckedRem, CheckedSub,
    ConstOne, ConstZero, Euclid, FromPrimitive, Num, One, Pow, Signed, ToPrimitive, Unsigned, Zero,
};

macro_rules! to_primitive {
    ($ty:ty; $($method:ident -> $output:ty),+ $(,)?) => {
        impl ToPrimitive for $ty {
            $(
                fn $method(&self) -> Option<$output> {
                    <$ty>::$method(self)
                }
            )+
        }
    };
}

macro_rules! integer_adapters {
    ($ty:ty; $checked_euclid:ident) => {
        impl Zero for $ty {
            fn zero() -> Self {
                <$ty>::ZERO
            }

            fn is_zero(&self) -> bool {
                <$ty>::is_zero(self)
            }
        }

        impl ConstZero for $ty {
            const ZERO: Self = <$ty>::ZERO;
        }

        impl One for $ty {
            fn one() -> Self {
                <$ty>::ONE
            }

            fn is_one(&self) -> bool {
                <$ty>::is_one(self)
            }
        }

        impl ConstOne for $ty {
            const ONE: Self = <$ty>::ONE;
        }

        impl Num for $ty {
            type FromStrRadixErr = ParseBigIntError;

            fn from_str_radix(s: &str, radix: u32) -> Result<Self, ParseBigIntError> {
                <$ty>::from_str_radix(s, radix)
            }
        }

        impl Roots for $ty {
            fn nth_root(&self, degree: u32) -> Self {
                <$ty>::nth_root(self, degree)
            }

            fn sqrt(&self) -> Self {
                <$ty>::sqrt(self)
            }

            fn cbrt(&self) -> Self {
                <$ty>::cbrt(self)
            }
        }

        impl Pow<u32> for $ty {
            type Output = Self;

            fn pow(self, exponent: u32) -> Self::Output {
                <$ty>::pow(&self, exponent)
            }
        }

        impl Pow<u32> for &$ty {
            type Output = $ty;

            fn pow(self, exponent: u32) -> Self::Output {
                <$ty>::pow(self, exponent)
            }
        }

        to_primitive!($ty;
            to_i8 -> i8, to_i16 -> i16, to_i32 -> i32, to_i64 -> i64, to_i128 -> i128,
            to_isize -> isize,
            to_u8 -> u8, to_u16 -> u16, to_u32 -> u32, to_u64 -> u64, to_u128 -> u128,
            to_usize -> usize,
            to_f32 -> f32, to_f64 -> f64,
        );

        impl CheckedEuclid for $ty {
            fn checked_div_euclid(&self, rhs: &Self) -> Option<Self> {
                <$ty>::$checked_euclid(self, rhs).map(|(quotient, _)| quotient)
            }

            fn checked_rem_euclid(&self, rhs: &Self) -> Option<Self> {
                <$ty>::$checked_euclid(self, rhs).map(|(_, remainder)| remainder)
            }

            fn checked_div_rem_euclid(&self, rhs: &Self) -> Option<(Self, Self)> {
                <$ty>::$checked_euclid(self, rhs)
            }
        }

        impl Euclid for $ty {
            fn div_euclid(&self, rhs: &Self) -> Self {
                CheckedEuclid::checked_div_euclid(self, rhs).expect("integer division by zero")
            }

            fn rem_euclid(&self, rhs: &Self) -> Self {
                CheckedEuclid::checked_rem_euclid(self, rhs).expect("integer remainder by zero")
            }

            fn div_rem_euclid(&self, rhs: &Self) -> (Self, Self) {
                CheckedEuclid::checked_div_rem_euclid(self, rhs).expect("integer division by zero")
            }
        }
    };
}

integer_adapters!(Integer; checked_div_rem_euclid);
integer_adapters!(BigUint; checked_div_rem);

macro_rules! checked_ops {
    ($($trait:ident::$method:ident),+ $(,)?) => {
        $(
            impl $trait for Integer {
                fn $method(&self, rhs: &Self) -> Option<Self> {
                    Integer::$method(self, rhs)
                }
            }

            impl $trait for BigUint {
                fn $method(&self, rhs: &Self) -> Option<Self> {
                    BigUint::$method(self, rhs)
                }
            }
        )+
    };
}

checked_ops!(
    CheckedAdd::checked_add,
    CheckedSub::checked_sub,
    CheckedMul::checked_mul,
    CheckedDiv::checked_div,
    CheckedRem::checked_rem,
);

impl CheckedNeg for Integer {
    fn checked_neg(&self) -> Option<Self> {
        Some(self.negated())
    }
}

impl CheckedNeg for BigUint {
    fn checked_neg(&self) -> Option<Self> {
        self.is_zero().then_some(Self::ZERO)
    }
}

impl FromPrimitive for Integer {
    fn from_i64(value: i64) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_i128(value: i128) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_u64(value: u64) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_u128(value: u128) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_f32(value: f32) -> Option<Self> {
        Integer::from_f32(value)
    }

    fn from_f64(value: f64) -> Option<Self> {
        Integer::from_f64(value)
    }
}

impl FromPrimitive for BigUint {
    fn from_i64(value: i64) -> Option<Self> {
        u64::try_from(value).ok().map(Self::from)
    }

    fn from_i128(value: i128) -> Option<Self> {
        u128::try_from(value).ok().map(Self::from)
    }

    fn from_u64(value: u64) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_u128(value: u128) -> Option<Self> {
        Some(Self::from(value))
    }

    fn from_f32(value: f32) -> Option<Self> {
        BigUint::from_f32(value)
    }

    fn from_f64(value: f64) -> Option<Self> {
        BigUint::from_f64(value)
    }
}

impl Signed for Integer {
    fn abs(&self) -> Self {
        Integer::abs(self)
    }

    fn abs_sub(&self, rhs: &Self) -> Self {
        if self > rhs {
            self.sub(rhs)
        } else {
            Self::ZERO
        }
    }

    fn signum(&self) -> Self {
        Integer::signum(self)
    }

    fn is_positive(&self) -> bool {
        Integer::is_positive(self)
    }

    fn is_negative(&self) -> bool {
        Integer::is_negative(self)
    }
}

impl Unsigned for BigUint {}

macro_rules! common_integer_methods {
    ($ty:ty) => {
        fn gcd(&self, rhs: &Self) -> Self {
            <$ty>::gcd(self, rhs)
        }

        fn lcm(&self, rhs: &Self) -> Self {
            <$ty>::lcm(self, rhs)
        }

        fn is_multiple_of(&self, rhs: &Self) -> bool {
            if rhs.is_zero() {
                self.is_zero()
            } else {
                self.checked_rem(rhs)
                    .is_some_and(|remainder| remainder.is_zero())
            }
        }

        fn is_even(&self) -> bool {
            <$ty>::is_even(self)
        }

        fn is_odd(&self) -> bool {
            <$ty>::is_odd(self)
        }

        fn div_rem(&self, rhs: &Self) -> (Self, Self) {
            <$ty>::div_rem(self, rhs)
        }
    };
}

impl NumInteger for Integer {
    fn hash_ratio<H: core::hash::Hasher>(&self, denominator: &Self, state: &mut H) -> bool {
        self.hash_ratio_value(denominator, state);
        true
    }

    #[inline]
    fn div_exact(self, divisor: Self) -> Self {
        self.exact_quotient_or_div(divisor)
    }

    fn ratio_reduced(&self, denominator: &Self) -> Option<(Self, Self)> {
        self.ratio_reduced(denominator)
    }

    fn ratio_arithmetic(
        &self,
        denominator: &Self,
        other: &Self,
        other_denominator: &Self,
        op: num_integer::RatioOp,
    ) -> Option<(Self, Self)> {
        self.ratio_arithmetic(denominator, other, other_denominator, op)
    }

    fn ratio_accumulate_product(
        &self,
        denominator: &Self,
        left: (&Self, &Self),
        right: (&Self, &Self),
        subtract: bool,
    ) -> Option<(Self, Self)> {
        self.ratio_accumulate_product(denominator, left, right, subtract)
    }

    fn compare_positive_denominator_ratio(
        &self,
        denominator: &Self,
        other: &Self,
        other_denominator: &Self,
    ) -> Option<core::cmp::Ordering> {
        self.compare_positive_ratio(denominator, other, other_denominator)
    }

    common_integer_methods!(Integer);

    fn div_floor(&self, rhs: &Self) -> Self {
        Integer::div_floor(self, rhs)
    }

    fn div_ceil(&self, rhs: &Self) -> Self {
        Integer::div_ceil(self, rhs)
    }

    fn mod_floor(&self, rhs: &Self) -> Self {
        Integer::mod_floor(self, rhs)
    }

    fn div_mod_floor(&self, rhs: &Self) -> (Self, Self) {
        Integer::div_mod_floor(self, rhs)
    }
}

impl NumInteger for BigUint {
    fn compare_positive_denominator_ratio(
        &self,
        denominator: &Self,
        other: &Self,
        other_denominator: &Self,
    ) -> Option<core::cmp::Ordering> {
        if denominator.is_zero() || other_denominator.is_zero() {
            return None;
        }
        Some(self.compare_products(other_denominator, other, denominator))
    }

    common_integer_methods!(BigUint);

    fn div_floor(&self, rhs: &Self) -> Self {
        BigUint::checked_div(self, rhs).expect("unsigned division by zero")
    }

    fn mod_floor(&self, rhs: &Self) -> Self {
        BigUint::checked_rem(self, rhs).expect("unsigned remainder by zero")
    }

    fn div_mod_floor(&self, rhs: &Self) -> (Self, Self) {
        BigUint::div_rem(self, rhs)
    }
}

// Generic byte conversion is signed two's complement for Integer and
// unsigned magnitude for BigUint. Both use minimal encodings on output.
macro_rules! byte_traits {
    ($ty:ty, $read_be:ident, $read_le:ident, $write_be:ident, $write_le:ident) => {
        impl num_traits::FromBytes for $ty {
            type Bytes = [u8];

            fn from_be_bytes(bytes: &[u8]) -> Self {
                Self::$read_be(bytes)
            }

            fn from_le_bytes(bytes: &[u8]) -> Self {
                Self::$read_le(bytes)
            }
        }

        impl num_traits::ToBytes for $ty {
            type Bytes = Vec<u8>;

            fn to_be_bytes(&self) -> Vec<u8> {
                self.$write_be()
            }

            fn to_le_bytes(&self) -> Vec<u8> {
                self.$write_le()
            }
        }
    };
}

byte_traits!(
    Integer,
    from_signed_bytes_be,
    from_signed_bytes_le,
    to_signed_bytes_be,
    to_signed_bytes_le
);
byte_traits!(
    BigUint,
    from_bytes_be,
    from_bytes_le,
    to_bytes_be,
    to_bytes_le
);

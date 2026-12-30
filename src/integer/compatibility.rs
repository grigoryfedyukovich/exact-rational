use super::{BigUint, Integer, OutOfRange};

impl Integer {
    /// The integer minus one.
    pub const NEG_ONE: Self = Self::MINUS_ONE;
}

impl BigUint {
    /// Counts consecutive set bits starting at the least significant bit.
    pub fn trailing_ones(&self) -> u64 {
        let words = self.words();
        let full_words = words.iter().take_while(|&&word| word == u64::MAX).count();
        full_words as u64 * u64::BITS as u64
            + u64::from(words.get(full_words).map_or(0, |word| word.trailing_ones()))
    }
}

macro_rules! round_to_multiple {
    ($ty:ty, $remainder:expr) => {
        impl $ty {
            /// Rounds to the nearest multiple in the direction of the divisor's sign.
            /// Panics if the divisor is zero.
            pub fn next_multiple_of(&self, divisor: &Self) -> Self {
                let remainder = ($remainder)(self, divisor);
                if remainder.is_zero() {
                    self.clone()
                } else {
                    self.add(&divisor.sub(&remainder))
                }
            }

            /// Rounds to the nearest multiple in the direction opposite the divisor's sign.
            /// Panics if the divisor is zero.
            pub fn prev_multiple_of(&self, divisor: &Self) -> Self {
                self.sub(&($remainder)(self, divisor))
            }
        }
    };
}

round_to_multiple!(Integer, Integer::mod_floor);
round_to_multiple!(BigUint, |value: &BigUint, divisor: &BigUint| value
    .checked_rem(divisor)
    .expect("unsigned remainder by zero"));

macro_rules! bool_conversion {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl From<bool> for $ty {
                fn from(value: bool) -> Self {
                    if value { Self::ONE } else { Self::ZERO }
                }
            }
        )+
    };
}

bool_conversion!(Integer, BigUint);

macro_rules! checked_unsigned_conversion {
    ($($source:ty),+ $(,)?) => {
        $(
            impl TryFrom<$source> for BigUint {
                type Error = OutOfRange;

                fn try_from(value: $source) -> Result<Self, Self::Error> {
                    u128::try_from(value).map(Self::from).map_err(|_| OutOfRange)
                }
            }
        )+
    };
}

checked_unsigned_conversion!(i8, i16, i32, i64, i128, isize);

#[cfg(feature = "num-compat")]
mod num_compat {
    use super::{BigUint, Integer};
    use crate::Sign;
    use num_traits::{Pow, bounds::LowerBounded};

    impl LowerBounded for BigUint {
        fn min_value() -> Self {
            Self::ZERO
        }
    }

    fn pow_unsigned(base: &BigUint, exponent: Option<u128>) -> BigUint {
        if exponent == Some(0) || base.is_one() {
            return BigUint::ONE;
        }
        if base.is_zero() {
            return BigUint::ZERO;
        }
        let mut exponent = exponent.expect("integer power bit length overflow");
        let minimum_bits_per_power = u128::from(base.bits() - 1);
        assert!(
            exponent <= (usize::MAX as u128 - 1) / minimum_bits_per_power,
            "integer power bit length overflow"
        );
        if let Ok(exponent) = u32::try_from(exponent) {
            return BigUint::pow(base, exponent);
        }

        let mut factor = base.clone();
        let mut result = BigUint::ONE;
        loop {
            if exponent & 1 == 1 {
                result = result.mul(&factor);
            }
            exponent >>= 1;
            if exponent == 0 {
                return result;
            }
            factor = factor.mul(&factor);
        }
    }

    fn pow_signed(base: &Integer, exponent: Option<u128>, odd: bool) -> Integer {
        let sign = if base.is_negative() && odd {
            Sign::Minus
        } else {
            Sign::Plus
        };
        Integer::from_biguint(sign, pow_unsigned(base.magnitude(), exponent))
    }

    macro_rules! power {
        ($base:ty, $exponent:ty, $evaluate:expr) => {
            impl Pow<$exponent> for &$base {
                type Output = $base;

                fn pow(self, exponent: $exponent) -> $base {
                    ($evaluate)(self, exponent)
                }
            }

            impl Pow<$exponent> for $base {
                type Output = $base;

                fn pow(self, exponent: $exponent) -> $base {
                    Pow::pow(&self, exponent)
                }
            }
        };
    }

    // Generic callers may pass primitive powers by reference or by value.
    macro_rules! primitive_powers {
        ($($exponent:ty),+ $(,)?) => {
            $(
                power!(BigUint, &$exponent, |base, &exponent| {
                    pow_unsigned(base, Some(exponent as u128))
                });
                power!(Integer, &$exponent, |base, &exponent| {
                    pow_signed(base, Some(exponent as u128), exponent & 1 == 1)
                });
            )+
        };
    }

    primitive_powers!(u8, u16, u32, u64, u128, usize);

    macro_rules! owned_exponents {
        ($($exponent:ty),+ $(,)?) => {
            $(
                power!(BigUint, $exponent, |base, exponent| Pow::pow(base, &exponent));
                power!(Integer, $exponent, |base, exponent| Pow::pow(base, &exponent));
            )+
        };
    }

    // Pow<u32> is already implemented in traits.rs. With several primitive
    // choices an unsuffixed integer literal defaults to i32. Preserve the
    // old positive-literal calls and reject negative powers explicitly.
    owned_exponents!(u8, u16, u64, u128, usize);
    power!(BigUint, i32, |base, exponent: i32| {
        Pow::pow(
            base,
            u32::try_from(exponent).expect("negative integer exponent"),
        )
    });
    power!(Integer, i32, |base, exponent: i32| {
        Pow::pow(
            base,
            u32::try_from(exponent).expect("negative integer exponent"),
        )
    });

    power!(BigUint, &BigUint, |base, exponent: &BigUint| {
        pow_unsigned(base, exponent.to_u128())
    });
    power!(Integer, &BigUint, |base, exponent: &BigUint| {
        pow_signed(base, exponent.to_u128(), exponent.is_odd())
    });
    power!(BigUint, BigUint, |base, exponent: BigUint| {
        Pow::pow(base, &exponent)
    });
    power!(Integer, BigUint, |base, exponent: BigUint| {
        Pow::pow(base, &exponent)
    });
}

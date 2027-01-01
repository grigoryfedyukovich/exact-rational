use super::Integer;
use crate::{
    Nat, gcd,
    nat::divide::{self, Magnitude},
};

impl Integer {
    /// Divides with the quotient truncated toward zero. A nonzero remainder
    /// has the dividend's sign. Returns `None` if `rhs` is zero.
    pub fn checked_div_rem(&self, rhs: &Self) -> Option<(Self, Self)> {
        if rhs.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some((Self::ZERO, Self::ZERO));
        }

        let dividend_negative = self.is_negative();
        let quotient_negative = dividend_negative ^ rhs.is_negative();
        if let (Some(dividend), Some(divisor)) = (self.magnitude_u128(), rhs.magnitude_u128()) {
            let quotient = dividend / divisor;
            let remainder = dividend - quotient * divisor;
            return Some((
                Self::from_u128_parts(quotient_negative, quotient),
                Self::from_u128_parts(dividend_negative, remainder),
            ));
        }

        let (quotient, remainder) =
            divide::div_rem::<true, true>(self.mag.words(), rhs.mag.words());
        Some((
            Self::from_division_magnitude(quotient_negative, quotient),
            Self::from_division_magnitude(dividend_negative, remainder),
        ))
    }

    /// Returns the quotient truncated toward zero, or `None` if `rhs` is zero.
    pub fn checked_div(&self, rhs: &Self) -> Option<Self> {
        if rhs.is_zero() {
            return None;
        }
        let negative = self.is_negative() ^ rhs.is_negative();
        if let (Some(dividend), Some(divisor)) = (self.magnitude_u128(), rhs.magnitude_u128()) {
            return Some(Self::from_u128_parts(negative, dividend / divisor));
        }
        let (quotient, _) = divide::div_rem::<true, false>(self.mag.words(), rhs.mag.words());
        Some(Self::from_division_magnitude(negative, quotient))
    }

    #[inline]
    fn try_div_assign_word(&mut self, rhs: &Self) -> bool {
        if self.mag.try_div_assign_word(&rhs.mag) {
            // A wide dividend divided by one word has a nonzero quotient.
            self.negative ^= rhs.negative;
            true
        } else {
            false
        }
    }

    #[inline]
    pub(super) fn div_ref(&self, rhs: &Self) -> Self {
        self.checked_div(rhs).expect("integer division by zero")
    }

    #[inline]
    pub(super) fn div_owned(mut self, rhs: &Self) -> Self {
        if self.try_div_assign_word(rhs) {
            self
        } else {
            self.div_ref(rhs)
        }
    }

    pub(super) fn div_assign_ref(&mut self, rhs: &Self) {
        if !self.try_div_assign_word(rhs) {
            *self = self.div_ref(rhs);
        }
    }

    /// Returns the remainder from truncating division, or `None` if `rhs` is zero.
    pub fn checked_rem(&self, rhs: &Self) -> Option<Self> {
        if rhs.is_zero() {
            return None;
        }
        let negative = self.is_negative();
        if let (Some(dividend), Some(divisor)) = (self.magnitude_u128(), rhs.magnitude_u128()) {
            return Some(Self::from_u128_parts(negative, dividend % divisor));
        }
        let (_, remainder) = divide::div_rem::<false, true>(self.mag.words(), rhs.mag.words());
        Some(Self::from_division_magnitude(negative, remainder))
    }

    #[inline]
    pub(super) fn from_division_magnitude(negative: bool, magnitude: Magnitude) -> Self {
        match magnitude {
            Magnitude::Inline(value) => Self::from_u128_parts(negative, value),
            Magnitude::Wide(value) => Self::large(negative, value),
        }
    }

    /// Divides with the quotient rounded down. A nonzero remainder has the
    /// divisor's sign. Returns `None` if `rhs` is zero.
    pub fn checked_div_mod_floor(&self, rhs: &Self) -> Option<(Self, Self)> {
        let (quotient, remainder) = self.checked_div_rem(rhs)?;
        if !remainder.is_zero() && remainder.is_negative() != rhs.is_negative() {
            Some((quotient.sub(&Self::ONE), remainder.add(rhs)))
        } else {
            Some((quotient, remainder))
        }
    }

    /// Returns the quotient rounded down, or `None` if `rhs` is zero.
    pub fn checked_div_floor(&self, rhs: &Self) -> Option<Self> {
        if self.is_negative() == rhs.is_negative() {
            return self.checked_div(rhs);
        }
        let (quotient, remainder) = self.checked_div_rem(rhs)?;
        Some(if remainder.is_zero() {
            quotient
        } else {
            quotient.sub(&Self::ONE)
        })
    }

    /// Returns the remainder from floor division, or `None` if `rhs` is zero.
    pub fn checked_mod_floor(&self, rhs: &Self) -> Option<Self> {
        let remainder = self.checked_rem(rhs)?;
        if !remainder.is_zero() && remainder.is_negative() != rhs.is_negative() {
            Some(remainder.add(rhs))
        } else {
            Some(remainder)
        }
    }

    /// Returns the Euclidean quotient and remainder with
    /// `0 <= remainder < |rhs|`, or `None` if `rhs` is zero.
    pub fn checked_div_rem_euclid(&self, rhs: &Self) -> Option<(Self, Self)> {
        let (quotient, remainder) = self.checked_div_rem(rhs)?;
        if !remainder.is_negative() {
            Some((quotient, remainder))
        } else if rhs.is_negative() {
            Some((quotient.add(&Self::ONE), remainder.sub(rhs)))
        } else {
            Some((quotient.sub(&Self::ONE), remainder.add(rhs)))
        }
    }

    /// Returns the nonnegative greatest common divisor. The GCD of two zeros is zero.
    pub fn gcd(&self, rhs: &Self) -> Self {
        Self {
            negative: false,
            mag: self.mag.gcd(&rhs.mag),
        }
    }

    /// Returns the nonnegative least common multiple. A zero operand yields zero.
    pub fn lcm(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::ZERO;
        }
        if let (Some(left), Some(right)) = (self.magnitude_u128(), rhs.magnitude_u128()) {
            let reduced = left / gcd::double(left, right);
            return match reduced.checked_mul(right) {
                Some(value) => Self::from_u128_parts(false, value),
                None => {
                    Self::from_magnitude(false, Nat::from_u128(reduced).mul(&Nat::from_u128(right)))
                }
            };
        }

        let left = self.as_nat();
        let right = rhs.as_nat();
        let common = gcd::gcd(&left, &right);
        let multiple = if common.is_one() {
            left.mul(&right)
        } else if common == *left {
            right.into_owned()
        } else if common == *right {
            left.into_owned()
        } else {
            left.div_exact(&common).mul(&right)
        };
        Self::from_magnitude(false, multiple)
    }

    /// Raises this integer to `exponent` exactly. Any base to the zeroth power is one.
    pub fn pow(&self, mut exponent: u32) -> Self {
        if exponent == 0 {
            return Self::ONE;
        }
        if exponent == 1 {
            return self.clone();
        }
        if let Some(value) = self
            .magnitude_u128()
            .and_then(|value| value.checked_pow(exponent))
        {
            return Self::from_u128_parts(self.is_negative() && exponent % 2 == 1, value);
        }

        let mut factor = self.clone();
        let mut power = Self::ONE;
        loop {
            if exponent % 2 == 1 {
                power = power.mul(&factor);
            }
            exponent >>= 1;
            if exponent == 0 {
                return power;
            }
            factor = factor.mul(&factor);
        }
    }
}

impl Integer {
    /// Quotient rounded toward positive infinity. Returns `None` on division by zero.
    pub fn checked_div_ceil(&self, rhs: &Self) -> Option<Self> {
        if self.is_negative() != rhs.is_negative() {
            return self.checked_div(rhs);
        }
        let (quotient, remainder) = self.checked_div_rem(rhs)?;
        Some(if remainder.is_zero() {
            quotient
        } else {
            quotient.add(&Self::ONE)
        })
    }

    /// Truncating quotient and remainder. Panics on a zero divisor.
    pub fn div_rem(&self, rhs: &Self) -> (Self, Self) {
        self.checked_div_rem(rhs).expect("integer division by zero")
    }

    /// Floor quotient and corresponding remainder. Panics on a zero divisor.
    pub fn div_mod_floor(&self, rhs: &Self) -> (Self, Self) {
        self.checked_div_mod_floor(rhs)
            .expect("integer division by zero")
    }

    /// Quotient rounded down. Panics on a zero divisor.
    pub fn div_floor(&self, rhs: &Self) -> Self {
        self.checked_div_floor(rhs)
            .expect("integer division by zero")
    }

    /// Quotient rounded up. Panics on a zero divisor.
    pub fn div_ceil(&self, rhs: &Self) -> Self {
        self.checked_div_ceil(rhs)
            .expect("integer division by zero")
    }

    /// Remainder with the divisor's sign or zero. Panics on a zero divisor.
    pub fn mod_floor(&self, rhs: &Self) -> Self {
        self.checked_mod_floor(rhs)
            .expect("integer remainder by zero")
    }
}

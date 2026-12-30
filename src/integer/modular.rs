use super::{BigUint, Integer, Sign};

impl BigUint {
    /// Raises this integer to `exponent` modulo `modulus`.
    ///
    /// Panics if `modulus` is zero.
    pub fn modpow(&self, exponent: &Self, modulus: &Self) -> Self {
        assert!(
            !modulus.is_zero(),
            "attempt to calculate with zero modulus!"
        );

        let bits = exponent.bits();
        if bits == 0 {
            return Self::ONE % modulus;
        }

        let base = self % modulus;
        let mut power = base.clone();
        for index in (0..bits - 1).rev() {
            power = (&power * &power) % modulus;
            if exponent.bit(index) {
                power = (&power * &base) % modulus;
            }
        }
        power
    }

    /// Returns the modular multiplicative inverse, if it exists.
    ///
    /// Panics if `modulus` is zero.
    pub fn modinv(&self, modulus: &Self) -> Option<Self> {
        assert!(
            !modulus.is_zero(),
            "attempt to calculate with zero modulus!"
        );

        let mut previous_remainder = modulus.clone();
        let mut remainder = self % modulus;
        let mut previous_coefficient = Integer::ZERO;
        let mut coefficient = Integer::ONE;

        // Track only the coefficient of `self` in the extended Euclidean algorithm.
        while !remainder.is_zero() {
            let (quotient, next_remainder) = previous_remainder.div_rem(&remainder);
            (previous_remainder, remainder) = (remainder, next_remainder);
            let next_coefficient = &previous_coefficient - Integer::from(quotient) * &coefficient;
            (previous_coefficient, coefficient) = (coefficient, next_coefficient);
        }

        previous_remainder.is_one().then(|| {
            previous_coefficient
                .mod_floor(&Integer::from(modulus.clone()))
                .mag
        })
    }
}

impl Integer {
    /// Raises this integer to `exponent` and returns its floor remainder modulo `modulus`.
    ///
    /// Panics if `exponent` is negative or `modulus` is zero.
    pub fn modpow(&self, exponent: &Self, modulus: &Self) -> Self {
        assert!(
            !exponent.is_negative(),
            "negative exponentiation is not supported!"
        );

        let magnitude = self.mag.modpow(&exponent.mag, &modulus.mag);
        let negative_power = self.is_negative() && exponent.is_odd();
        let power = Self::from_biguint(
            if negative_power {
                Sign::Minus
            } else {
                Sign::Plus
            },
            magnitude,
        );
        if !power.is_zero() && negative_power != modulus.is_negative() {
            power + modulus
        } else {
            power
        }
    }

    /// Returns the modular multiplicative inverse, if it exists.
    ///
    /// Panics if `modulus` is zero.
    pub fn modinv(&self, modulus: &Self) -> Option<Self> {
        let inverse = self.mag.modinv(&modulus.mag)?;
        let magnitude = if self.is_negative() == modulus.is_negative() {
            inverse
        } else {
            // Preserve num-bigint 0.5.1's result for opposite signs modulo ±1.
            &modulus.mag - inverse
        };
        Some(Self::from_biguint(modulus.sign(), magnitude))
    }
}

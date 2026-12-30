use super::{BigUint, Integer, Sign};

impl BigUint {
    /// Returns the greatest integer whose square does not exceed `self`.
    pub fn sqrt(&self) -> Self {
        self.nth_root(2)
    }

    /// Returns the greatest integer whose cube does not exceed `self`.
    pub fn cbrt(&self) -> Self {
        self.nth_root(3)
    }

    /// Returns the greatest integer whose `n`th power does not exceed `self`.
    ///
    /// Panics if `n` is zero.
    pub fn nth_root(&self, n: u32) -> Self {
        assert!(n > 0, "root degree n must be at least 1");
        let bits = self.bits();
        if n == 1 || bits <= 1 {
            return self.clone();
        }
        let degree = u64::from(n);
        if bits <= degree {
            return Self::ONE;
        }
        let root_bits = bits.div_ceil(degree) as usize;
        if let Some(value) = self.to_u128() {
            if n == 2 {
                return Self::from(value.isqrt());
            }
            // The root has at most 43 bits here, so the upper bound fits in u128.
            let mut lower = 1u128 << (root_bits - 1);
            let mut upper = 1u128 << root_bits;
            while upper - lower > 1 {
                let middle = (lower + upper) / 2;
                if middle.checked_pow(n).is_some_and(|power| power <= value) {
                    lower = middle;
                } else {
                    upper = middle;
                }
            }
            return Self::from(lower);
        }

        if root_bits as u64 <= degree || root_bits <= 8 {
            // With a small root or a large degree, bisection gives a tighter
            // iteration bound than Newton's method starting at a power of two.
            let mut lower = Self::ONE.shl_bits(root_bits - 1);
            let mut upper = Self::ONE.shl_bits(root_bits);
            while upper.sub(&lower) > Self::ONE {
                let middle = upper.add(&lower).shr_bits(1);
                if middle.pow(n) <= *self {
                    lower = middle;
                } else {
                    upper = middle;
                }
            }
            return lower;
        }

        // Discard n bits of the radicand per bit of the root to obtain its
        // leading eight bits. Increment that prefix to bound the full root.
        let scale = root_bits - 8;
        let prefix = self.shr_bits(scale * n as usize).nth_root(n);
        let mut upper = prefix.add(&Self::ONE).shl_bits(scale);
        let divisor = Self::from(degree);
        let weight = Self::from(degree - 1);
        // Starting above the real root, integer Newton steps decrease until
        // they reach the floor of the root and the next step ceases to decrease.
        loop {
            let quotient = self / upper.pow(n - 1);
            let next = upper.mul(&weight).add(&quotient) / &divisor;
            if next >= upper {
                return upper;
            }
            upper = next;
        }
    }

    /// Converts to the nearest `f32`, rounding ties to even.
    /// Values beyond the rounding range return positive infinity.
    pub fn to_f32(&self) -> Option<f32> {
        let bits = self.with_words_le(|words| rounded_float_bits(words, 23, 127));
        Some(f32::from_bits(bits as u32))
    }

    /// Converts to the nearest `f64`, rounding ties to even.
    /// Values beyond the rounding range return positive infinity.
    pub fn to_f64(&self) -> Option<f64> {
        let bits = self.with_words_le(|words| rounded_float_bits(words, 52, 1023));
        Some(f64::from_bits(bits))
    }

    /// Truncates a finite `f32` toward zero and converts the result if nonnegative.
    pub fn from_f32(value: f32) -> Option<Self> {
        Self::from_f64(f64::from(value))
    }

    /// Truncates a finite `f64` toward zero and converts the result if nonnegative.
    pub fn from_f64(value: f64) -> Option<Self> {
        if !value.is_finite() || value <= -1.0 {
            return None;
        }
        if value < 1.0 {
            return Some(Self::ZERO);
        }

        let bits = value.to_bits();
        let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
        let exponent = ((bits >> 52) as i32) - 1023 - 52;
        Some(if exponent >= 0 {
            Self::from(significand).shl_bits(exponent as usize)
        } else {
            Self::from(significand >> -exponent)
        })
    }
}

impl Integer {
    /// Returns the truncated square root. Panics for a negative integer.
    pub fn sqrt(&self) -> Self {
        assert!(!self.is_negative(), "square root is imaginary");
        Self::from(self.magnitude().sqrt())
    }

    /// Returns the cube root truncated toward zero.
    pub fn cbrt(&self) -> Self {
        Self::from_biguint(self.sign(), self.magnitude().cbrt())
    }

    /// Returns the `n`th root truncated toward zero.
    ///
    /// Panics if `n` is zero or if `n` is even and `self` is negative.
    pub fn nth_root(&self, n: u32) -> Self {
        assert!(
            !(self.is_negative() && n.is_multiple_of(2)),
            "root of degree {n} is imaginary"
        );
        Self::from_biguint(self.sign(), self.magnitude().nth_root(n))
    }

    /// Converts to the nearest `f32`, rounding ties to even and preserving sign.
    pub fn to_f32(&self) -> Option<f32> {
        let magnitude = self.magnitude().to_f32()?;
        Some(if self.is_negative() {
            -magnitude
        } else {
            magnitude
        })
    }

    /// Converts to the nearest `f64`, rounding ties to even and preserving sign.
    pub fn to_f64(&self) -> Option<f64> {
        let magnitude = self.magnitude().to_f64()?;
        Some(if self.is_negative() {
            -magnitude
        } else {
            magnitude
        })
    }

    /// Truncates a finite `f32` toward zero.
    pub fn from_f32(value: f32) -> Option<Self> {
        Self::from_f64(f64::from(value))
    }

    /// Truncates a finite `f64` toward zero.
    pub fn from_f64(value: f64) -> Option<Self> {
        let sign = if value.is_sign_negative() {
            Sign::Minus
        } else {
            Sign::Plus
        };
        let magnitude = BigUint::from_f64(value.abs())?;
        Some(Self::from_biguint(sign, magnitude))
    }
}

fn rounded_float_bits(words: &[u64], fraction_bits: u32, bias: u32) -> u64 {
    let Some(&high) = words.last() else {
        return 0;
    };
    let infinity = u64::from(2 * bias + 1) << fraction_bits;
    if words.len() > (bias as usize + 1).div_ceil(64) {
        return infinity;
    }
    let bits = (words.len() - 1) * 64 + (64 - high.leading_zeros()) as usize;
    let mut exponent = bits - 1;
    if exponent > bias as usize {
        return infinity;
    }

    let precision = fraction_bits as usize + 1;
    let mut significand;
    if bits <= precision {
        significand = high << (precision - bits);
    } else {
        let shift = bits - precision;
        let word_index = shift / 64;
        let offset = shift % 64;
        significand = words[word_index] >> offset;
        if offset != 0 {
            significand |= words.get(word_index + 1).copied().unwrap_or(0) << (64 - offset);
        }

        let guard = shift - 1;
        let guard_word = words[guard / 64];
        let guard_mask = 1u64 << (guard % 64);
        if guard_word & guard_mask != 0 {
            let sticky = guard_word & (guard_mask - 1) != 0
                || words[..guard / 64].iter().any(|&word| word != 0);
            significand += u64::from(sticky || significand & 1 != 0);
            if significand == 1 << precision {
                significand >>= 1;
                exponent += 1;
            }
        }
    }

    let fraction = significand & ((1 << fraction_bits) - 1);
    (((exponent as u64) + u64::from(bias)) << fraction_bits) | fraction
}

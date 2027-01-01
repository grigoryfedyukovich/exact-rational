//! Checked exact word quotients using low-to-high base-2^64 cancellation.
use super::BigUint;
#[cfg(feature = "num-compat")]
use super::Integer;
use alloc::vec::Vec;

fn div_word_exact(words: &[u64], divisor: u64) -> Option<BigUint> {
    debug_assert!(divisor > 1);
    let shift = divisor.trailing_zeros();
    let unit = divisor >> shift;
    if words
        .first()
        .is_some_and(|w| w & ((1u64 << shift) - 1) != 0)
    {
        return None;
    }

    let digit = |(i, &word): (usize, &u64)| {
        if shift == 0 {
            word
        } else {
            (word >> shift) | (words.get(i + 1).copied().unwrap_or(0) << (64 - shift))
        }
    };
    if unit == 1 {
        // The low-bit check above proves this shift is an exact quotient.
        let mut quotient = words.iter().enumerate().map(digit);
        if words.len() <= 3 && words.get(2).copied().unwrap_or(0) >> shift == 0 {
            let low = u128::from(quotient.next().unwrap_or(0));
            let high = u128::from(quotient.next().unwrap_or(0));
            return Some(BigUint::from(low | (high << 64)));
        }
        return Some(BigUint::from_words_le(quotient.collect()));
    }

    // The seed is an inverse modulo 32 for odd units. Each Newton
    // iteration doubles the known low bits, so four cover a full word.
    let mut inverse = unit.wrapping_mul(3) ^ 2;
    for _ in 0..4 {
        inverse = inverse.wrapping_mul(2u64.wrapping_sub(unit.wrapping_mul(inverse)));
    }
    let mut carry = 0u64;
    let mut step = |position| {
        let digit = digit(position);
        let q = digit.wrapping_sub(carry).wrapping_mul(inverse);
        let product = u128::from(q) * u128::from(unit) + u128::from(carry);
        debug_assert_eq!(product as u64, digit);
        carry = (product >> 64) as u64;
        q
    };
    // A three-word dividend divided by a word can shrink inline. Avoid
    // allocating the quotient until the final width is known.
    if words.len() <= 3 {
        let mut quotient = [0u64; 3];
        for (out, q) in quotient
            .iter_mut()
            .zip(words.iter().enumerate().map(&mut step))
        {
            *out = q;
        }
        if carry != 0 {
            return None;
        }
        return Some(if quotient[2] == 0 {
            BigUint::from(u128::from(quotient[0]) | (u128::from(quotient[1]) << 64))
        } else {
            BigUint::from_words_le(quotient.to_vec())
        });
    }
    let quotient: Vec<_> = words.iter().enumerate().map(step).collect();
    // A nonzero high carry would make quotient * divisor exceed the
    // dividend. With zero carry all product words are exactly the input.
    if carry != 0 {
        return None;
    }
    Some(BigUint::from_words_le(quotient))
}

impl BigUint {
    pub(super) fn checked_exact_quotient(&self, divisor: &Self) -> Option<Self> {
        if divisor.is_zero() {
            return None;
        }
        if divisor.is_one() {
            return Some(self.clone());
        }
        if self.is_zero() {
            return Some(Self::ZERO);
        }
        if self == divisor {
            return Some(Self::ONE);
        }
        if let (Some(a), Some(b)) = (self.to_u128(), divisor.to_u128()) {
            if (a | b) <= u64::MAX as u128 {
                let (a, b) = (a as u64, b as u64);
                let q = a / b;
                return (a - q * b == 0).then(|| Self::from(q));
            }
            let q = a / b;
            return (a - q * b == 0).then(|| Self::from(q));
        }
        if let Some(d) = divisor.to_u64() {
            return div_word_exact(self.words(), d);
        }
        let (q, r) = self.div_rem(divisor);
        r.is_zero().then_some(q)
    }
}

#[cfg(feature = "num-compat")]
impl Integer {
    #[inline]
    pub(super) fn exact_quotient_or_div(self, divisor: Self) -> Self {
        if divisor.mag.is_one() {
            return if divisor.negative { -self } else { self };
        }
        let negative = self.negative ^ divisor.negative;
        if let Some(a) = self.magnitude_u128() {
            return match divisor.magnitude_u128() {
                Some(0) => self / divisor,
                Some(b) => {
                    let q = if (a | b) <= u64::MAX as u128 {
                        u128::from((a as u64) / (b as u64))
                    } else {
                        a / b
                    };
                    Self::from_u128_parts(negative, q)
                }
                None => Self::ZERO,
            };
        }
        if let Some(d) = divisor.mag.to_u64()
            && d > 1
            && let Some(mag) = div_word_exact(self.mag.words(), d)
        {
            return Self {
                negative: negative && !mag.is_zero(),
                mag,
            };
        }
        self / divisor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    #[test]
    fn exact_word_quotient_boundaries() {
        let mut seed = 0xa58b_8e12_933c_2f41u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for width in [3, 4, 8, 32] {
            for i in 0..256 {
                let q = BigUint::from_words_le((0..width).map(|_| next()).collect());
                let d = match i % 5 {
                    0 => u64::MAX,
                    1 => 1u64 << 63,
                    2 => 3u64 << 57,
                    3 => next() | 1,
                    _ => (next() | 1) << 1,
                }
                .max(2);
                let n = &q * d;
                let got = n.checked_exact_quotient(&BigUint::from(d));
                assert_eq!(got, Some(q));
                assert_eq!((&n + 1u32).checked_exact_quotient(&BigUint::from(d)), None);
            }
        }
        assert_eq!(BigUint::ZERO.checked_exact_quotient(&BigUint::ZERO), None);
        assert_eq!(
            BigUint::from_words_le(vec![1, 0, 1]).checked_exact_quotient(&BigUint::from(2u32)),
            None
        );
    }
}

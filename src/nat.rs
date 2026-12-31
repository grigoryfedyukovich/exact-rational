use alloc::{vec, vec::Vec};
use core::cmp::Ordering;
use core::fmt;

pub(crate) mod divide;
mod multiply;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Nat(pub(crate) Vec<u64>);

const WORD_BITS: u32 = u64::BITS;
const DECIMAL_DIGITS: usize = 19;
const DECIMAL_RADIX: u64 = 10u64.pow(DECIMAL_DIGITS as u32);

impl Nat {
    pub(crate) fn normalize(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    pub(crate) fn from_u128(value: u128) -> Self {
        let high = (value >> WORD_BITS) as u64;
        let low = value as u64;
        if high != 0 {
            Self(vec![low, high])
        } else if low != 0 {
            Self(vec![low])
        } else {
            Self(Vec::new())
        }
    }

    pub(crate) fn decimal(input: &str) -> Option<Self> {
        if input.is_empty() || !input.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        // Keep short components allocation-light. For very long components,
        // share the balanced integer parser after enforcing the stricter
        // Rational grammar above (in particular, no separators or signs).
        if input.len() > 32 * DECIMAL_DIGITS {
            return crate::BigUint::from_str_radix(input, 10)
                .ok()
                .map(|n| Self(n.into_words_le()));
        }
        let first_width = (input.len() - 1) % DECIMAL_DIGITS + 1;
        let bytes = input.as_bytes();
        let (first, rest) = bytes.split_at(first_width);
        let read_word = |digits: &[u8]| {
            digits
                .iter()
                .fold(0, |word, &digit| word * 10 + u64::from(digit - b'0'))
        };

        let mut value = Self::from_u128(u128::from(read_word(first)));
        for digits in rest.as_chunks::<DECIMAL_DIGITS>().0 {
            value.mul_add_word(DECIMAL_RADIX, read_word(digits));
        }
        Some(value)
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn is_one(&self) -> bool {
        self.0 == [1]
    }

    pub(crate) fn bits(&self) -> usize {
        self.0.last().map_or(0, |high| {
            (self.0.len() - 1) * WORD_BITS as usize + (WORD_BITS - high.leading_zeros()) as usize
        })
    }

    pub(crate) fn to_u128(&self) -> Option<u128> {
        match self.0.as_slice() {
            [] => Some(0),
            &[low] => Some(u128::from(low)),
            &[low, high] => Some((u128::from(high) << WORD_BITS) | u128::from(low)),
            _ => None,
        }
    }

    pub(crate) fn add(&self, rhs: &Self) -> Self {
        let (long, short) = if self.0.len() >= rhs.0.len() {
            (&self.0, &rhs.0)
        } else {
            (&rhs.0, &self.0)
        };
        let mut sum = Vec::with_capacity(long.len() + 1);
        let mut carry = 0;
        for (&left, &right) in long.iter().zip(short) {
            let total = u128::from(left) + u128::from(right) + carry;
            sum.push(total as u64);
            carry = total >> WORD_BITS;
        }
        for &word in &long[short.len()..] {
            let total = u128::from(word) + carry;
            sum.push(total as u64);
            carry = total >> WORD_BITS;
        }
        if carry != 0 {
            sum.push(carry as u64);
        }
        Self(sum)
    }

    // Add a canonical magnitude using this allocation as the destination.
    pub(crate) fn add_assign_words(&mut self, rhs: &[u64]) {
        self.0.resize(self.0.len().max(rhs.len()), 0);
        let mut carry = false;
        for (word, &right) in self.0.iter_mut().zip(rhs) {
            (*word, carry) = word.carrying_add(right, carry);
        }
        for word in &mut self.0[rhs.len()..] {
            if !carry {
                break;
            }
            (*word, carry) = word.overflowing_add(1);
        }
        if carry {
            self.0.push(1);
        }
    }

    // The caller establishes self >= rhs. Restore the canonical word count.
    pub(crate) fn sub_assign_words(&mut self, rhs: &[u64]) {
        assert!(self.0.len() >= rhs.len(), "negative natural difference");
        let mut borrow = false;
        for (word, &right) in self.0.iter_mut().zip(rhs) {
            (*word, borrow) = word.borrowing_sub(right, borrow);
        }
        for word in &mut self.0[rhs.len()..] {
            if !borrow {
                break;
            }
            (*word, borrow) = word.overflowing_sub(1);
        }
        assert!(!borrow, "negative natural difference");
        self.normalize();
    }

    pub(crate) fn sub(&self, rhs: &Self) -> Self {
        let mut difference = self.clone();
        difference.sub_assign_words(&rhs.0);
        difference
    }

    pub(crate) fn mul(&self, rhs: &Self) -> Self {
        Self::mul_words(&self.0, &rhs.0)
    }

    fn mul_words(a: &[u64], b: &[u64]) -> Self {
        let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
        match short {
            [] => return Self(Vec::new()),
            &[word] => {
                let mut words = Vec::with_capacity(long.len() + 1);
                let mut carry = 0;
                for &digit in long {
                    let (low, high) = digit.carrying_mul_add(word, carry, 0);
                    words.push(low);
                    carry = high;
                }
                if carry != 0 {
                    words.push(carry);
                }
                return Self(words);
            }
            _ => {}
        }
        let mut words = vec![0; long.len() + short.len()];
        multiply::into(long, short, &mut words);
        let mut result = Self(words);
        result.normalize();
        result
    }

    // Compare a*b with c*d when leading-word bounds overlap. A common
    // stride lets us compare zero-extended products directly.
    pub(crate) fn compare_products(a: &[u64], b: &[u64], c: &[u64], d: &[u64]) -> Ordering {
        let width = (a.len() + b.len()).max(c.len() + d.len());
        const CAP: usize = 16;
        if width > CAP {
            return Self::mul_words(a, b).cmp(&Self::mul_words(c, d));
        }
        let mut left = [0u64; CAP];
        let mut right = [0u64; CAP];
        multiply::schoolbook(a, b, &mut left);
        multiply::schoolbook(c, d, &mut right);
        left[..width].iter().rev().cmp(right[..width].iter().rev())
    }

    pub(crate) fn mul_add_word(&mut self, multiplier: u64, mut carry: u64) {
        for word in &mut self.0 {
            let product = u128::from(*word) * u128::from(multiplier) + u128::from(carry);
            *word = product as u64;
            carry = (product >> WORD_BITS) as u64;
        }
        if carry != 0 {
            self.0.push(carry);
        }
    }

    pub(crate) fn mul_word(&self, multiplier: u64) -> Self {
        match multiplier {
            0 => Self(Vec::new()),
            1 => self.clone(),
            _ => {
                let mut carry = 0;
                let mut words = Vec::with_capacity(self.0.len() + 1);
                words.extend(self.0.iter().map(|&word| {
                    let product = u128::from(word) * u128::from(multiplier) + u128::from(carry);
                    carry = (product >> WORD_BITS) as u64;
                    product as u64
                }));
                if carry != 0 {
                    words.push(carry);
                }
                Self(words)
            }
        }
    }

    pub(crate) fn div_word_in_place(&mut self, divisor: u64) -> u64 {
        let divisor = u128::from(divisor);
        let mut remainder = 0;
        for word in self.0.iter_mut().rev() {
            let partial = (remainder << WORD_BITS) | u128::from(*word);
            let quotient = partial / divisor;
            *word = quotient as u64;
            remainder = partial - quotient * divisor;
        }
        self.normalize();
        remainder as u64
    }

    pub(crate) fn rem_word(&self, divisor: u64) -> u64 {
        assert_ne!(divisor, 0, "natural division by zero");
        let divisor = u128::from(divisor);
        let mut remainder = 0;
        for &word in self.0.iter().rev() {
            remainder = ((remainder << WORD_BITS) | u128::from(word)) % divisor;
        }
        remainder as u64
    }

    pub(crate) fn div_rem(&self, rhs: &Self) -> (Self, Self) {
        let (quotient, remainder) = divide::div_rem::<true, true>(&self.0, &rhs.0);
        (quotient.into_nat(), remainder.into_nat())
    }

    pub(crate) fn remainder(&self, rhs: &Self) -> Self {
        divide::div_rem::<false, true>(&self.0, &rhs.0).1.into_nat()
    }

    pub(crate) fn div_exact(&self, rhs: &Self) -> Self {
        let (quotient, remainder) = self.div_rem(rhs);
        assert!(remainder.is_zero(), "inexact natural division");
        quotient
    }
}

impl Ord for Nat {
    fn cmp(&self, rhs: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&rhs.0.len())
            .then_with(|| self.0.iter().rev().cmp(rhs.0.iter().rev()))
    }
}

impl PartialOrd for Nat {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}

impl fmt::Display for Nat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(value) = self.to_u128() {
            return fmt::Display::fmt(&value, f);
        }

        f.pad_integral(true, "", &crate::integer::decimal_string(self))
    }
}

#[cfg(test)]
mod tests {
    use super::{Nat, multiply};
    use alloc::{string::ToString, vec, vec::Vec};

    fn next_word(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    #[test]
    fn decimal_and_conversion() {
        let values = [
            "0",
            "1",
            "18446744073709551615",
            "18446744073709551616",
            "340282366920938463463374607431768211455",
            "340282366920938463463374607431768211456",
            "123456789012345678901234567890123456789000000000000000000001",
        ];
        for digits in values {
            let value = Nat::decimal(digits).unwrap();
            assert_eq!(value.to_string(), digits);
            assert_eq!(value.to_u128(), digits.parse().ok());
        }
        assert!(Nat::decimal("000").unwrap().is_zero());
        assert!(Nat::decimal("001").unwrap().is_one());
        for invalid in ["", "+1", "-1", "1.0", "1_0", " 1", "١"] {
            assert!(Nat::decimal(invalid).is_none());
        }
        assert_eq!(Nat::from_u128(0).bits(), 0);
        assert_eq!(Nat::from_u128(u128::MAX).bits(), 128);
        assert_eq!(Nat(vec![0, 0, 1]).bits(), 129);
    }

    #[test]
    fn carries_and_borrows() {
        let max = Nat::from_u128(u128::MAX);
        let one = Nat::from_u128(1);
        let next = Nat(vec![0, 0, 1]);
        assert_eq!(max.add(&one), next);
        assert_eq!(next.sub(&one), max);
        assert!(max.sub(&max).is_zero());
        assert!(next > max);
        let square = max.mul(&max);
        assert_eq!(square, Nat(vec![1, 0, u64::MAX - 1, u64::MAX]));
        assert_eq!(square.div_exact(&max), max);
        assert_eq!(max.mul_word(u64::MAX), Nat(vec![1, u64::MAX, u64::MAX - 1]));
    }

    #[test]
    fn multiplication_matches_schoolbook() {
        let mut seed = 0x489e_7734_6efa_f573;
        let cutoff = multiply::KARATSUBA_CUTOFF;
        let mut random = |len| {
            let mut words: Vec<_> = (0..len).map(|_| next_word(&mut seed)).collect();
            if let Some(high) = words.last_mut() {
                *high |= 1;
            }
            Nat(words)
        };

        for short_len in [0, 1, 2, cutoff - 1, cutoff, cutoff + 1, 2 * cutoff, 257] {
            for long_len in [
                short_len,
                short_len + 1,
                (2 * short_len).saturating_sub(1),
                2 * short_len,
                2 * short_len + 1,
                9 * short_len + 3,
            ] {
                let long = random(long_len);
                let short = random(short_len);
                assert_schoolbook_product(&long, &short);
            }
        }

        for len in [
            cutoff,
            cutoff + 1,
            2 * cutoff - 1,
            4 * cutoff + 1,
            multiply::TOOM_CUTOFF - 1,
            multiply::TOOM_CUTOFF,
            multiply::TOOM_CUTOFF + 1,
            513,
            961,
        ] {
            let max = Nat(vec![u64::MAX; len]);
            let mut sparse = vec![0; len];
            sparse[len - 1] = 1;
            let sparse = Nat(sparse);
            let alternating = Nat((0..len)
                .map(|i| if (len - i) % 2 == 1 { u64::MAX } else { 0 })
                .collect());
            assert_schoolbook_product(&max, &max);
            assert_schoolbook_product(&max, &sparse);
            assert_schoolbook_product(&sparse, &sparse);
            assert_schoolbook_product(&max, &alternating);
            assert_schoolbook_product(&random(3 * len + 1), &alternating);
        }
    }

    fn assert_schoolbook_product(left: &Nat, right: &Nat) {
        let mut expected = Nat(vec![0; left.0.len() + right.0.len()]);
        multiply::schoolbook(&left.0, &right.0, &mut expected.0);
        expected.normalize();
        let lengths = (left.0.len(), right.0.len());
        assert_eq!(left.mul(right), expected, "operand lengths {lengths:?}");
        assert_eq!(right.mul(left), expected, "operand lengths {lengths:?}");
    }

    #[test]
    fn division_matches_u128() {
        let mut seed = 0x1234_5678_9abc_def0;
        for index in 0..4096 {
            let dividend =
                (u128::from(next_word(&mut seed)) << 64) | u128::from(next_word(&mut seed));
            let divisor =
                (u128::from(next_word(&mut seed)) << 64) | u128::from(next_word(&mut seed));
            let divisor = (divisor >> (index % 128)).max(1);
            let big_dividend = Nat::from_u128(dividend);
            let (quotient, remainder) = big_dividend.div_rem(&Nat::from_u128(divisor));
            assert_eq!(quotient.to_u128(), Some(dividend / divisor));
            assert_eq!(remainder.to_u128(), Some(dividend % divisor));
            if let Ok(word) = u64::try_from(divisor) {
                assert_eq!(u128::from(big_dividend.rem_word(word)), dividend % divisor);
            }
        }
    }

    #[test]
    fn division_estimate_boundaries() {
        let one = Nat::from_u128(1);
        let radix = Nat(vec![0, 1]);
        // These divisors exercise the second-word correction and the full add-back.
        for divisor in [Nat(vec![u64::MAX, 1 << 63]), Nat(vec![1, 2, 1 << 63])] {
            let remainder = divisor.sub(&one);
            let shifted_divisor = divisor.mul(&radix);
            assert_eq!(
                shifted_divisor.add(&remainder).div_rem(&divisor),
                (radix.clone(), remainder.clone())
            );
            assert_eq!(
                shifted_divisor.sub(&one).div_rem(&divisor),
                (Nat::from_u128(u128::from(u64::MAX)), remainder)
            );
        }
    }

    #[test]
    fn division_recomposes_larger_values() {
        let mut seed = 0x1357_9bdf_2468_ace0;
        for index in 0..4096 {
            let divisor_len = 2 + index % 12;
            let dividend_len = divisor_len + index % 7;
            let mut divisor = Nat((0..divisor_len).map(|_| next_word(&mut seed)).collect());
            divisor.0[divisor_len - 1] = (divisor.0[divisor_len - 1] >> (index % 64)).max(1);
            let mut dividend = Nat((0..dividend_len).map(|_| next_word(&mut seed)).collect());
            dividend.normalize();
            let (quotient, remainder) = dividend.div_rem(&divisor);
            assert!(remainder < divisor);
            assert_eq!(quotient.mul(&divisor).add(&remainder), dividend);
        }
    }
}

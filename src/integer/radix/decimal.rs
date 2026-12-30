use crate::{Nat, nat::divide};
use alloc::borrow::Cow;
use alloc::vec::Vec;
use core::cmp::Ordering;

const CHUNK_DIGITS: usize = 19;
const CHUNK_BASE: u64 = 10u64.pow(CHUNK_DIGITS as u32);
const WORD_BITS: usize = u64::BITS as usize;
const LEAF_WORDS: usize = 16;
const TREE_WORDS: usize = 24;

pub(super) fn digits(value: Cow<'_, Nat>) -> Vec<u8> {
    let bits = value.bits();
    // log10(2) < 30103 / 100000. Split the product to avoid overflow.
    let capacity = bits / 100_000 * 30_103 + bits % 100_000 * 30_103 / 100_000 + 1;
    let mut digits = Vec::with_capacity(capacity);
    let mut places = Vec::new();
    if value.0.len() > TREE_WORDS {
        let mut place = Place {
            divisor: Nat::from_u128(u128::from(CHUNK_BASE)),
            digits: CHUNK_DIGITS,
        };
        while place.bits() <= bits / 2 + 1 {
            let next = place.square();
            places.push(place);
            place = next;
        }
        places.push(place);
    }
    split(value, &places, &mut digits);
    if digits.is_empty() {
        digits.push(0);
    }
    digits
}

// The lowest whole words of 10^digits are zero because it is divisible
// by 2^digits. Store the divisor without them to keep division and squaring
// smaller. Any low dividend words go directly into the remainder.
struct Place {
    divisor: Nat,
    digits: usize,
}

impl Place {
    fn zero_words(&self) -> usize {
        self.digits / WORD_BITS
    }

    fn bits(&self) -> usize {
        self.divisor.bits() + self.zero_words() * WORD_BITS
    }

    fn square(&self) -> Self {
        let mut divisor = self.divisor.mul(&self.divisor);
        let digits = self.digits * 2;
        let extra = digits / WORD_BITS - 2 * self.zero_words();
        // Squaring the residual bit shift can introduce one more whole zero word.
        if extra != 0 {
            debug_assert_eq!(divisor.0[0], 0);
            divisor.0.remove(0);
        }
        Self { divisor, digits }
    }

    fn divide(&self, dividend: Cow<'_, Nat>) -> (Nat, Nat) {
        let zero_words = self.zero_words();
        let (quotient, remainder) =
            divide::div_rem::<true, true>(&dividend.0[zero_words..], &self.divisor.0);
        let remainder = remainder.into_nat();
        if zero_words == 0 {
            return (quotient.into_nat(), remainder);
        }
        let mut words = match dividend {
            Cow::Borrowed(value) => value.0[..zero_words].to_vec(),
            Cow::Owned(mut value) => {
                value.0.truncate(zero_words);
                value.0
            }
        };
        words.extend(remainder.0);
        while words.last() == Some(&0) {
            words.pop();
        }
        (quotient.into_nat(), Nat(words))
    }
}

fn split(value: Cow<'_, Nat>, mut places: &[Place], digits: &mut Vec<u8>) {
    if value.0.len() > LEAF_WORDS {
        while let Some((place, smaller)) = places.split_last() {
            let offset = place.zero_words();
            if let Some(high) = value.0.get(offset..)
                && high
                    .len()
                    .cmp(&place.divisor.0.len())
                    .then_with(|| high.iter().rev().cmp(place.divisor.0.iter().rev()))
                    != Ordering::Less
            {
                let (quotient, remainder) = place.divide(value);
                let next = digits.len() + place.digits;
                split(Cow::Owned(remainder), smaller, digits);
                digits.resize(next, 0);
                split(Cow::Owned(quotient), smaller, digits);
                return;
            }
            places = smaller;
        }
    }

    let mut value = value.into_owned();
    while value.0.len() > 1 {
        let mut chunk = divide_chunk(&mut value);
        for _ in 0..CHUNK_DIGITS / 2 {
            digits.extend_from_slice(&PAIRS[(chunk % 100) as usize]);
            chunk /= 100;
        }
        digits.push(chunk as u8);
    }
    let mut high = value.0.first().copied().unwrap_or(0);
    while high >= 100 {
        digits.extend_from_slice(&PAIRS[(high % 100) as usize]);
        high /= 100;
    }
    if high >= 10 {
        digits.extend_from_slice(&PAIRS[high as usize]);
    } else if high != 0 {
        digits.push(high as u8);
    }
}

const PAIRS: [[u8; 2]; 100] = {
    let mut pairs = [[0; 2]; 100];
    let mut value = 0;
    while value < pairs.len() {
        pairs[value] = [(value % 10) as u8, (value / 10) as u8];
        value += 1;
    }
    pairs
};

fn divide_chunk(value: &mut Nat) -> u64 {
    // The chunk base does not divide 2^128, so its scaled reciprocal is
    // floor((2^128 - 1) / CHUNK_BASE) = 2^64 + RECIPROCAL. The estimate is
    // the high 128 bits of the partial dividend times that reciprocal.
    // Rounding down the reciprocal underestimates the quotient by at most
    // one because the partial dividend is less than 2^128.
    const RECIPROCAL: u128 = u128::MAX / CHUNK_BASE as u128 - (1u128 << WORD_BITS);
    const BASE: u128 = CHUNK_BASE as u128;

    let mut remainder = 0u128;
    for word in value.0.iter_mut().rev() {
        let low = u128::from(*word);
        let carry = (low * RECIPROCAL) >> WORD_BITS;
        let estimate = remainder + ((remainder * RECIPROCAL + low + carry) >> WORD_BITS);
        let partial = (remainder << WORD_BITS) | low;
        remainder = partial - estimate * BASE;
        let correction = remainder >= BASE;
        *word = estimate as u64 + u64::from(correction);
        remainder -= u128::from(correction) * BASE;
    }
    while value.0.last() == Some(&0) {
        value.0.pop();
    }
    remainder as u64
}

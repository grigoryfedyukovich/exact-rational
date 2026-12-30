use super::{BigUint, Integer, Sign, View};
use crate::{Nat, ParseBigIntError};
use alloc::borrow::Cow;
use alloc::{format, string::String, string::ToString, vec, vec::Vec};
use core::str::{self, FromStr};

mod decimal;

impl BigUint {
    /// Reads an unsigned magnitude from big-endian bytes.
    pub fn from_bytes_be(bytes: &[u8]) -> Self {
        let bytes = significant_digits(bytes);
        let words = bytes
            .rchunks(8)
            .map(|chunk| {
                let mut word = [0; 8];
                word[8 - chunk.len()..].copy_from_slice(chunk);
                u64::from_be_bytes(word)
            })
            .collect();
        Self::from_words_le(words)
    }

    /// Reads an unsigned magnitude from little-endian bytes.
    pub fn from_bytes_le(bytes: &[u8]) -> Self {
        let bytes = significant_digits_le(bytes);
        let words = bytes
            .chunks(8)
            .map(|chunk| {
                let mut word = [0; 8];
                word[..chunk.len()].copy_from_slice(chunk);
                u64::from_le_bytes(word)
            })
            .collect();
        Self::from_words_le(words)
    }

    /// Returns the unsigned magnitude in big-endian bytes.
    pub fn to_bytes_be(&self) -> Vec<u8> {
        let mut bytes = self.to_bytes_le();
        bytes.reverse();
        bytes
    }

    /// Returns the unsigned magnitude in little-endian bytes.
    pub fn to_bytes_le(&self) -> Vec<u8> {
        self.with_words_le(|words| {
            let Some((high, rest)) = words.split_last() else {
                return vec![0];
            };

            let high_len = (u64::BITS - high.leading_zeros()).div_ceil(8) as usize;
            let mut bytes = Vec::with_capacity(rest.len() * 8 + high_len);
            for word in rest {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
            bytes.extend_from_slice(&high.to_le_bytes()[..high_len]);
            bytes
        })
    }

    /// Reads ASCII text in radix 2 through 36.
    pub fn parse_bytes(buf: &[u8], radix: u32) -> Option<Self> {
        Self::from_str_radix(str::from_utf8(buf).ok()?, radix).ok()
    }

    /// Reads text in radix 2 through 36 with an optional leading plus sign.
    /// An underscore may follow the first digit.
    pub fn from_str_radix(input: &str, radix: u32) -> Result<Self, ParseBigIntError> {
        assert!((2..=36).contains(&radix), "radix must be in 2..=36");
        if input.len() <= 39
            && let Ok(value) = u128::from_str_radix(input, radix)
        {
            return Ok(Self::from(value));
        }
        let input = input.strip_prefix('+').unwrap_or(input);
        if input.is_empty() {
            return Err(ParseBigIntError::empty());
        }
        if input.starts_with('_') {
            return Err(ParseBigIntError::invalid());
        }

        let mut digits = Vec::with_capacity(input.len());
        for byte in input.bytes() {
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'z' => byte - b'a' + 10,
                b'A'..=b'Z' => byte - b'A' + 10,
                b'_' => continue,
                _ => return Err(ParseBigIntError::invalid()),
            };
            if u32::from(digit) >= radix {
                return Err(ParseBigIntError::invalid());
            }
            digits.push(digit);
        }
        Ok(parse_big_endian(&digits, radix))
    }

    /// Reads big-endian digit values in radix 2 through 256.
    pub fn from_radix_be(digits: &[u8], radix: u32) -> Option<Self> {
        validate_digits(digits, radix).then(|| parse_big_endian(digits, radix))
    }

    /// Reads little-endian digit values in radix 2 through 256.
    pub fn from_radix_le(digits: &[u8], radix: u32) -> Option<Self> {
        if !validate_digits(digits, radix) {
            return None;
        }
        if radix == 256 {
            return Some(Self::from_bytes_le(digits));
        }
        let digits = significant_digits_le(digits);
        if radix.is_power_of_two() {
            return Some(pack_binary_digits(digits.iter().copied(), radix.ilog2()));
        }

        let big_endian: Vec<_> = digits.iter().rev().copied().collect();
        Some(parse_big_endian(&big_endian, radix))
    }

    /// Returns big-endian digit values in radix 2 through 256.
    pub fn to_radix_be(&self, radix: u32) -> Vec<u8> {
        let mut digits = self.to_radix_le(radix);
        digits.reverse();
        digits
    }

    /// Returns little-endian digit values in radix 2 through 256.
    pub fn to_radix_le(&self, radix: u32) -> Vec<u8> {
        assert!((2..=256).contains(&radix), "radix must be in 2..=256");
        if radix == 256 {
            return self.to_bytes_le();
        }
        if self.is_zero() {
            return vec![0];
        }
        if radix.is_power_of_two() {
            return self.with_words_le(|words| unpack_binary_digits(words, radix.ilog2()));
        }

        if radix == 10 {
            return decimal::digits(self.as_nat());
        }
        unpack_radix_digits(self.as_nat(), u64::from(radix))
    }

    /// Formats in radix 2 through 36 with lowercase digits.
    pub fn to_str_radix(&self, radix: u32) -> String {
        format_radix(self, radix, false)
    }
}

impl FromStr for BigUint {
    type Err = ParseBigIntError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::from_str_radix(input, 10)
    }
}

impl Integer {
    /// Reads a sign and a big-endian unsigned magnitude.
    pub fn from_bytes_be(sign: Sign, bytes: &[u8]) -> Self {
        Self::from_biguint(sign, BigUint::from_bytes_be(bytes))
    }

    /// Reads a sign and a little-endian unsigned magnitude.
    pub fn from_bytes_le(sign: Sign, bytes: &[u8]) -> Self {
        Self::from_biguint(sign, BigUint::from_bytes_le(bytes))
    }

    /// Returns the sign and a big-endian unsigned magnitude.
    pub fn to_bytes_be(&self) -> (Sign, Vec<u8>) {
        (self.sign(), self.magnitude().to_bytes_be())
    }

    /// Returns the sign and a little-endian unsigned magnitude.
    pub fn to_bytes_le(&self) -> (Sign, Vec<u8>) {
        (self.sign(), self.magnitude().to_bytes_le())
    }

    /// Reads a big-endian two's-complement representation.
    pub fn from_signed_bytes_be(bytes: &[u8]) -> Self {
        if bytes.first().is_some_and(|&byte| byte & 0x80 != 0) {
            let mut magnitude = bytes.to_vec();
            complement_bytes(magnitude.iter_mut().rev());
            return Self::from_bytes_be(Sign::Minus, &magnitude);
        }
        Self::from_bytes_be(Sign::Plus, bytes)
    }

    /// Reads a little-endian two's-complement representation.
    pub fn from_signed_bytes_le(bytes: &[u8]) -> Self {
        if bytes.last().is_some_and(|&byte| byte & 0x80 != 0) {
            let mut magnitude = bytes.to_vec();
            complement_bytes(&mut magnitude);
            return Self::from_bytes_le(Sign::Minus, &magnitude);
        }
        Self::from_bytes_le(Sign::Plus, bytes)
    }

    /// Returns a minimal big-endian two's-complement representation.
    pub fn to_signed_bytes_be(&self) -> Vec<u8> {
        let mut bytes = self.to_signed_bytes_le();
        bytes.reverse();
        bytes
    }

    /// Returns a minimal little-endian two's-complement representation.
    pub fn to_signed_bytes_le(&self) -> Vec<u8> {
        let mut bytes = self.magnitude().to_bytes_le();
        if self.is_negative() {
            complement_bytes(&mut bytes);
            if bytes.last().is_some_and(|&byte| byte & 0x80 == 0) {
                bytes.push(0xff);
            }
        } else if bytes.last().is_some_and(|&byte| byte & 0x80 != 0) {
            bytes.push(0);
        }
        bytes
    }

    /// Reads ASCII text in radix 2 through 36.
    pub fn parse_bytes(buf: &[u8], radix: u32) -> Option<Self> {
        Self::from_str_radix(str::from_utf8(buf).ok()?, radix).ok()
    }

    /// Reads text in radix 2 through 36 with an optional leading sign.
    pub fn from_str_radix(input: &str, radix: u32) -> Result<Self, ParseBigIntError> {
        let (sign, magnitude) = match input.strip_prefix('-') {
            Some(tail) if !tail.starts_with('+') => (Sign::Minus, tail),
            _ => (Sign::Plus, input),
        };
        BigUint::from_str_radix(magnitude, radix).map(|value| Self::from_biguint(sign, value))
    }

    /// Reads a sign and big-endian digit values in radix 2 through 256.
    pub fn from_radix_be(sign: Sign, digits: &[u8], radix: u32) -> Option<Self> {
        BigUint::from_radix_be(digits, radix).map(|value| Self::from_biguint(sign, value))
    }

    /// Reads a sign and little-endian digit values in radix 2 through 256.
    pub fn from_radix_le(sign: Sign, digits: &[u8], radix: u32) -> Option<Self> {
        BigUint::from_radix_le(digits, radix).map(|value| Self::from_biguint(sign, value))
    }

    /// Returns the sign and big-endian digit values in radix 2 through 256.
    pub fn to_radix_be(&self, radix: u32) -> (Sign, Vec<u8>) {
        (self.sign(), self.magnitude().to_radix_be(radix))
    }

    /// Returns the sign and little-endian digit values in radix 2 through 256.
    pub fn to_radix_le(&self, radix: u32) -> (Sign, Vec<u8>) {
        (self.sign(), self.magnitude().to_radix_le(radix))
    }

    /// Formats in radix 2 through 36 with lowercase digits.
    pub fn to_str_radix(&self, radix: u32) -> String {
        format_radix(self.magnitude(), radix, self.is_negative())
    }
}

pub(crate) fn decimal_string(n: &Nat) -> String {
    format_decimal(n, false)
}

fn format_decimal(n: &Nat, negative: bool) -> String {
    let mut digits = decimal::digits(Cow::Borrowed(n));
    for digit in &mut digits {
        *digit += b'0';
    }
    if negative {
        digits.push(b'-');
    }
    digits.reverse();
    String::from_utf8(digits).expect("ASCII decimal digits")
}

fn format_radix(magnitude: &BigUint, radix: u32, negative: bool) -> String {
    assert!((2..=36).contains(&radix), "radix must be in 2..=36");
    if radix == 10 {
        return match magnitude.view() {
            View::Small(value) if negative => format!("-{value}"),
            View::Small(value) => value.to_string(),
            View::Large(value) => format_decimal(value, negative),
        };
    }
    let mut digits = magnitude.to_radix_le(radix);
    let alphabet = b"0123456789abcdefghijklmnopqrstuvwxyz";
    for digit in &mut digits {
        *digit = alphabet[usize::from(*digit)];
    }
    if negative {
        digits.push(b'-');
    }
    digits.reverse();
    String::from_utf8(digits).expect("ASCII digit alphabet")
}

fn complement_bytes<'a>(bytes: impl IntoIterator<Item = &'a mut u8>) {
    let mut carry = true;
    for byte in bytes {
        (*byte, carry) = (!*byte).overflowing_add(u8::from(carry));
    }
}

fn validate_digits(digits: &[u8], radix: u32) -> bool {
    assert!((2..=256).contains(&radix), "radix must be in 2..=256");
    radix == 256 || digits.iter().all(|&digit| u32::from(digit) < radix)
}

fn pack_binary_digits(digits: impl ExactSizeIterator<Item = u8>, bits: u32) -> BigUint {
    let word_capacity = digits.len().div_ceil(u64::BITS as usize) * bits as usize;
    let mut words = Vec::with_capacity(word_capacity);
    let mut buffer = 0u128;
    let mut filled = 0;
    for digit in digits {
        buffer |= u128::from(digit) << filled;
        filled += bits;
        if filled >= u64::BITS {
            words.push(buffer as u64);
            buffer >>= u64::BITS;
            filled -= u64::BITS;
        }
    }
    if filled > 0 {
        words.push(buffer as u64);
    }
    BigUint::from_words_le(words)
}

fn unpack_binary_digits(words: &[u64], bits: u32) -> Vec<u8> {
    let mut digits = Vec::with_capacity((words.len() * u64::BITS as usize).div_ceil(bits as usize));
    let mut buffer = 0u128;
    let mut filled = 0;
    let mask = (1u128 << bits) - 1;
    for &word in words {
        buffer |= u128::from(word) << filled;
        filled += u64::BITS;
        while filled >= bits {
            digits.push((buffer & mask) as u8);
            buffer >>= bits;
            filled -= bits;
        }
    }
    if filled > 0 {
        digits.push(buffer as u8);
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
    digits
}

// An entire chunk can be multiplied or divided using one word operation.
fn chunk_parameters(radix: u64) -> (u64, usize) {
    let mut base = radix;
    let mut width = 1;
    while let Some(next) = base.checked_mul(radix) {
        base = next;
        width += 1;
    }
    (base, width)
}

fn significant_digits(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|&digit| digit != 0)
        .unwrap_or(digits.len());
    &digits[start..]
}

fn significant_digits_le(digits: &[u8]) -> &[u8] {
    let end = digits
        .iter()
        .rposition(|&digit| digit != 0)
        .map_or(0, |index| index + 1);
    &digits[..end]
}

fn parse_big_endian(digits: &[u8], radix: u32) -> BigUint {
    if radix == 256 {
        return BigUint::from_bytes_be(digits);
    }
    let digits = significant_digits(digits);
    if radix.is_power_of_two() {
        return pack_binary_digits(digits.iter().rev().copied(), radix.ilog2());
    }
    BigUint::from_nat(pack_radix_digits(digits, u64::from(radix)))
}

fn pack_radix_digits(digits: &[u8], radix: u64) -> Nat {
    let (base, width) = chunk_parameters(radix);
    let read = |digits: &[u8]| {
        digits
            .iter()
            .fold(0, |word, &digit| word * radix + u64::from(digit))
    };
    let first_width = digits.len() % width;
    let (first, rest) = digits.split_at(first_width);

    if rest.len() / width <= 32 {
        let mut value = Nat::from_u128(u128::from(read(first)));
        for chunk in rest.chunks_exact(width) {
            value.mul_add_word(base, read(chunk));
        }
        return value;
    }

    // Group the input into word-sized coefficients, then combine subtrees
    // using cached powers of the chunk base.
    let chunks: Vec<_> = core::iter::once(read(first))
        .chain(rest.chunks_exact(width).map(read))
        .collect();
    let mut place_values = vec![Nat::from_u128(u128::from(base))];
    let levels = chunks.len().next_power_of_two().ilog2() as usize;
    for level in 1..levels {
        let previous = &place_values[level - 1];
        place_values.push(previous.mul(previous));
    }
    combine_chunks(&chunks, base, &place_values)
}

fn combine_chunks(chunks: &[u64], base: u64, place_values: &[Nat]) -> Nat {
    if chunks.len() <= 8 {
        let mut value = Nat::from_u128(0);
        for &chunk in chunks {
            value.mul_add_word(base, chunk);
        }
        return value;
    }

    let lower_len = chunks.len().next_power_of_two() / 2;
    let (upper, lower) = chunks.split_at(chunks.len() - lower_len);
    let place = &place_values[lower_len.ilog2() as usize];
    let upper = combine_chunks(upper, base, place_values);
    let lower = combine_chunks(lower, base, place_values);
    upper.mul(place).add(&lower)
}

fn unpack_radix_digits(value: Cow<'_, Nat>, radix: u64) -> Vec<u8> {
    let (base, width) = chunk_parameters(radix);
    let bits = value.bits();
    let mut digits = Vec::with_capacity(bits.div_ceil(radix.ilog2() as usize));
    let mut places = Vec::new();
    if value.0.len() > 32 {
        places.push((Nat::from_u128(u128::from(base)), width));
        while let Some((divisor, digits)) = places.last() {
            if divisor.bits() > bits / 2 + 1 {
                break;
            }
            places.push((divisor.mul(divisor), digits * 2));
        }
    }

    split_digits(value, radix, base, width, &places, &mut digits);
    digits
}

fn split_digits(
    value: Cow<'_, Nat>,
    radix: u64,
    base: u64,
    width: usize,
    mut places: &[(Nat, usize)],
    digits: &mut Vec<u8>,
) {
    if value.0.len() > 16 {
        while let Some(((divisor, count), smaller)) = places.split_last() {
            if value.as_ref() >= divisor {
                let (quotient, remainder) = value.div_rem(divisor);
                let split = digits.len() + count;
                split_digits(Cow::Owned(remainder), radix, base, width, smaller, digits);
                digits.resize(split, 0);
                split_digits(Cow::Owned(quotient), radix, base, width, smaller, digits);
                return;
            }
            places = smaller;
        }
    }

    let mut value = value.into_owned();
    while value.0.len() > 1 {
        let mut chunk = value.div_word_in_place(base);
        for _ in 0..width {
            digits.push((chunk % radix) as u8);
            chunk /= radix;
        }
    }
    let mut high = value.0.first().copied().unwrap_or(0);
    while high > 0 {
        digits.push((high % radix) as u8);
        high /= radix;
    }
}

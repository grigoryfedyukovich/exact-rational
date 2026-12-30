use super::{BigUint, Integer, OutOfRange, ops::TryFromBigIntError};
use alloc::vec::Vec;
use core::{fmt, ops};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Sign {
    Minus,
    NoSign,
    Plus,
}
impl ops::Neg for Sign {
    type Output = Self;
    fn neg(self) -> Self {
        match self {
            Self::Minus => Self::Plus,
            Self::Plus => Self::Minus,
            Self::NoSign => self,
        }
    }
}
impl ops::Mul for Sign {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        match self {
            Self::Minus => -rhs,
            Self::Plus => rhs,
            Self::NoSign => self,
        }
    }
}
pub type U64Digits<'a> = core::iter::Copied<core::slice::Iter<'a, u64>>;
#[derive(Clone, Debug)]
pub struct U32Digits<'a> {
    words: &'a [u64],
    range: core::ops::Range<usize>,
}
impl U32Digits<'_> {
    fn digit(&self, i: usize) -> u32 {
        (self.words[i / 2] >> (32 * (i % 2))) as u32
    }
}
impl Iterator for U32Digits<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        self.range.next().map(|i| self.digit(i))
    }
    fn nth(&mut self, n: usize) -> Option<u32> {
        self.range.nth(n).map(|i| self.digit(i))
    }
    fn count(self) -> usize {
        self.range.len()
    }
    fn last(mut self) -> Option<u32> {
        self.next_back()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.range.size_hint()
    }
}
impl DoubleEndedIterator for U32Digits<'_> {
    fn nth_back(&mut self, n: usize) -> Option<u32> {
        self.range.nth_back(n).map(|i| self.digit(i))
    }
    fn next_back(&mut self) -> Option<u32> {
        self.range.next_back().map(|i| self.digit(i))
    }
}
impl ExactSizeIterator for U32Digits<'_> {}
impl core::iter::FusedIterator for U32Digits<'_> {}
impl BigUint {
    pub fn new(digits: Vec<u32>) -> Self {
        Self::from_slice(&digits)
    }
    pub fn from_slice(digits: &[u32]) -> Self {
        Self::from_words_le(
            digits
                .chunks(2)
                .map(|p| u64::from(p[0]) | (u64::from(p.get(1).copied().unwrap_or(0)) << 32))
                .collect(),
        )
    }
    pub fn assign_from_slice(&mut self, digits: &[u32]) {
        *self = Self::from_slice(digits);
    }
    pub fn iter_u64_digits(&self) -> U64Digits<'_> {
        self.words().iter().copied()
    }
    pub fn iter_u32_digits(&self) -> U32Digits<'_> {
        U32Digits {
            words: self.words(),
            range: 0..self.bits().div_ceil(32) as usize,
        }
    }
    pub fn to_u64_digits(&self) -> Vec<u64> {
        self.words().to_vec()
    }
    pub fn to_u32_digits(&self) -> Vec<u32> {
        self.iter_u32_digits().collect()
    }
    pub fn checked_add(&self, rhs: &Self) -> Option<Self> {
        Some(self.add(rhs))
    }
    pub fn checked_mul(&self, rhs: &Self) -> Option<Self> {
        Some(self.mul(rhs))
    }
}
impl Integer {
    pub const fn new_const(n: i32) -> Self {
        Self::from_u128_parts(n < 0, n.unsigned_abs() as u128)
    }
    pub fn new(sign: Sign, digits: Vec<u32>) -> Self {
        Self::from_slice(sign, &digits)
    }
    pub fn from_slice(sign: Sign, digits: &[u32]) -> Self {
        Self::from_biguint(sign, BigUint::from_slice(digits))
    }
    pub fn assign_from_slice(&mut self, sign: Sign, digits: &[u32]) {
        *self = Self::from_slice(sign, digits);
    }
    pub fn sign(&self) -> Sign {
        if self.negative {
            Sign::Minus
        } else if self.is_zero() {
            Sign::NoSign
        } else {
            Sign::Plus
        }
    }
    pub fn from_biguint(sign: Sign, mag: BigUint) -> Self {
        if sign == Sign::NoSign || mag.is_zero() {
            Self::ZERO
        } else {
            Self {
                negative: sign == Sign::Minus,
                mag,
            }
        }
    }
    pub fn into_parts(self) -> (Sign, BigUint) {
        (self.sign(), self.mag)
    }
    pub fn into_biguint(self) -> Option<BigUint> {
        (!self.negative).then_some(self.mag)
    }
    pub fn to_biguint(&self) -> Option<BigUint> {
        (!self.negative).then(|| self.mag.clone())
    }
    pub fn iter_u64_digits(&self) -> U64Digits<'_> {
        self.mag.iter_u64_digits()
    }
    pub fn iter_u32_digits(&self) -> U32Digits<'_> {
        self.mag.iter_u32_digits()
    }
    pub fn to_u64_digits(&self) -> (Sign, Vec<u64>) {
        (self.sign(), self.mag.to_u64_digits())
    }
    pub fn to_u32_digits(&self) -> (Sign, Vec<u32>) {
        (self.sign(), self.mag.to_u32_digits())
    }
    pub fn checked_add(&self, rhs: &Self) -> Option<Self> {
        Some(self.add(rhs))
    }
    pub fn checked_sub(&self, rhs: &Self) -> Option<Self> {
        Some(self.sub(rhs))
    }
    pub fn checked_mul(&self, rhs: &Self) -> Option<Self> {
        Some(self.mul(rhs))
    }
    pub fn set_bit(&mut self, bit: u64, value: bool) {
        if self.bit(bit) == value {
            return;
        }
        if !self.negative {
            self.mag.set_bit(bit, value);
            return;
        }
        let power =
            Self::ONE.shl_bits(usize::try_from(bit).expect("bit index exceeds address space"));
        if value {
            *self += power;
        } else {
            *self -= power;
        }
    }
}
impl From<BigUint> for Integer {
    fn from(mag: BigUint) -> Self {
        Self {
            negative: false,
            mag,
        }
    }
}
impl TryFrom<Integer> for BigUint {
    type Error = TryFromBigIntError<Integer>;
    fn try_from(v: Integer) -> Result<Self, Self::Error> {
        if v.negative {
            Err(TryFromBigIntError::new(v))
        } else {
            Ok(v.mag)
        }
    }
}
impl TryFrom<&Integer> for BigUint {
    type Error = OutOfRange;
    fn try_from(v: &Integer) -> Result<Self, OutOfRange> {
        v.to_biguint().ok_or(OutOfRange)
    }
}
pub trait ToBigInt {
    fn to_bigint(&self) -> Option<Integer>;
}
pub trait ToBigUint {
    fn to_biguint(&self) -> Option<BigUint>;
}
impl ToBigInt for Integer {
    fn to_bigint(&self) -> Option<Integer> {
        Some(self.clone())
    }
}
impl ToBigInt for BigUint {
    fn to_bigint(&self) -> Option<Integer> {
        Some(Integer::from(self.clone()))
    }
}
impl ToBigUint for Integer {
    fn to_biguint(&self) -> Option<BigUint> {
        self.to_biguint()
    }
}
impl ToBigUint for BigUint {
    fn to_biguint(&self) -> Option<BigUint> {
        Some(self.clone())
    }
}
macro_rules! convert {($($t:ty),*)=>{$(
impl ToBigInt for $t {fn to_bigint(&self)->Option<Integer>{Some(Integer::from(*self))}}
impl ToBigUint for $t {fn to_biguint(&self)->Option<BigUint>{Integer::from(*self).into_biguint()}}
)*}}
convert!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
);
macro_rules! fmt_radix {
    ($tr:ident,$base:expr,$prefix:expr,$upper:expr) => {
        impl fmt::$tr for BigUint {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut s = self.to_str_radix($base);
                if $upper {
                    s.make_ascii_uppercase();
                }
                f.pad_integral(true, $prefix, &s)
            }
        }
        impl fmt::$tr for Integer {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut s = self.mag.to_str_radix($base);
                if $upper {
                    s.make_ascii_uppercase();
                }
                f.pad_integral(!self.negative, $prefix, &s)
            }
        }
    };
}
fmt_radix!(Binary, 2, "0b", false);
fmt_radix!(Octal, 8, "0o", false);
fmt_radix!(LowerHex, 16, "0x", false);
fmt_radix!(UpperHex, 16, "0x", true);

impl fmt::Debug for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Debug for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

macro_rules! float_conversions {
    ($t:ty, $from:ident) => {
        impl ToBigInt for $t {
            fn to_bigint(&self) -> Option<Integer> {
                Integer::$from(*self)
            }
        }
        impl ToBigUint for $t {
            fn to_biguint(&self) -> Option<BigUint> {
                BigUint::$from(*self)
            }
        }
    };
}
float_conversions!(f32, from_f32);
float_conversions!(f64, from_f64);

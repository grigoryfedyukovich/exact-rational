use super::{
    BigUint, Integer, Mag, OutOfRange, View,
    ops::{TryFromBigIntError, binary, commutative_ops, sum_ops},
};
use crate::{
    Nat, gcd,
    nat::divide::{self, Magnitude},
};
use alloc::borrow::Cow;
use alloc::vec::Vec;
use core::{cmp::Ordering, fmt, iter, ops};

impl BigUint {
    pub const ZERO: Self = Self::small(0);
    pub const ONE: Self = Self::small(1);
    pub const fn new_const(n: u32) -> Self {
        Self::small(n as u128)
    }
    pub(super) const fn small(n: u128) -> Self {
        Self(Mag::Small([n as u64, (n >> 64) as u64]))
    }
    pub(super) fn view(&self) -> View<'_> {
        match &self.0 {
            Mag::Small([lo, hi]) => View::Small(*lo as u128 | (*hi as u128) << 64),
            Mag::Large(n) => View::Large(n),
        }
    }
    pub(super) fn from_nat(n: Nat) -> Self {
        match n.to_u128() {
            Some(v) => Self::small(v),
            None => Self(Mag::Large(n)),
        }
    }
    pub(super) fn as_nat(&self) -> Cow<'_, Nat> {
        match self.view() {
            View::Small(n) => Cow::Owned(Nat::from_u128(n)),
            View::Large(n) => Cow::Borrowed(n),
        }
    }
    pub(super) fn into_nat(self) -> Nat {
        match self.0 {
            Mag::Small([lo, hi]) => Nat::from_u128(lo as u128 | (hi as u128) << 64),
            Mag::Large(n) => n,
        }
    }
    pub fn from_words_le(mut words: Vec<u64>) -> Self {
        while words.last() == Some(&0) {
            words.pop();
        }
        Self::from_nat(Nat(words))
    }
    pub(crate) fn words(&self) -> &[u64] {
        match &self.0 {
            Mag::Small([0, 0]) => &[],
            Mag::Small(pair @ [_, 0]) => &pair[..1],
            Mag::Small(pair) => pair,
            Mag::Large(n) => &n.0,
        }
    }
    pub fn with_words_le<T>(&self, f: impl FnOnce(&[u64]) -> T) -> T {
        f(self.words())
    }
    pub fn into_words_le(self) -> Vec<u64> {
        self.into_nat().0
    }
    pub const fn is_inline(&self) -> bool {
        matches!(self.0, Mag::Small(_))
    }
    pub const fn is_zero(&self) -> bool {
        matches!(self.0, Mag::Small([0, 0]))
    }
    pub const fn is_one(&self) -> bool {
        matches!(self.0, Mag::Small([1, 0]))
    }
    pub fn is_even(&self) -> bool {
        !self.bit(0)
    }
    pub fn is_odd(&self) -> bool {
        self.bit(0)
    }
    pub fn bits(&self) -> u64 {
        let words = self.words();
        words
            .last()
            .map_or(0, |x| words.len() as u64 * 64 - x.leading_zeros() as u64)
    }
    pub fn bit(&self, index: u64) -> bool {
        usize::try_from(index / 64)
            .ok()
            .and_then(|i| self.words().get(i))
            .is_some_and(|x| x & (1 << (index % 64)) != 0)
    }
    pub fn set_bit(&mut self, index: u64, value: bool) {
        if self.bit(index) == value {
            return;
        }
        let i = usize::try_from(index / 64).expect("bit index exceeds address space");
        let mut words = core::mem::take(self).into_words_le();
        if i >= words.len() {
            words.resize(i + 1, 0);
        }
        words[i] ^= 1 << (index % 64);
        *self = Self::from_words_le(words);
    }
    pub fn trailing_zeros(&self) -> Option<u64> {
        self.words()
            .iter()
            .enumerate()
            .find(|(_, x)| **x != 0)
            .map(|(i, w)| i as u64 * 64 + w.trailing_zeros() as u64)
    }
    pub fn count_ones(&self) -> u64 {
        self.words().iter().map(|x| u64::from(x.count_ones())).sum()
    }
    pub fn to_u128(&self) -> Option<u128> {
        match self.view() {
            View::Small(n) => Some(n),
            _ => None,
        }
    }
    pub fn add<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Add<R, Output = Self>,
    {
        self + rhs
    }

    #[inline]
    fn sum(&self, rhs: &Self, subtract: bool) -> Self {
        if subtract {
            self.checked_sub(rhs)
                .expect("unsigned subtraction would be negative")
        } else {
            Integer::sum_parts(self, false, rhs, false).mag
        }
    }
    pub(super) fn sum_assign(&mut self, rhs: &Self, subtract: bool) {
        if subtract && *self < *rhs {
            panic!("unsigned subtraction would be negative");
        }
        let Mag::Large(n) = &mut self.0 else {
            *self = self.sum(rhs, subtract);
            return;
        };
        if subtract {
            n.sub_assign_words(rhs.words());
            if let Some(value) = n.to_u128() {
                *self = Self::small(value);
            }
        } else {
            n.add_assign_words(rhs.words());
        }
    }
    pub fn checked_sub(&self, rhs: &Self) -> Option<Self> {
        let result = Integer::sum_parts(self, false, rhs, true);
        (!result.negative).then_some(result.mag)
    }
    pub fn sub<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Sub<R, Output = Self>,
    {
        self - rhs
    }

    pub fn mul<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Mul<R, Output = Self>,
    {
        self * rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        Integer::product_parts(self, rhs, false).mag
    }
    pub(super) fn mul_assign_ref(&mut self, rhs: &Self) {
        if let (Mag::Large(value), Some(multiplier)) = (&mut self.0, rhs.to_u64()) {
            match multiplier {
                0 => *self = Self::ZERO,
                1 => (),
                _ if value.0.len() == value.0.capacity()
                    && u128::from(*value.0.last().unwrap()) * u128::from(multiplier)
                        > u128::from(u64::MAX) =>
                {
                    // A carry is guaranteed, so produce it in a single result allocation.
                    *value = value.mul_word(multiplier);
                }
                _ => value.mul_add_word(multiplier, 0),
            }
        } else {
            *self = self.mul_ref(rhs);
        }
    }
    #[inline]
    fn from_division(magnitude: Magnitude) -> Self {
        match magnitude {
            Magnitude::Inline(n) => Self::small(n),
            Magnitude::Wide(n) => {
                debug_assert!(n.0.len() > 2);
                Self(Mag::Large(n))
            }
        }
    }
    pub fn checked_div_rem(&self, rhs: &Self) -> Option<(Self, Self)> {
        if rhs.is_zero() {
            return None;
        }
        if let Some(x) = self.to_u128() {
            return Some(match rhs.to_u128() {
                Some(y) => (Self::small(x / y), Self::small(x % y)),
                None => (Self::ZERO, self.clone()),
            });
        }
        if rhs.is_one() {
            return Some((self.clone(), Self::ZERO));
        }
        let (q, r) = divide::div_rem::<true, true>(self.words(), rhs.words());
        Some((Self::from_division(q), Self::from_division(r)))
    }
    pub(crate) fn div_exact(&self, rhs: &Self) -> Self {
        self.checked_exact_quotient(rhs)
            .expect("inexact natural division")
    }
    pub fn div_rem(&self, rhs: &Self) -> (Self, Self) {
        self.checked_div_rem(rhs)
            .expect("unsigned division by zero")
    }
    pub fn checked_div(&self, rhs: &Self) -> Option<Self> {
        if rhs.is_zero() {
            return None;
        }
        if let Some(x) = self.to_u128() {
            return Some(rhs.to_u128().map_or(Self::ZERO, |d| Self::small(x / d)));
        }
        let (q, _) = divide::div_rem::<true, false>(self.words(), rhs.words());
        Some(Self::from_division(q))
    }
    // A one-word divisor can only shrink the quotient. The canonical
    // wide input already owns every word of storage the result may need.
    #[inline]
    pub(super) fn try_div_assign_word(&mut self, rhs: &Self) -> bool {
        let Mag::Large(n) = &mut self.0 else {
            return false;
        };
        let &[divisor] = rhs.words() else {
            return false;
        };
        if divisor.is_power_of_two() {
            self.shr_assign_bits(divisor.trailing_zeros() as usize);
        } else {
            n.div_word_in_place(divisor);
            if let Some(value) = n.to_u128() {
                *self = Self::small(value);
            }
        }
        true
    }

    #[inline]
    fn div_ref(&self, rhs: &Self) -> Self {
        self.checked_div(rhs).expect("unsigned division by zero")
    }

    #[inline]
    fn div_owned(mut self, rhs: &Self) -> Self {
        if self.try_div_assign_word(rhs) {
            self
        } else {
            self.div_ref(rhs)
        }
    }

    fn div_assign_ref(&mut self, rhs: &Self) {
        if !self.try_div_assign_word(rhs) {
            *self = self.div_ref(rhs);
        }
    }

    pub fn checked_rem(&self, rhs: &Self) -> Option<Self> {
        if let Some(d) = rhs.to_u64() {
            if d == 0 {
                return None;
            }
            return Some(match self.view() {
                View::Small(n) => Self::small(n % d as u128),
                View::Large(n) => Self::from(n.rem_word(d)),
            });
        }
        if let Some(x) = self.to_u128() {
            return Some(
                rhs.to_u128()
                    .map_or_else(|| self.clone(), |d| Self::small(x % d)),
            );
        }
        let (_, r) = divide::div_rem::<false, true>(self.words(), rhs.words());
        Some(Self::from_division(r))
    }
    pub fn gcd(&self, rhs: &Self) -> Self {
        match (self.view(), rhs.view()) {
            (View::Small(a), View::Small(b)) => Self::small(gcd::double(a, b)),
            (View::Large(a), View::Small(b)) | (View::Small(b), View::Large(a))
                if b <= u64::MAX as u128 =>
            {
                if b == 0 {
                    return Self::from_nat(a.clone());
                }
                if b == 1 {
                    return Self::ONE;
                }
                Self::from(gcd::word(b as u64, a.rem_word(b as u64)))
            }
            _ => Self::from_nat(gcd::gcd(&self.as_nat(), &rhs.as_nat())),
        }
    }
    pub fn lcm(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::ZERO;
        }
        (self / self.gcd(rhs)) * rhs
    }
    pub fn shl_bits(&self, amount: usize) -> Self {
        Integer::shl_magnitude(self, false, amount).mag
    }
    pub fn shr_bits(&self, amount: usize) -> Self {
        Integer::shr_magnitude(self, false, amount).mag
    }
    pub fn pow(&self, exponent: u32) -> Self {
        Integer::from(self.clone()).pow(exponent).mag
    }
    fn combine(&self, rhs: &Self, op: impl Fn(u64, u64) -> u64) -> Self {
        let (a, b) = (self.words(), rhs.words());
        let n = a.len().max(b.len());
        let digit = |i| {
            op(
                a.get(i).copied().unwrap_or(0),
                b.get(i).copied().unwrap_or(0),
            )
        };
        if n <= 2 {
            return Self(Mag::Small([digit(0), digit(1)]));
        }
        let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
        let mut out = Vec::with_capacity(if op(u64::MAX, 0) == 0 { short.len() } else { n });
        out.extend(long.iter().zip(short).map(|(&x, &y)| op(x, y)));
        if op(u64::MAX, 0) != 0 {
            out.extend_from_slice(&long[short.len()..]);
        }
        Self::from_words_le(out)
    }

    fn combine_assign(&mut self, rhs: &Self, op: impl Fn(u64, u64) -> u64) {
        let Mag::Large(value) = &mut self.0 else {
            *self = self.combine(rhs, op);
            return;
        };
        let right = rhs.words();
        let retain_tail = op(u64::MAX, 0) != 0;
        if retain_tail && right.len() > value.0.capacity() {
            *self = self.combine(rhs, op);
            return;
        }
        let overlap = value.0.len().min(right.len());
        for (left, &right) in value.0.iter_mut().zip(right) {
            *left = op(*left, right);
        }
        if retain_tail {
            value.0.extend_from_slice(&right[overlap..]);
        } else {
            value.0.truncate(overlap);
        }
        value.normalize();
        if let Some(inline) = value.to_u128() {
            *self = Self::small(inline);
        }
    }
}
impl Ord for BigUint {
    fn cmp(&self, rhs: &Self) -> Ordering {
        match (self.view(), rhs.view()) {
            (View::Small(a), View::Small(b)) => a.cmp(&b),
            (View::Large(a), View::Large(b)) => a.cmp(b),
            (View::Large(_), _) => Ordering::Greater,
            _ => Ordering::Less,
        }
    }
}
impl PartialOrd for BigUint {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
impl Default for BigUint {
    fn default() -> Self {
        Self::ZERO
    }
}
impl fmt::Display for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(n) = self.to_u128() {
            return fmt::Display::fmt(&n, f);
        }
        f.pad_integral(true, "", &self.to_str_radix(10))
    }
}
macro_rules! unsigned_primitive {($($t:ty),*)=>{$(
impl From<$t> for BigUint{fn from(v:$t)->Self{Self::small(v as u128)}}
)*}}
unsigned_primitive!(u8, u16, u32, u64, u128, usize);
macro_rules! output {
    ($($t:ty => $name:ident),*) => {
        $(
            impl TryFrom<&BigUint> for $t {
                type Error = OutOfRange;
                fn try_from(v: &BigUint) -> Result<Self, Self::Error> {
                    <$t>::try_from(v.to_u128().ok_or(OutOfRange)?).map_err(|_| OutOfRange)
                }
            }
            impl TryFrom<BigUint> for $t {
                type Error = TryFromBigIntError<BigUint>;
                fn try_from(v: BigUint) -> Result<Self, Self::Error> {
                    Self::try_from(&v).map_err(|_| TryFromBigIntError::new(v))
                }
            }
            impl BigUint {
                pub fn $name(&self) -> Option<$t> {
                    <$t>::try_from(self).ok()
                }
            }
        )*
    };
}
output!(u8=>to_u8,u16=>to_u16,u32=>to_u32,u64=>to_u64,usize=>to_usize,i8=>to_i8,i16=>to_i16,i32=>to_i32,i64=>to_i64,i128=>to_i128,isize=>to_isize);
impl TryFrom<&BigUint> for u128 {
    type Error = OutOfRange;
    fn try_from(v: &BigUint) -> Result<Self, OutOfRange> {
        v.to_u128().ok_or(OutOfRange)
    }
}
impl TryFrom<BigUint> for u128 {
    type Error = TryFromBigIntError<BigUint>;
    fn try_from(v: BigUint) -> Result<Self, Self::Error> {
        Self::try_from(&v).map_err(|_| TryFromBigIntError::new(v))
    }
}
sum_ops!(BigUint, Add, add, AddAssign, add_assign, false);
sum_ops!(BigUint, Sub, sub, SubAssign, sub_assign, true);
commutative_ops!(
    BigUint,
    Mul,
    mul,
    MulAssign,
    mul_assign,
    BigUint::mul_ref,
    BigUint::mul_assign_ref
);
binary!(
    BigUint,
    Div,
    div,
    DivAssign,
    div_assign,
    BigUint::div_ref,
    BigUint::div_owned,
    BigUint::div_assign_ref
);
binary!(
    BigUint,
    Rem,
    rem,
    RemAssign,
    rem_assign,
    |x: &BigUint, y: &BigUint| x.checked_rem(y).expect("unsigned remainder by zero")
);
commutative_ops!(
    BigUint,
    BitAnd,
    bitand,
    BitAndAssign,
    bitand_assign,
    |x: &BigUint, y: &BigUint| x.combine(y, |a, b| a & b),
    |x: &mut BigUint, y: &BigUint| x.combine_assign(y, |a, b| a & b)
);
commutative_ops!(
    BigUint,
    BitOr,
    bitor,
    BitOrAssign,
    bitor_assign,
    |x: &BigUint, y: &BigUint| x.combine(y, |a, b| a | b),
    |x: &mut BigUint, y: &BigUint| x.combine_assign(y, |a, b| a | b)
);
commutative_ops!(
    BigUint,
    BitXor,
    bitxor,
    BitXorAssign,
    bitxor_assign,
    |x: &BigUint, y: &BigUint| x.combine(y, |a, b| a ^ b),
    |x: &mut BigUint, y: &BigUint| x.combine_assign(y, |a, b| a ^ b)
);
impl<T> iter::Sum<T> for BigUint
where
    BigUint: ops::Add<T, Output = BigUint>,
{
    fn sum<I: Iterator<Item = T>>(i: I) -> Self {
        i.fold(Self::ZERO, |a, b| a + b)
    }
}
impl<T> iter::Product<T> for BigUint
where
    BigUint: ops::Mul<T, Output = BigUint>,
{
    fn product<I: Iterator<Item = T>>(i: I) -> Self {
        i.fold(Self::ONE, |a, b| a * b)
    }
}

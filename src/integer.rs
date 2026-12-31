//! Canonical signed integers. All magnitudes of at most 128 bits live inline.
//! Larger magnitudes share the same arithmetic kernels as wide fractions.
use crate::{Nat, ParseBigIntError};
use alloc::borrow::Cow;
use alloc::{vec, vec::Vec};
use core::{cmp::Ordering, fmt, str::FromStr};

mod compatibility;
mod division;
mod exact_division;
mod modular;
mod primitives;
mod radix;
pub(crate) use radix::decimal_string;
mod roots;
mod signs;
#[cfg(feature = "num-compat")]
mod traits;
mod unsigned;
pub use signs::{Sign, ToBigInt, ToBigUint, U32Digits, U64Digits};
mod ops;
pub use ops::{OutOfRange, TryFromBigIntError};
mod bits;
mod rational;

/// An arbitrary-precision signed integer with a canonical zero.
///
/// The magnitude can grow beyond 128 bits and automatically returns to inline
/// storage after cancellation. Use checked division methods for fallible input.
/// `/` and `%` truncate toward zero and panic on a zero divisor.
///
/// ```
/// use exact_rational::Integer as Z;
/// let z = Z::from(-7);
/// let d = Z::from(3);
/// assert_eq!(z.checked_div_mod_floor(&d), Some((Z::from(-3), Z::from(2))));
/// assert_eq!(&z / &d, Z::from(-2));
/// assert_eq!((&Z::ONE << 140usize).bits(), 141);
/// ```
#[derive(Eq, PartialEq, Hash)]
pub struct Integer {
    negative: bool,
    mag: BigUint,
}

/// An unsigned integer. A signed integer owns one of these, so borrowing its
/// magnitude is constant time and does not allocate.
#[derive(Eq, PartialEq, Hash)]
pub struct BigUint(Mag);

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
enum Mag {
    Small([u64; 2]),
    Large(Nat),
}

// Use ordinary u128 arithmetic without imposing u128 alignment on the stored enum.
enum View<'a> {
    Small(u128),
    Large(&'a Nat),
}
use View::{Large, Small};

impl Clone for Integer {
    fn clone(&self) -> Self {
        Self {
            negative: self.negative,
            mag: self.mag.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.mag.clone_from(&source.mag);
        self.negative = source.negative;
    }
}

impl Clone for BigUint {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }

    fn clone_from(&mut self, source: &Self) {
        match (&mut self.0, &source.0) {
            (Mag::Large(target), Mag::Large(source)) => target.0.clone_from(&source.0),
            (target, source) => *target = source.clone(),
        }
    }
}

impl Integer {
    pub const ZERO: Self = Self::from_u128_parts(false, 0);
    pub const ONE: Self = Self::from_u128_parts(false, 1);
    pub const MINUS_ONE: Self = Self::from_u128_parts(true, 1);

    #[inline]
    const fn from_u128_parts(negative: bool, value: u128) -> Self {
        Self {
            negative: negative && value != 0,
            mag: BigUint::small(value),
        }
    }
    fn from_magnitude(negative: bool, value: Nat) -> Self {
        let mag = BigUint::from_nat(value);
        Self {
            negative: negative && !mag.is_zero(),
            mag,
        }
    }
    #[inline]
    fn large(negative: bool, value: Nat) -> Self {
        debug_assert!(value.0.len() > 2);
        Self {
            negative,
            mag: BigUint(Mag::Large(value)),
        }
    }
    #[inline]
    fn magnitude_u128(&self) -> Option<u128> {
        self.mag.to_u128()
    }
    fn as_nat(&self) -> Cow<'_, Nat> {
        self.mag.as_nat()
    }
    fn into_magnitude(self) -> Nat {
        self.mag.into_nat()
    }

    /// Return the unsigned magnitude by reference.
    pub const fn magnitude(&self) -> &BigUint {
        &self.mag
    }

    /// Accept a separate sign and little-endian words. High zero padding
    /// and negative zero are normalized on import.
    pub fn from_words_le(negative: bool, mut magnitude: Vec<u64>) -> Self {
        while magnitude.last() == Some(&0) {
            magnitude.pop();
        }
        Self::from_magnitude(negative, Nat(magnitude))
    }

    /// Visit the sign and canonical magnitude without heap allocation.
    /// Zero is nonnegative with no words.
    #[inline]
    pub fn with_words_le<T>(&self, f: impl FnOnce(bool, &[u64]) -> T) -> T {
        f(self.negative, self.mag.words())
    }

    /// Transfer the sign and canonical magnitude to the caller.
    pub fn into_words_le(self) -> (bool, Vec<u64>) {
        (self.is_negative(), self.into_magnitude().0)
    }

    #[inline]
    pub const fn is_inline(&self) -> bool {
        self.mag.is_inline()
    }
    #[inline]
    pub const fn is_negative(&self) -> bool {
        self.negative
    }
    #[inline]
    pub const fn is_positive(&self) -> bool {
        !self.is_negative() && !self.is_zero()
    }
    #[inline]
    pub const fn is_zero(&self) -> bool {
        self.mag.is_zero()
    }
    #[inline]
    pub const fn is_one(&self) -> bool {
        !self.negative && self.mag.is_one()
    }
    /// Returns this integer's sign as -1, 0 or 1, matching `num_traits::Signed`.
    /// Use [`Self::signum_i8`] for the primitive result.
    pub const fn signum(&self) -> Self {
        if self.is_negative() {
            Self::MINUS_ONE
        } else if self.is_zero() {
            Self::ZERO
        } else {
            Self::ONE
        }
    }
    /// Returns the sign as a primitive, including in builds without num traits.
    pub const fn signum_i8(&self) -> i8 {
        if self.is_negative() {
            -1
        } else if self.is_zero() {
            0
        } else {
            1
        }
    }
    pub fn abs(&self) -> Self {
        Self {
            negative: false,
            mag: self.mag.clone(),
        }
    }
    pub fn negated(&self) -> Self {
        -self.clone()
    }

    #[inline]
    pub fn to_u128(&self) -> Option<u128> {
        if self.is_negative() {
            None
        } else {
            self.magnitude_u128()
        }
    }
    #[inline]
    pub fn to_i128(&self) -> Option<i128> {
        let n = self.magnitude_u128()?;
        if self.is_negative() && n == 1u128 << 127 {
            return Some(i128::MIN);
        }
        let x = i128::try_from(n).ok()?;
        Some(if self.is_negative() { -x } else { x })
    }

    fn magnitude_cmp(&self, other: &Self) -> Ordering {
        self.mag.cmp(&other.mag)
    }

    #[inline]
    pub fn add<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Add<R, Output = Self>,
    {
        self + rhs
    }

    #[inline]
    pub fn sub<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Sub<R, Output = Self>,
    {
        self - rhs
    }

    #[inline]
    fn sum(&self, rhs: &Self, subtract: bool) -> Self {
        let a = self.is_negative();
        let b = rhs.is_negative() ^ subtract;
        Self::sum_parts(&self.mag, a, &rhs.mag, b)
    }
    #[inline]
    fn sum_parts(left: &BigUint, a: bool, right: &BigUint, b: bool) -> Self {
        match (&left.view(), &right.view()) {
            (Small(x), Small(y)) => {
                if a != b {
                    return if x >= y {
                        Self::from_u128_parts(a, x - y)
                    } else {
                        Self::from_u128_parts(b, y - x)
                    };
                }
                let (sum, carry) = x.overflowing_add(*y);
                if carry {
                    return Self::large(a, Nat(vec![sum as u64, (sum >> 64) as u64, 1]));
                }
                Self::from_u128_parts(a, sum)
            }
            (Large(x), Large(y)) => {
                if a == b {
                    Self::large(a, x.add(y))
                } else if x >= y {
                    Self::from_magnitude(a, x.sub(y))
                } else {
                    Self::from_magnitude(b, y.sub(x))
                }
            }
            (Large(x), Small(y)) => Self::mixed_sum(a, x, *y, a == b),
            (Small(x), Large(y)) => Self::mixed_sum(b, y, *x, a == b),
        }
    }

    // A wide receiver can keep its allocation when the result has its sign.
    fn sum_assign(&mut self, rhs: &Self, subtract: bool) {
        if self.is_inline() {
            *self = self.sum(rhs, subtract);
            return;
        }
        let add = self.negative == (rhs.negative ^ subtract);
        if !add && self.mag < rhs.mag {
            *self = self.sum(rhs, subtract);
            return;
        }
        self.mag.sum_assign(&rhs.mag, !add);
        self.negative &= !self.mag.is_zero();
    }

    // A large magnitude is strictly larger than any inline operand.
    // Copy only the result, then propagate the carry or borrow as needed.
    fn mixed_sum(neg: bool, x: &Nat, mut y: u128, add: bool) -> Self {
        let mut out = Vec::with_capacity(x.0.len() + usize::from(add));
        let mut carry = false;
        for (i, &word) in x.0.iter().enumerate() {
            if y == 0 && !carry {
                out.extend_from_slice(&x.0[i..]);
                break;
            }
            let (digit, c) = if add {
                word.carrying_add(y as u64, carry)
            } else {
                word.borrowing_sub(y as u64, carry)
            };
            out.push(digit);
            carry = c;
            y >>= 64;
        }
        if carry {
            debug_assert!(add);
            out.push(1);
        }
        Self::from_words_le(neg, out)
    }

    pub fn mul<'a, R>(&'a self, rhs: R) -> Self
    where
        &'a Self: core::ops::Mul<R, Output = Self>,
    {
        self * rhs
    }

    #[inline]
    fn mul_ref(&self, rhs: &Self) -> Self {
        let negative = self.is_negative() ^ rhs.is_negative();
        Self::product_parts(&self.mag, &rhs.mag, negative)
    }
    fn mul_assign_ref(&mut self, rhs: &Self) {
        let negative = self.negative ^ rhs.negative;
        self.mag.mul_assign_ref(&rhs.mag);
        self.negative = negative && !self.mag.is_zero();
    }
    fn product_parts(left: &BigUint, right: &BigUint, negative: bool) -> Self {
        let value = match (&left.view(), &right.view()) {
            (Small(x), Small(y)) => {
                if let Some(product) = x.checked_mul(*y) {
                    return Self::from_u128_parts(negative, product);
                }
                // A two-word by two-word product needs at most four words.
                // Form it directly without allocating either input.
                let (a, b) = (*x as u64, (*x >> 64) as u64);
                let (c, d) = (*y as u64, (*y >> 64) as u64);
                let lo = a as u128 * c as u128;
                let mid = b as u128 * c as u128 + (lo >> 64);
                let mid2 = a as u128 * d as u128 + mid as u64 as u128;
                let high = b as u128 * d as u128 + (mid >> 64) + (mid2 >> 64);
                let mut out = Vec::with_capacity(4);
                out.extend_from_slice(&[lo as u64, mid2 as u64, high as u64]);
                if high >> 64 != 0 {
                    out.push((high >> 64) as u64);
                }
                Nat(out)
            }
            (Large(n), Small(x)) | (Small(x), Large(n)) => {
                if *x == 0 {
                    return Self::ZERO;
                }
                if *x <= u64::MAX as u128 {
                    n.mul_word(*x as u64)
                } else {
                    n.mul(&Nat::from_u128(*x))
                }
            }
            (Large(a), Large(b)) => a.mul(b),
        };
        // Both nonzero and at least one large, or a checked product overflowed.
        Self::large(negative, value)
    }
}

impl Ord for Integer {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_negative(), other.is_negative()) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (true, true) => other.magnitude_cmp(self),
            (false, false) => self.magnitude_cmp(other),
        }
    }
}
impl PartialOrd for Integer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Default for Integer {
    fn default() -> Self {
        Self::ZERO
    }
}
impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.width().is_none() && !f.sign_plus() {
            if self.negative {
                f.write_str("-")?;
            }
            return fmt::Display::fmt(&self.mag, f);
        }
        f.pad_integral(!self.negative, "", &self.mag.to_str_radix(10))
    }
}
impl FromStr for Integer {
    type Err = ParseBigIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_str_radix(s, 10)
    }
}

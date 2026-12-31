#![forbid(unsafe_code)]
#![no_std]
//! Exact integers and canonical fractions in safe Rust. Small values fit inline,
//! and larger values use arbitrary-precision storage. Use these types to keep
//! symbolic calculations, geometry predicates, and unit conversions exact.
//!
//! ```
//! use exact_rational::Rational;
//! let third = Rational::new(1, 3).unwrap();
//! assert_eq!(third.sub_mul(&third, &third).to_string(), "2/9");
//! assert!(third.checked_div(&Rational::ZERO).is_none());
//! ```
use alloc::{boxed::Box, vec::Vec};

extern crate alloc;
mod gcd;
mod integer;
pub use integer::{
    BigUint, Integer, OutOfRange, Sign, ToBigInt, ToBigUint, TryFromBigIntError, U32Digits,
    U64Digits,
};
/// Signed arbitrary-precision integer under the conventional name.
pub type BigInt = Integer;
/// Failure to read an integer in a supported radix. Empty inputs and
/// invalid digits have different diagnostics, including after a sign.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseBigIntError {
    kind: BigIntErrorKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BigIntErrorKind {
    Empty,
    InvalidDigit,
}

impl ParseBigIntError {
    const fn empty() -> Self {
        Self {
            kind: BigIntErrorKind::Empty,
        }
    }
    const fn invalid() -> Self {
        Self {
            kind: BigIntErrorKind::InvalidDigit,
        }
    }

    const fn message(self) -> &'static str {
        match self.kind {
            BigIntErrorKind::Empty => "cannot parse integer from empty string",
            BigIntErrorKind::InvalidDigit => "invalid digit found in string",
        }
    }
}

impl fmt::Display for ParseBigIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for ParseBigIntError {
    fn description(&self) -> &str {
        self.message()
    }
}

impl From<ParseBigIntError> for ParseError {
    fn from(_: ParseBigIntError) -> Self {
        Self::InvalidInteger
    }
}
mod nat;
mod wide;
use core::{cmp::Ordering, fmt, num::NonZeroU64, str::FromStr};
use nat::Nat;
use wide::Wide;

/// Unique representation: positive denominator, relatively prime parts,
/// zero represented by 0/1, inline whenever the reduced parts fit.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Rational(Repr);

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
enum Repr {
    Inline(i64, NonZeroU64),
    Wide(Box<Wide>),
}

use Repr::Inline;
const UNIT: NonZeroU64 = NonZeroU64::MIN;

impl Rational {
    pub const ZERO: Self = Self(Inline(0, UNIT));
    pub const ONE: Self = Self(Inline(1, UNIT));
    pub const MINUS_ONE: Self = Self(Inline(-1, UNIT));

    /// Construct and normalize. A zero denominator returns None.
    pub fn new(n: i128, d: i128) -> Option<Self> {
        if d == 0 {
            return None;
        }
        Some(Self::reduce128(
            (n < 0) ^ (d < 0),
            n.unsigned_abs(),
            d.unsigned_abs(),
        ))
    }

    #[inline]
    pub fn is_inline(&self) -> bool {
        matches!(self.0, Inline(..))
    }
    #[inline]
    pub fn is_zero(&self) -> bool {
        matches!(self.0, Inline(0, _))
    }
    /// Return the reduced parts without allocating if they fit the inline form.
    #[inline]
    pub fn as_inline(&self) -> Option<(i64, u64)> {
        match self.0 {
            Inline(n, d) => Some((n, d.get())),
            _ => None,
        }
    }

    /// Import unsigned little-endian magnitudes, with a separate sign for the
    /// whole value. Redundant high zero words are accepted. Zero denominators
    /// return None. The result is reduced even for noncanonical inputs.
    pub fn from_words_le(
        negative: bool,
        numerator: Vec<u64>,
        denominator: Vec<u64>,
    ) -> Option<Self> {
        Self::from_magnitudes(
            negative,
            BigUint::from_words_le(numerator),
            BigUint::from_words_le(denominator),
        )
    }

    fn from_magnitudes(negative: bool, n: BigUint, d: BigUint) -> Option<Self> {
        if d.is_zero() {
            return None;
        }
        if n.is_zero() {
            return Some(Self::ZERO);
        }
        if d.is_one() {
            return Some(Self::pack(negative, n, d));
        }
        let g = n.gcd(&d);
        if g.is_one() {
            Some(Self::pack(negative, n, d))
        } else {
            Some(Self::pack(negative, n.div_exact(&g), d.div_exact(&g)))
        }
    }

    /// Supply the sign and reduced magnitudes to a consumer without decimal
    /// conversion or heap allocation. Zero has an empty numerator.
    pub fn with_words_le<T>(&self, f: impl FnOnce(bool, &[u64], &[u64]) -> T) -> T {
        match &self.0 {
            Inline(0, _) => f(false, &[], &[1]),
            Inline(n, d) => f(*n < 0, &[n.unsigned_abs()], &[d.get()]),
            Repr::Wide(x) => f(x.neg, x.n.words(), x.d.words()),
        }
    }

    #[inline]
    fn small(neg: bool, n: u64, d: u64) -> Self {
        debug_assert!(n <= (i64::MAX as u64) + neg as u64);
        let signed = if neg {
            (n as i64).wrapping_neg()
        } else {
            n as i64
        };
        Self(Inline(
            signed,
            NonZeroU64::new(d).expect("positive denominator"),
        ))
    }

    // Internal constructors accept only reduced fractions.
    #[inline]
    fn pack128(neg: bool, n: u128, d: u128) -> Self {
        if n <= (i64::MAX as u128) + neg as u128 && d <= u64::MAX as u128 {
            return Self::small(neg, n as u64, d as u64);
        }
        Self(Repr::Wide(Box::new(Wide {
            neg,
            n: BigUint::from(n),
            d: BigUint::from(d),
        })))
    }

    fn pack(neg: bool, n: BigUint, d: BigUint) -> Self {
        if n.is_zero() {
            return Self::ZERO;
        }
        if let (Some(x), Some(y)) = (n.to_u64(), d.to_u64())
            && x <= (i64::MAX as u64) + neg as u64
        {
            return Self::small(neg, x, y);
        }
        Self(Repr::Wide(Box::new(Wide { neg, n, d })))
    }

    #[inline]
    fn reduce128(neg: bool, n: u128, d: u128) -> Self {
        debug_assert_ne!(d, 0);
        if n == 0 {
            return Self::ZERO;
        }
        if d == 1 {
            return Self::pack128(neg, n, 1);
        }
        if (n | d) <= u64::MAX as u128 {
            let (a, b) = (n as u64, d as u64);
            let g = gcd::word(a, b);
            if g == 1 {
                return Self::pack128(neg, n, d);
            }
            return Self::pack128(neg, (a / g) as u128, (b / g) as u128);
        }
        let g = gcd::double(n, d);
        if g == 1 {
            Self::pack128(neg, n, d)
        } else {
            Self::pack128(neg, n / g, d / g)
        }
    }

    pub fn negated(&self) -> Self {
        match &self.0 {
            Inline(n, d) => Self::pack128(*n > 0, n.unsigned_abs() as u128, d.get() as u128),
            Repr::Wide(v) => Self::pack(!v.neg, v.n.clone(), v.d.clone()),
        }
    }
    #[inline]
    pub fn add(&self, rhs: &Self) -> Self {
        self.sum(rhs, false)
    }
    #[inline]
    pub fn sub(&self, rhs: &Self) -> Self {
        self.sum(rhs, true)
    }

    #[inline]
    fn sum(&self, rhs: &Self, subtract: bool) -> Self {
        if let (Inline(a, b), Inline(c, d)) = (&self.0, &rhs.0) {
            let (b, d) = (b.get(), d.get());
            if b == d {
                let n = *a as i128 + if subtract { -(*c as i128) } else { *c as i128 };
                return Self::reduce128(n < 0, n.unsigned_abs(), b as u128);
            }
            let common = gcd::word(b, d);
            let (bl, dr) = if common == 1 {
                (b, d)
            } else {
                (b / common, d / common)
            };
            // Each scaled magnitude is < 2^127. Their unsigned sum fits u128.
            let x = (a.unsigned_abs() as u128) * (dr as u128);
            let y = (c.unsigned_abs() as u128) * (bl as u128);
            let sx = *a < 0;
            let sy = (*c < 0) ^ subtract;
            let (neg, n) = if sx == sy {
                (sx, x + y)
            } else if x >= y {
                (sx, x - y)
            } else {
                (sy, y - x)
            };
            if n == 0 {
                return Self::ZERO;
            }
            let den = (bl as u128) * (d as u128);
            // For canonical inputs any remaining common factor divides common.
            if common == 1 {
                return Self::pack128(neg, n, den);
            }
            let g = gcd::double(n, common as u128);
            return Self::pack128(neg, n / g, den / g);
        }
        if rhs.is_zero() {
            return self.clone();
        }
        if self.is_zero() {
            return if subtract { rhs.negated() } else { rhs.clone() };
        }
        wide::sum(&self.widen(), &rhs.widen(), subtract)
    }

    #[inline]
    pub fn mul(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::ZERO;
        }
        if let (Inline(a, b), Inline(c, d)) = (&self.0, &rhs.0) {
            let (n, den) = product(a.unsigned_abs(), b.get(), c.unsigned_abs(), d.get());
            return Self::pack128((*a < 0) ^ (*c < 0), n, den);
        }
        if self == &Self::ONE {
            return rhs.clone();
        }
        if rhs == &Self::ONE {
            return self.clone();
        }
        if self == &Self::MINUS_ONE {
            return rhs.negated();
        }
        if rhs == &Self::MINUS_ONE {
            return self.negated();
        }
        wide::product(&self.widen(), &rhs.widen(), false)
    }

    /// Returns None only for division by zero.
    #[inline]
    pub fn checked_div(&self, rhs: &Self) -> Option<Self> {
        if rhs.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Self::ZERO);
        }
        if let (Inline(a, b), Inline(c, d)) = (&self.0, &rhs.0) {
            let (n, den) = product(a.unsigned_abs(), b.get(), d.get(), c.unsigned_abs());
            return Some(Self::pack128((*a < 0) ^ (*c < 0), n, den));
        }
        if rhs == &Self::ONE {
            return Some(self.clone());
        }
        if rhs == &Self::MINUS_ONE {
            return Some(self.negated());
        }
        Some(wide::product(&self.widen(), &rhs.widen(), true))
    }

    /// Compute self + b × c exactly without constructing a product as a
    /// separate rational.
    #[inline]
    pub fn add_mul(&self, b: &Self, c: &Self) -> Self {
        self.accumulate_product(b, c, false)
    }

    /// Compute self − b × c exactly without constructing a product as a
    /// separate rational.
    #[inline]
    pub fn sub_mul(&self, b: &Self, c: &Self) -> Self {
        self.accumulate_product(b, c, true)
    }

    #[inline]
    fn accumulate_product(&self, b: &Self, c: &Self, subtract: bool) -> Self {
        if b.is_zero() || c.is_zero() {
            return self.clone();
        }
        if let (Inline(x, xd), Inline(y, yd), Inline(z, zd)) = (&self.0, &b.0, &c.0) {
            let (xd, yd, zd) = (xd.get(), yd.get(), zd.get());
            if (x.unsigned_abs() | y.unsigned_abs() | z.unsigned_abs() | xd | yd | zd) < 1 << 20 {
                // Three factors and the signed sum fit in a single word.
                let p = *y * *z;
                let p = if subtract { -p } else { p };
                let q = yd * zd;
                let (n, d) = if q == xd {
                    (*x + p, q)
                } else {
                    (*x * q as i64 + p * xd as i64, q * xd)
                };
                return Self::reduce128(n < 0, n.unsigned_abs() as u128, d as u128);
            }
            let p = (*y as i128) * (*z as i128);
            let p = if subtract { -p } else { p };
            let q = (yd as u128) * (zd as u128);
            if q == xd as u128 {
                let n = *x as i128 + p;
                return Self::reduce128(n < 0, n.unsigned_abs(), q);
            }
            if let Some(a) = fused(*x, xd, p, q) {
                return a;
            }
            return wide::fused_words((*x, xd), (*y, yd), (*z, zd), subtract);
        }
        if let (Repr::Wide(a), Repr::Wide(b), Repr::Wide(c)) = (&self.0, &b.0, &c.0) {
            return wide::accumulate_product(a, b, c, subtract);
        }
        if b == &Self::ONE || b == &Self::MINUS_ONE {
            return self.sum(c, subtract ^ (b == &Self::MINUS_ONE));
        }
        if c == &Self::ONE || c == &Self::MINUS_ONE {
            return self.sum(b, subtract ^ (c == &Self::MINUS_ONE));
        }
        wide::accumulate_product(&self.widen(), &b.widen(), &c.widen(), subtract)
    }
}

#[inline]
fn fused(x: i64, xd: u64, p: i128, q: u128) -> Option<Rational> {
    let a = (x.unsigned_abs() as u128).checked_mul(q)?;
    let b = p.unsigned_abs().checked_mul(xd as u128)?;
    let d = q.checked_mul(xd as u128)?;
    let (neg, n) = if (x < 0) == (p < 0) {
        (x < 0, a.checked_add(b)?)
    } else if a >= b {
        (x < 0, a - b)
    } else {
        (x >= 0, b - a)
    };
    Some(Rational::reduce128(neg, n, d))
}

// Canonical product without constructing an unreduced wide numerator.
#[inline]
fn product(mut a: u64, mut b: u64, mut c: u64, mut d: u64) -> (u128, u128) {
    let g = gcd::word(a, d);
    if g != 1 {
        a /= g;
        d /= g;
    }
    let h = gcd::word(b, c);
    if h != 1 {
        b /= h;
        c /= h;
    }
    ((a as u128) * (c as u128), (b as u128) * (d as u128))
}

impl Ord for Rational {
    #[inline]
    fn cmp(&self, rhs: &Self) -> Ordering {
        if let (Inline(a, b), Inline(c, d)) = (&self.0, &rhs.0) {
            // |numerator| <= 2^63 and denominator < 2^64, including i64::MIN.
            return ((*a as i128) * (d.get() as i128)).cmp(&((*c as i128) * (b.get() as i128)));
        }
        wide::compare(self, rhs)
    }
}
impl PartialOrd for Rational {
    #[inline]
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
impl From<i64> for Rational {
    fn from(n: i64) -> Self {
        Self(Inline(n, UNIT))
    }
}
impl Default for Rational {
    fn default() -> Self {
        Self::ZERO
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Inline(n, d) => {
                write!(f, "{n}")?;
                if *d != UNIT {
                    write!(f, "/{d}")?;
                }
            }
            Repr::Wide(v) => {
                if v.neg {
                    f.write_str("-")?;
                }
                write!(f, "{}", v.n)?;
                if !v.d.is_one() {
                    write!(f, "/{}", v.d)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    InvalidInteger,
    ZeroDenominator,
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidInteger => "expected a signed decimal integer",
            Self::ZeroDenominator => "zero denominator",
        })
    }
}
impl core::error::Error for ParseError {}

impl FromStr for Rational {
    type Err = ParseError;
    /// Accept a signed decimal integer or signed integers separated by a slash.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (a, b) = s.split_once('/').unwrap_or((s, "1"));
        if let (Ok(n), Ok(d)) = (a.parse::<i128>(), b.parse::<i128>()) {
            return Self::new(n, d).ok_or(ParseError::ZeroDenominator);
        }
        fn component(s: &str) -> Result<(bool, Nat), ParseError> {
            let body = s.strip_prefix(['+', '-']).unwrap_or(s);
            Ok((
                s.starts_with('-'),
                Nat::decimal(body).ok_or(ParseError::InvalidInteger)?,
            ))
        }
        let (na, n) = component(a)?;
        let (nb, d) = component(b)?;
        Self::from_words_le(na ^ nb, n.0, d.0).ok_or(ParseError::ZeroDenominator)
    }
}

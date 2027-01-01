//! Exact conversions between the two public number types.
use super::{BigUint, Integer};
use crate::{Inline, Nat, Rational, Repr};

impl From<Integer> for Rational {
    fn from(n: Integer) -> Self {
        Self::pack(n.negative, n.mag, BigUint::ONE)
    }
}

impl From<&Integer> for Rational {
    fn from(n: &Integer) -> Self {
        Self::from(n.clone())
    }
}

impl Rational {
    /// Build a fraction from signed integers. The sign of the denominator
    /// is moved into the numerator, and a zero denominator returns `None`.
    pub fn from_integers(n: Integer, d: Integer) -> Option<Self> {
        if let (Some(x), Some(y)) = (n.magnitude_u128(), d.magnitude_u128()) {
            return (y != 0).then(|| Self::reduce128(n.negative ^ d.negative, x, y));
        }
        Self::from_magnitudes(n.negative ^ d.negative, n.mag, d.mag)
    }

    /// Transfer the reduced numerator and positive denominator.
    pub fn into_integers(self) -> (Integer, Integer) {
        match self.0 {
            Inline(n, d) => (Integer::from(n), Integer::from(d.get())),
            Repr::Wide(w) => (
                Integer {
                    negative: w.neg,
                    mag: w.n,
                },
                Integer::from(w.d),
            ),
        }
    }

    /// Return the signed numerator in lowest terms.
    pub fn numerator(&self) -> Integer {
        match &self.0 {
            Inline(n, _) => Integer::from(*n),
            Repr::Wide(w) => Integer {
                negative: w.neg,
                mag: w.n.clone(),
            },
        }
    }

    /// Return the positive denominator in lowest terms.
    pub fn denominator(&self) -> Integer {
        match &self.0 {
            Inline(_, d) => Integer::from(d.get()),
            Repr::Wide(w) => Integer::from(w.d.clone()),
        }
    }

    pub fn is_integer(&self) -> bool {
        match &self.0 {
            Inline(_, d) => d.get() == 1,
            Repr::Wide(w) => w.d.is_one(),
        }
    }

    pub fn is_negative(&self) -> bool {
        match &self.0 {
            Inline(n, _) => *n < 0,
            Repr::Wide(w) => w.neg,
        }
    }

    /// An exact conversion only. Fractional values return `None`.
    pub fn to_integer_exact(&self) -> Option<Integer> {
        self.is_integer().then(|| self.numerator())
    }

    fn rounded(&self, direction: i8) -> Integer {
        if self.is_integer() {
            return self.numerator();
        }
        // In lowest terms with d > 1 the remainder cannot vanish.
        let q = match &self.0 {
            Inline(n, d) => Integer::from(i128::from(*n) / i128::from(d.get())),
            Repr::Wide(w) => {
                let mag = &w.n / &w.d;
                Integer {
                    negative: w.neg && !mag.is_zero(),
                    mag,
                }
            }
        };
        match (direction, self.is_negative()) {
            (-1, true) => q.sub(&Integer::ONE),
            (1, false) => q.add(&Integer::ONE),
            _ => q,
        }
    }

    /// Round toward zero.
    pub fn trunc(&self) -> Integer {
        self.rounded(0)
    }
    /// Round toward negative infinity.
    pub fn floor(&self) -> Integer {
        self.rounded(-1)
    }
    /// Round toward positive infinity.
    pub fn ceil(&self) -> Integer {
        self.rounded(1)
    }
}

#[cfg(feature = "num-compat")]
#[inline]
fn reduce_ratio_parts(n: u128, d: u128) -> (u128, u128) {
    if (n | d) <= u64::MAX as u128 {
        let (a, b) = (n as u64, d as u64);
        let g = crate::gcd::word(a, b);
        if g > 1 {
            return (u128::from(a / g), u128::from(b / g));
        }
    } else {
        let g = crate::gcd::double(n, d);
        if g > 1 {
            return (n / g, d / g);
        }
    }
    (n, d)
}

#[cfg(feature = "num-compat")]
fn cancel_recovery_parts(n: u128, d: u128) -> (u128, u128) {
    // Raw inputs can carry a large common factor with small cofactors. Look
    // for it without doing the full GCD again if generic arithmetic takes over.
    let common = (n | d).trailing_zeros();
    let mut a = n >> n.trailing_zeros();
    let mut b = d >> d.trailing_zeros();
    for _ in 0..4 {
        if a == b {
            return ((n >> common) / a, (d >> common) / a);
        }
        let difference = a.abs_diff(b);
        b = a.min(b);
        a = difference >> difference.trailing_zeros();
    }
    if a == b {
        return ((n >> common) / a, (d >> common) / a);
    }
    (n >> common, d >> common)
}

#[cfg(feature = "num-compat")]
#[inline]
fn add_ratio_parts(
    a: u128,
    b: u128,
    c: u128,
    d: u128,
    same_sign: bool,
) -> Option<(u128, u128, bool)> {
    let combine = |x: u128, y: u128, den| {
        if same_sign {
            Some((x.checked_add(y)?, den, false))
        } else if x >= y {
            Some((x - y, den, false))
        } else {
            Some((y - x, den, true))
        }
    };
    if b == d {
        return combine(a, c, b);
    }

    // Multiply by the opposite denominator first. If that overflows, retry
    // with the common factor we can identify cheaply before using big integers.
    let scaled = |b_scale, d_scale| {
        combine(
            a.checked_mul(d_scale)?,
            c.checked_mul(b_scale)?,
            b.checked_mul(d_scale)?,
        )
    };
    scaled(b, d).or_else(|| {
        let (b_scale, d_scale) = cancel_recovery_parts(b, d);
        if b_scale == b {
            return None;
        }
        scaled(b_scale, d_scale)
    })
}

#[cfg(feature = "num-compat")]
#[inline]
fn multiply_ratio_parts(a: u128, b: u128, c: u128, d: u128) -> Option<(u128, u128)> {
    if a == 0 || c == 0 {
        return Some((0, 1));
    }
    if let (Some(n), Some(den)) = (a.checked_mul(c), b.checked_mul(d)) {
        return Some((n, den));
    }

    // Cross-cancel only when one of the direct products does not fit.
    let (a, d) = cancel_recovery_parts(a, d);
    let (c, b) = cancel_recovery_parts(c, b);
    Some((a.checked_mul(c)?, b.checked_mul(d)?))
}

#[cfg(feature = "num-compat")]
impl Integer {
    #[inline]
    fn signed_word_ratio(
        a: i64,
        b: i64,
        c: i64,
        d: i64,
        op: num_integer::RatioOp,
    ) -> Option<(Self, Self)> {
        use num_integer::RatioOp::*;
        // At most 31 magnitude bits per operand leave room for two products
        // and their sum in a signed 64-bit word.
        let (n, den) = match op {
            Add if b == d => (a + c, b),
            Sub if b == d => (a - c, b),
            Add => (a * d + c * b, b * d),
            Sub => (a * d - c * b, b * d),
            Mul => (a * c, b * d),
            Div if c != 0 => (a * d, b * c),
            _ => return None,
        };
        Some(Self::pack_ratio_parts(
            (n < 0) ^ (den < 0),
            u128::from(n.unsigned_abs()),
            u128::from(den.unsigned_abs()),
        ))
    }

    #[inline]
    fn pack_ratio_parts(negative: bool, n: u128, d: u128) -> (Self, Self) {
        if n == 0 {
            return (Self::ZERO, Self::ONE);
        }
        let (n, d) = reduce_ratio_parts(n, d);
        (Self::from_u128_parts(negative, n), Self::from(d))
    }

    pub(super) fn ratio_reduced(&self, denominator: &Self) -> Option<(Self, Self)> {
        let (n, d) = (self.magnitude_u128()?, denominator.magnitude_u128()?);
        if d == 0 {
            return None;
        }
        Some(Self::pack_ratio_parts(
            self.negative ^ denominator.negative,
            n,
            d,
        ))
    }

    // Try the raw operation in native widths. Unlike the native Rational
    // representation, Ratio::new_raw can hold unreduced inputs, so reduce
    // the result even when the usual canonical-input shortcuts would apply.
    pub(super) fn ratio_arithmetic(
        &self,
        denominator: &Self,
        other: &Self,
        other_denominator: &Self,
        op: num_integer::RatioOp,
    ) -> Option<(Self, Self)> {
        use num_integer::RatioOp::*;
        if denominator.negative || other_denominator.negative {
            return None;
        }
        let (a, b, c, d) = (
            self.magnitude_u128()?,
            denominator.magnitude_u128()?,
            other.magnitude_u128()?,
            other_denominator.magnitude_u128()?,
        );
        if b == 0 || d == 0 {
            return None;
        }
        if (a | b | c | d) <= i32::MAX as u128 {
            let a = if self.negative { -(a as i64) } else { a as i64 };
            let c = if other.negative {
                -(c as i64)
            } else {
                c as i64
            };
            return Self::signed_word_ratio(a, b as i64, c, d as i64, op);
        }
        let (n, den, negative) = match op {
            Add | Sub => {
                let (left, right) = (self.negative, other.negative ^ (op == Sub));
                let (n, den, right_wins) = add_ratio_parts(a, b, c, d, left == right)?;
                (n, den, left ^ right_wins)
            }
            Mul => {
                let (n, den) = multiply_ratio_parts(a, b, c, d)?;
                (n, den, self.negative ^ other.negative)
            }
            Div if c != 0 => {
                let (n, den) = multiply_ratio_parts(a, b, d, c)?;
                (n, den, self.negative ^ other.negative)
            }
            _ => return None,
        };
        Some(Self::pack_ratio_parts(negative, n, den))
    }

    pub(super) fn ratio_accumulate_product(
        &self,
        denominator: &Self,
        (left, left_denominator): (&Self, &Self),
        (right, right_denominator): (&Self, &Self),
        subtract: bool,
    ) -> Option<(Self, Self)> {
        if denominator.negative || left_denominator.negative || right_denominator.negative {
            return None;
        }
        let (a, b, c, d, e, f) = (
            self.magnitude_u128()?,
            denominator.magnitude_u128()?,
            left.magnitude_u128()?,
            left_denominator.magnitude_u128()?,
            right.magnitude_u128()?,
            right_denominator.magnitude_u128()?,
        );
        if b == 0 || d == 0 || f == 0 {
            return None;
        }
        let product_negative = left.negative ^ right.negative ^ subtract;
        if (a | b | c | d | e | f) < 1 << 21 {
            // Three 21-bit factors produce less than 2^63. Equal
            // denominator scaling is skipped, and each addend's magnitude
            // is bounded by its own factors. Use unsigned addition below
            // because the sum of both magnitudes need not fit signed i64.
            let (a, b, c, d, e, f) = (a as u64, b as u64, c as u64, d as u64, e as u64, f as u64);
            let (p, q) = (c * e, d * f);
            let (x, y, den) = if b == q {
                (a, p, b)
            } else {
                (a * q, p * b, b * q)
            };
            let (negative, n) = if self.negative == product_negative {
                (self.negative, x + y)
            } else if x >= y {
                (self.negative, x - y)
            } else {
                (product_negative, y - x)
            };
            return Some(Self::pack_ratio_parts(
                negative,
                u128::from(n),
                u128::from(den),
            ));
        }
        let (p, q) = multiply_ratio_parts(c, d, e, f)?;
        let (n, den, right_wins) = add_ratio_parts(a, b, p, q, self.negative == product_negative)?;
        Some(Self::pack_ratio_parts(self.negative ^ right_wins, n, den))
    }

    // This also accepts unreduced ratios with positive denominators.
    pub(super) fn compare_positive_ratio(
        &self,
        denominator: &Self,
        other: &Self,
        other_denominator: &Self,
    ) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering;
        if !denominator.is_positive() || !other_denominator.is_positive() {
            return None;
        }
        let sign = self.signum_i8().cmp(&other.signum_i8());
        if sign != Ordering::Equal || self.is_zero() {
            return Some(sign);
        }
        let ord = self
            .mag
            .compare_products(&other_denominator.mag, &other.mag, &denominator.mag);
        Some(if self.negative { ord.reverse() } else { ord })
    }
}

impl BigUint {
    pub(crate) fn compare_products(&self, b: &Self, c: &Self, d: &Self) -> core::cmp::Ordering {
        if let (Some(a), Some(b), Some(c), Some(d)) =
            (self.to_u128(), b.to_u128(), c.to_u128(), d.to_u128())
            && let (Some(left), Some(right)) = (a.checked_mul(b), c.checked_mul(d))
        {
            // The two products are self*b and c*d.
            return left.cmp(&right);
        }
        // Compare the same two products with exact leading-word bounds.
        if self.is_zero() || b.is_zero() {
            return if c.is_zero() || d.is_zero() {
                core::cmp::Ordering::Equal
            } else {
                core::cmp::Ordering::Less
            };
        }
        if c.is_zero() || d.is_zero() {
            return core::cmp::Ordering::Greater;
        }
        crate::wide::bounded_order(self.words(), b.words(), c.words(), d.words())
            .unwrap_or_else(|| Nat::compare_products(self.words(), b.words(), c.words(), d.words()))
    }
}

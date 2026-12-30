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
impl Integer {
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
        if !denominator.is_positive() || !other_denominator.is_positive() {
            return None;
        }
        let (a, b, c, d) = (
            self.magnitude_u128()?,
            denominator.magnitude_u128()?,
            other.magnitude_u128()?,
            other_denominator.magnitude_u128()?,
        );
        let (negative, n, den) = match op {
            Add | Sub => {
                let (x, y, den) = if b == d {
                    (a, c, b)
                } else {
                    (a.checked_mul(d)?, c.checked_mul(b)?, b.checked_mul(d)?)
                };
                let (left, right) = (self.negative, other.negative ^ (op == Sub));
                let (sign, n) = if left == right {
                    (left, x.checked_add(y)?)
                } else if x >= y {
                    (left, x - y)
                } else {
                    (right, y - x)
                };
                (sign, n, den)
            }
            Mul => (
                self.negative ^ other.negative,
                a.checked_mul(c)?,
                b.checked_mul(d)?,
            ),
            Div if c != 0 => (
                self.negative ^ other.negative,
                a.checked_mul(d)?,
                b.checked_mul(c)?,
            ),
            _ => return None,
        };
        if n == 0 {
            return Some((Self::ZERO, Self::ONE));
        }
        let g = crate::gcd::double(n, den);
        let (n, den) = if g == 1 { (n, den) } else { (n / g, den / g) };
        Some((Self::from_u128_parts(negative, n), Self::from(den)))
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

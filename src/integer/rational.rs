//! Exact conversions between the two public number types.
use super::Integer;
use crate::{Inline, Nat, Rational, Repr};
use alloc::vec;

impl From<Integer> for Rational {
    fn from(n: Integer) -> Self {
        if let Some(x) = n.magnitude_u128() {
            Self::pack128(n.negative, x, 1)
        } else {
            Self::pack(n.negative, n.into_magnitude(), Nat(vec![1]))
        }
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
        if d.is_zero() {
            return None;
        }
        if n.is_zero() {
            return Some(Self::ZERO);
        }
        let neg = n.is_negative() != d.is_negative();
        if let (Some(x), Some(y)) = (n.magnitude_u128(), d.magnitude_u128()) {
            return Some(Self::reduce128(neg, x, y));
        }
        if d.magnitude_u128() == Some(1) {
            return Some(Self::pack(neg, n.into_magnitude(), Nat(vec![1])));
        }
        Self::from_words_le(neg, n.into_magnitude().0, d.into_magnitude().0)
    }

    /// Transfer the reduced numerator and positive denominator.
    pub fn into_integers(self) -> (Integer, Integer) {
        match self.0 {
            Inline(n, d) => (Integer::from(n), Integer::from(d.get())),
            Repr::Wide(w) => (
                Integer::from_magnitude(w.neg, w.n),
                Integer::from_magnitude(false, w.d),
            ),
        }
    }

    /// Return the signed numerator in lowest terms.
    pub fn numerator(&self) -> Integer {
        match &self.0 {
            Inline(n, _) => Integer::from(*n),
            Repr::Wide(w) => Integer::from_magnitude(w.neg, w.n.clone()),
        }
    }

    /// Return the positive denominator in lowest terms.
    pub fn denominator(&self) -> Integer {
        match &self.0 {
            Inline(_, d) => Integer::from(d.get()),
            Repr::Wide(w) => Integer::from_magnitude(false, w.d.clone()),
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
                let (q, _) = crate::nat::divide::div_rem::<true, false>(&w.n.0, &w.d.0);
                Integer::from_division_magnitude(w.neg, q)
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

#[cfg(feature = "num-compat")]
impl super::BigUint {
    pub(super) fn compare_products(&self, b: &Self, c: &Self, d: &Self) -> core::cmp::Ordering {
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
        crate::wide::bounded_order(self.words(), b.words(), c.words(), d.words()).unwrap_or_else(
            || Nat::compare_products(&self.as_nat(), &b.as_nat(), &c.as_nat(), &d.as_nat()),
        )
    }
}

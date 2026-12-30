//! Operations on normalized signed magnitudes.
use super::{
    Inline, Nat, Rational, Repr,
    gcd::{double, gcd, word},
    product as word_product,
};
use alloc::borrow::Cow;
use core::cmp::Ordering;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub(super) struct Wide {
    pub neg: bool,
    pub n: Nat,
    pub d: Nat,
}

impl Rational {
    pub(super) fn widen(&self) -> Cow<'_, Wide> {
        match &self.0 {
            Inline(a, b) => Cow::Owned(Wide {
                neg: *a < 0,
                n: Nat::from_u128(a.unsigned_abs() as u128),
                d: Nat::from_u128(b.get() as u128),
            }),
            Repr::Wide(w) => Cow::Borrowed(w),
        }
    }
}

fn cancel<'a>(x: &'a Nat, y: &'a Nat) -> (Cow<'a, Nat>, Cow<'a, Nat>) {
    if x.is_one() || y.is_one() {
        return (Cow::Borrowed(x), Cow::Borrowed(y));
    }
    let g = gcd(x, y);
    if g.is_one() {
        (Cow::Borrowed(x), Cow::Borrowed(y))
    } else {
        (Cow::Owned(x.div_exact(&g)), Cow::Owned(y.div_exact(&g)))
    }
}

pub(super) fn product(a: &Wide, b: &Wide, invert: bool) -> Rational {
    let neg = a.neg ^ b.neg;
    if invert && a.d == b.d {
        if a.n == b.n {
            return if neg {
                Rational::MINUS_ONE
            } else {
                Rational::ONE
            };
        }
        let (n, d) = cancel(&a.n, &b.n);
        return Rational::pack(neg, n.into_owned(), d.into_owned());
    }
    let (bn, bd) = if invert { (&b.d, &b.n) } else { (&b.n, &b.d) };
    if a.d.is_one() && bd.is_one() {
        return Rational::pack(neg, a.n.mul(bn), a.d.clone());
    }
    let (x, v) = cancel(&a.n, bd);
    let (y, u) = cancel(bn, &a.d);
    Rational::pack(neg, x.mul(&y), u.mul(&v))
}

fn signed_sum(a: &Nat, na: bool, b: &Nat, nb: bool) -> (bool, Nat) {
    if na == nb {
        (na, a.add(b))
    } else if a >= b {
        (na, a.sub(b))
    } else {
        (nb, b.sub(a))
    }
}

pub(super) fn sum(a: &Wide, b: &Wide, subtract: bool) -> Rational {
    let b_neg = b.neg ^ subtract;
    if a.d == b.d {
        let (neg, n) = signed_sum(&a.n, a.neg, &b.n, b_neg);
        if n.is_zero() {
            return Rational::ZERO;
        }
        if a.d.is_one() {
            return Rational::pack(neg, n, a.d.clone());
        }
        let h = gcd(&n, &a.d);
        return if h.is_one() {
            Rational::pack(neg, n, a.d.clone())
        } else {
            Rational::pack(neg, n.div_exact(&h), a.d.div_exact(&h))
        };
    }
    // Adding an integer preserves the reduced denominator of the fraction.
    if a.d.is_one() {
        let (neg, n) = signed_sum(&a.n.mul(&b.d), a.neg, &b.n, b_neg);
        return Rational::pack(neg, n, b.d.clone());
    }
    if b.d.is_one() {
        let (neg, n) = signed_sum(&a.n, a.neg, &b.n.mul(&a.d), b_neg);
        return Rational::pack(neg, n, a.d.clone());
    }
    let g = gcd(&a.d, &b.d);
    if g.is_one() {
        let (neg, n) = signed_sum(&a.n.mul(&b.d), a.neg, &b.n.mul(&a.d), b_neg);
        return Rational::pack(neg, n, a.d.mul(&b.d));
    }
    let (u, v) = (a.d.div_exact(&g), b.d.div_exact(&g));
    let (neg, n) = signed_sum(&a.n.mul(&v), a.neg, &b.n.mul(&u), b_neg);
    if n.is_zero() {
        return Rational::ZERO;
    }
    // gcd(u,v)=1. No factor of u or v divides the numerator, so only
    // factors of the original denominator gcd can remain.
    let h = gcd(&n, &g);
    if h.is_one() {
        Rational::pack(neg, n, u.mul(&b.d))
    } else {
        Rational::pack(neg, n.div_exact(&h), u.mul(&b.d.div_exact(&h)))
    }
}

pub(super) fn fused_whole(a: &Wide, b: &Wide, c: &Wide) -> Option<Rational> {
    if !(a.d.is_one() && b.d.is_one() && c.d.is_one()) {
        return None;
    }
    let (neg, n) = signed_sum(&a.n, a.neg, &b.n.mul(&c.n), b.neg == c.neg);
    Some(Rational::pack(neg, n, a.d.clone()))
}

// Word inputs with a possibly three-word result. The product of the two
// right operands fits two words. Only the final scale needs a third word.
pub(super) fn fused_words(a: i64, b: u64, c: i64, d: u64, e: i64, f: u64) -> Rational {
    let (p, q) = word_product(c.unsigned_abs(), d, e.unsigned_abs(), f);
    let g = double(b as u128, q) as u64;
    let (left, right) = if g == 1 {
        (q, b)
    } else {
        (q / g as u128, b / g)
    };
    let x = Nat::from_u128(left).mul_word(a.unsigned_abs());
    let y = Nat::from_u128(p).mul_word(right);
    let (neg, n) = signed_sum(&x, a < 0, &y, (c < 0) == (e < 0));
    if n.is_zero() {
        return Rational::ZERO;
    }
    let den = Nat::from_u128(q).mul_word(right);
    if g == 1 {
        return Rational::pack(neg, n, den);
    }
    let h = word(g, n.rem_word(g));
    if h == 1 {
        return Rational::pack(neg, n, den);
    }
    let h = Nat::from_u128(h as u128);
    Rational::pack(neg, n.div_exact(&h), den.div_exact(&h))
}

// The leading 63 bits of a nonzero magnitude at a common binary scale.
// If x has k bits, x * 2^(63-k) is in [top, top+1).
fn top(x: &[u64]) -> (u64, usize) {
    let len = x.len();
    let most = x[len - 1];
    let zeros = most.leading_zeros();
    let mut high = most << zeros;
    if len > 1 && zeros > 0 {
        high |= x[len - 2] >> (64 - zeros);
    }
    (high >> 1, len * 64 - zeros as usize)
}

// Compare disjoint enclosures using only the leading words. Overlapping
// enclosures must be resolved with an exact comparison.
pub(crate) fn bounded_order(a: &[u64], b: &[u64], c: &[u64], d: &[u64]) -> Option<Ordering> {
    let (x, i) = top(a);
    let (y, j) = top(b);
    let (z, k) = top(c);
    let (w, l) = top(d);
    let (s, t) = (i + j, k + l);
    if s > t + 1 {
        return Some(Ordering::Greater);
    }
    if t > s + 1 {
        return Some(Ordering::Less);
    }
    let (m, n) = ((s > t) as u32, (t > s) as u32);
    let prod = |u: u64, v: u64, r: u32| ((u as u128) * (v as u128)) << r;
    if prod(x, y, m) >= prod(z + 1, w + 1, n) {
        return Some(Ordering::Greater);
    }
    if prod(z, w, n) >= prod(x + 1, y + 1, m) {
        return Some(Ordering::Less);
    }
    None
}

fn wide_order(a: &Wide, b: &Wide) -> Ordering {
    if a.d == b.d {
        return a.n.cmp(&b.n);
    }
    bounded_order(&a.n.0, &b.d.0, &b.n.0, &a.d.0)
        .unwrap_or_else(|| Nat::compare_products(&a.n, &b.d, &b.n, &a.d))
}

// Multiplication by one word only needs a carry. The highest differing
// product word determines the order, so neither product needs storage.
fn compare_word_products(a: &[u64], b: u64, c: &[u64], d: u64) -> Ordering {
    let (mut left_carry, mut right_carry) = (0, 0);
    let mut order = Ordering::Equal;
    for i in 0..a.len().max(c.len()) {
        let left = u128::from(*a.get(i).unwrap_or(&0)) * u128::from(b) + left_carry;
        let right = u128::from(*c.get(i).unwrap_or(&0)) * u128::from(d) + right_carry;
        order = (left as u64).cmp(&(right as u64)).then(order);
        left_carry = left >> 64;
        right_carry = right >> 64;
    }
    left_carry.cmp(&right_carry).then(order)
}

pub(super) fn compare(a: &Rational, b: &Rational) -> Ordering {
    fn mixed(x: i64, y: u64, r: &Wide) -> Ordering {
        // With a shared denominator, a wide numerator lies beyond the inline
        // signed range. A wide integer also exceeds any same-sign inline fraction.
        if x == 0 || r.d.is_one() || r.d.0.as_slice() == [y] {
            return if r.neg {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        if (x < 0) != r.neg {
            return r.neg.cmp(&(x < 0));
        }
        let magnitude = x.unsigned_abs();
        let cmp = bounded_order(&r.d.0, &[magnitude], &r.n.0, &[y])
            .unwrap_or_else(|| compare_word_products(&r.d.0, magnitude, &r.n.0, y));
        if r.neg { cmp.reverse() } else { cmp }
    }
    match (&a.0, &b.0) {
        (Inline(x, y), Repr::Wide(r)) => mixed(*x, y.get(), r),
        (Repr::Wide(r), Inline(x, y)) => mixed(*x, y.get(), r).reverse(),
        (Repr::Wide(l), Repr::Wide(r)) => {
            if l.neg != r.neg {
                return r.neg.cmp(&l.neg);
            }
            let ord = wide_order(l, r);
            if l.neg { ord.reverse() } else { ord }
        }
        _ => unreachable!(),
    }
}

//! Five products of three-way splits, using a single shared workspace.
//! Evaluate at 0, 1, -1, 2 and infinity. Only the value at -1 can be
//! negative, and all interpolated coefficients are nonnegative.
use super::{add, multiply, significant_words, subtract};
use core::cmp::Ordering;

struct Parts<'a> {
    low: &'a [u64],
    mid: &'a [u64],
    high: &'a [u64],
}

impl<'a> Parts<'a> {
    fn new(x: &'a [u64], k: usize) -> Self {
        let (low, rest) = x.split_at(k);
        let (mid, high) = rest.split_at(k);
        Self { low, mid, high }
    }

    // Write A(1) and |A(-1)|, returning the sign of A(-1).
    fn plus_minus(&self, plus: &mut [u64], minus: &mut [u64]) -> bool {
        let k = self.low.len();
        plus[..k].copy_from_slice(self.low);
        plus[k] = 0;
        add(plus, self.high);
        let negative =
            plus[k] == 0 && plus[..k].iter().rev().cmp(self.mid.iter().rev()) == Ordering::Less;
        if negative {
            minus[..k].copy_from_slice(self.mid);
            minus[k] = 0;
            subtract(minus, plus);
        } else {
            minus.copy_from_slice(plus);
            subtract(minus, self.mid);
        }
        add(plus, self.mid);
        negative
    }

    fn twice(&self, dest: &mut [u64]) {
        let mut carry = 0;
        for (i, (&a, &b)) in self.low.iter().zip(self.mid).enumerate() {
            let c = self.high.get(i).copied().unwrap_or(0);
            let value = a as u128 + 2 * b as u128 + 4 * c as u128 + carry;
            dest[i] = value as u64;
            carry = value >> 64;
        }
        dest[self.low.len()] = carry as u64;
    }
}

pub(super) fn product(a: &[u64], b: &[u64], out: &mut [u64], scratch: &mut [u64]) {
    let k = a.len().div_ceil(3);
    let r = k + 1;
    let (x, work) = scratch.split_at_mut(r);
    let (y, work) = work.split_at_mut(r);
    let (p, work) = work.split_at_mut(2 * r);
    let (m, work) = work.split_at_mut(2 * r);
    let (t, work) = work.split_at_mut(2 * r);
    let a = Parts::new(a, k);
    let b = Parts::new(b, k);
    // Temporarily store both evaluations at -1 inside the space for P(2).
    let (xm, ym) = t.split_at_mut(r);
    let na = a.plus_minus(x, xm);
    let nb = b.plus_minus(y, ym);
    p.fill(0);
    m.fill(0);
    multiply(x, y, p, work);
    multiply(xm, ym, m, work);
    a.twice(x);
    b.twice(y);
    t.fill(0);
    multiply(x, y, t, work);
    let (low, rest) = out.split_at_mut(2 * k);
    let high = &mut rest[2 * k..][..a.high.len() + b.high.len()];
    multiply(a.low, b.low, low, work);
    multiply(a.high, b.high, high, work);

    // P(1) is even + odd and |P(-1)| is |even - odd|.
    // The smaller sum is half their difference. All divisions are exact.
    subtract(p, m);
    halve(p);
    add(m, p);
    let (even, odd) = if na != nb { (p, m) } else { (m, p) };
    subtract(even, low);
    subtract(even, high); // even now holds c2

    // (P(2)-c0)/2 - 8c4 - 2c2 - (c1+c3) = 3c3.
    subtract(t, low);
    halve(t);
    sub_scaled(t, high, 3);
    sub_scaled(t, even, 1);
    subtract(t, odd);
    third(t);
    subtract(odd, t);
    add(&mut out[k..], significant_words(odd));
    add(&mut out[2 * k..], significant_words(even));
    add(&mut out[3 * k..], significant_words(t));
}

fn sub_scaled(out: &mut [u64], rhs: &[u64], shift: u32) {
    let mut carry = 0;
    let mut borrow = false;
    let (overlap, tail) = out.split_at_mut(rhs.len());
    for (x, &y) in overlap.iter_mut().zip(rhs) {
        let word = (y << shift) | carry;
        carry = y >> (64 - shift);
        (*x, borrow) = x.borrowing_sub(word, borrow);
    }
    for x in tail {
        (*x, borrow) = x.borrowing_sub(carry, borrow);
        carry = 0;
        if !borrow {
            break;
        }
    }
    debug_assert!(!borrow && carry == 0);
}

fn halve(value: &mut [u64]) {
    let mut carry = 0;
    for x in value.iter_mut().rev() {
        let low = *x << 63;
        *x = (*x >> 1) | carry;
        carry = low;
    }
    debug_assert_eq!(carry, 0);
}

fn third(value: &mut [u64]) {
    // The quotient digit q solves 3*q + carry = x modulo 2^64.
    // Carry is at most 2 and the exact final carry must be zero.
    let mut carry = 0;
    for x in value {
        let q = x.wrapping_sub(carry).wrapping_mul(0xaaaa_aaaa_aaaa_aaab);
        carry = ((3 * q as u128 + carry as u128) >> 64) as u64;
        *x = q;
    }
    debug_assert_eq!(carry, 0);
}

//! Native GCD and a batched Euclidean algorithm for larger magnitudes.
use crate::nat::Nat;
use alloc::vec::Vec;
use core::mem::swap;

#[inline]
pub(crate) fn word(mut a: u64, mut b: u64) -> u64 {
    match a.min(b) {
        0 => return a | b,
        1 => return 1,
        _ => {}
    }

    let common = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    b >>= b.trailing_zeros();
    loop {
        let difference = a.wrapping_sub(b);
        if difference == 0 {
            return a << common;
        }
        // The difference and its negation have the same trailing zeros.
        let shift = difference.trailing_zeros();
        let magnitude = if a < b {
            difference.wrapping_neg()
        } else {
            difference
        };
        b = a.min(b);
        a = magnitude >> shift;
    }
}

#[inline]
pub(crate) fn double(a: u128, b: u128) -> u128 {
    if (a | b) <= u64::MAX as u128 {
        word(a as u64, b as u64) as u128
    } else {
        wide(a, b)
    }
}

fn wide(mut a: u128, mut b: u128) -> u128 {
    match a.min(b) {
        0 => return a | b,
        1 => return 1,
        _ => {}
    }

    let common = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    b >>= b.trailing_zeros();
    loop {
        if a < b {
            swap(&mut a, &mut b);
        }
        if b <= u64::MAX as u128 {
            // Reduce the larger operand before casting if its high word is still in use.
            let reduced = if a <= u64::MAX as u128 { a } else { a % b };
            return (word(reduced as u64, b as u64) as u128) << common;
        }
        let difference = a - b;
        if difference == 0 {
            return a << common;
        }
        a = difference >> difference.trailing_zeros();
    }
}

// Read up to 63 high bits with a common binary scaling.
fn prefix(n: &Nat, shift: usize) -> u64 {
    let (i, r) = (shift / 64, shift % 64);
    let lo = n.0.get(i).copied().unwrap_or(0) >> r;
    if r == 0 {
        lo
    } else {
        lo | (n.0.get(i + 1).copied().unwrap_or(0) << (64 - r))
    }
}

// Coefficients have at most 32 magnitude bits. The sum of both products
// and the carry is strictly smaller than 2^98 in magnitude.
fn combine(a: &Nat, b: &Nat, p: i64, q: i64) -> Option<Nat> {
    let mut out = Vec::with_capacity(a.0.len());
    let mut carry = 0i128;
    for (i, &x) in a.0.iter().enumerate() {
        let y = b.0.get(i).copied().unwrap_or(0);
        let v = carry + (x as i128) * (p as i128) + (y as i128) * (q as i128);
        out.push(v as u64);
        carry = v >> 64;
    }
    if carry != 0 {
        return None;
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    Some(Nat(out))
}

// Every row swap and integer row subtraction preserves the common divisors.
// Estimated quotients need not be exact. Accept a batch only when the exact
// transformed pair is nonnegative and its maximum strictly decreases.
fn batch(a: &Nat, b: &Nat) -> Option<(Nat, Nat)> {
    let shift = a.bits() - 63;
    let mut x = prefix(a, shift);
    let mut y = prefix(b, shift);
    let (mut p, mut q, mut r, mut s) = (1i64, 0i64, 0i64, 1i64);
    let mut steps = 0;
    while y >= 1 << 32 {
        let k = x / y;
        // x < 2^63 and y >= 2^32 imply k < 2^31, so i64 suffices.
        let u = p - (k as i64) * r;
        let v = q - (k as i64) * s;
        if u.unsigned_abs().max(v.unsigned_abs()) > u32::MAX as u64 {
            break;
        }
        (p, q, r, s) = (r, s, u, v);
        (x, y) = (y, x - k * y);
        steps += 1;
    }
    if steps < 2 {
        return None;
    }
    let mut m = combine(a, b, p, q)?;
    let mut n = combine(a, b, r, s)?;
    if m < n {
        swap(&mut m, &mut n);
    }
    (m < *a).then_some((m, n))
}

pub(crate) fn gcd(a: &Nat, b: &Nat) -> Nat {
    let (a, b) = if a < b { (b, a) } else { (a, b) };
    if b.is_zero() || a == b {
        return a.clone();
    }
    if b.is_one() {
        return Nat::from_u128(1);
    }
    if let Some(x) = a.to_u128() {
        return Nat::from_u128(double(x, b.to_u128().unwrap()));
    }
    if b.0.len() == 1 {
        let y = b.0[0];
        return Nat::from_u128(word(y, a.rem_word(y)) as u128);
    }
    let (mut x, mut y) = (a.clone(), b.clone());
    loop {
        if y.is_zero() {
            return x;
        }
        if y.is_one() {
            return y;
        }
        if let Some(m) = x.to_u128() {
            return Nat::from_u128(double(m, y.to_u128().unwrap()));
        }
        if y.0.len() == 1 {
            let m = y.0[0];
            return Nat::from_u128(word(m, x.rem_word(m)) as u128);
        }
        if let Some(pair) = batch(&x, &y) {
            (x, y) = pair;
        } else {
            let rem = x.remainder(&y);
            (x, y) = (y, rem);
        }
    }
}

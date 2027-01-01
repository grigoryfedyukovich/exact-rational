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
fn combine_into(a: &Nat, b: &Nat, p: i64, q: i64, out: &mut Nat) -> bool {
    out.0.resize(a.0.len(), 0);
    let mut carry = 0i128;
    for (i, (&x, digit)) in a.0.iter().zip(&mut out.0).enumerate() {
        let y = b.0.get(i).copied().unwrap_or(0);
        let v = carry + (x as i128) * (p as i128) + (y as i128) * (q as i128);
        *digit = v as u64;
        carry = v >> 64;
    }
    if carry != 0 {
        return false;
    }
    out.normalize();
    true
}

// Every row swap and integer row subtraction preserves the common divisors.
// Estimated quotients need not be exact. Accept a batch only when the exact
// transformed pair is nonnegative and its maximum strictly decreases.
fn batch_into(a: &Nat, b: &Nat, m: &mut Nat, n: &mut Nat) -> bool {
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
    if steps < 2 || !combine_into(a, b, p, q, m) || !combine_into(a, b, r, s, n) {
        return false;
    }
    if *m < *n {
        swap(m, n);
    }
    *m < *a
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
    // The first reduction can read the original borrowed operands. Only
    // allocate the new pair; then rotate the previous pair into scratch.
    let (mut x, mut y) = (Nat(Vec::new()), Nat(Vec::new()));
    if !batch_into(a, b, &mut x, &mut y) {
        x.0.clear();
        x.0.extend_from_slice(&b.0);
        y = a.remainder(b);
    }
    let (mut m, mut n) = (Nat(Vec::new()), Nat(Vec::new()));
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
        if batch_into(&x, &y, &mut m, &mut n) {
            swap(&mut x, &mut m);
            swap(&mut y, &mut n);
        } else {
            let rem = x.remainder(&y);
            // Reuse the retired dividend for a future batch if a scratch
            // buffer is not already large enough for the next dividend.
            swap(&mut x, &mut y);
            let retired = core::mem::replace(&mut y, rem);
            if m.0.capacity() < x.0.len() {
                m = retired;
            } else if n.0.capacity() < x.0.len() {
                n = retired;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    fn value(seed: &mut u64, len: usize) -> Nat {
        let mut words: Vec<_> = (0..len).map(|_| next(seed)).collect();
        if let Some(last) = words.last_mut() {
            *last |= 1;
        }
        Nat(words)
    }

    // The ordinary Euclidean recurrence does not use the batched kernel.
    fn reference(mut a: Nat, mut b: Nat) -> Nat {
        while !b.is_zero() {
            let remainder = a.remainder(&b);
            (a, b) = (b, remainder);
        }
        a
    }

    #[test]
    fn gcd_matches_euclid_at_width_and_prefix_boundaries() {
        let mut seed = 0x7166_98c2_8164_5dd9;
        for len in [0, 1, 2, 3, 4, 8, 16, 32] {
            for other in [0, 1, 2, 3, 4, 8, 16, 32] {
                for i in 0..16 {
                    let a = value(&mut seed, len);
                    let b = if i % 3 == 0 {
                        // Equal prefixes and small differences exercise the
                        // rejected-batch and exact remainder path.
                        a.add(&value(&mut seed, other.min(1)))
                    } else {
                        value(&mut seed, other)
                    };
                    let expected = reference(a.clone(), b.clone());
                    assert_eq!(gcd(&a, &b), expected);
                    assert_eq!(gcd(&b, &a), expected);
                    if i % 4 == 0 {
                        let common = value(&mut seed, 4);
                        let scaled_a = a.mul(&common);
                        let scaled_b = b.mul(&common);
                        assert_eq!(gcd(&scaled_a, &scaled_b), expected.mul(&common));
                    }
                }
            }
        }
        for n in [2, 3, 4, 16, 64] {
            let a = Nat(vec![u64::MAX; n]);
            let mut b = Nat(vec![0; n]);
            b.0[n - 1] = 1;
            assert_eq!(gcd(&a, &b), Nat::from_u128(1));
            assert_eq!(gcd(&a, &a), a);
        }
    }

    #[test]
    fn rejected_batch_can_reuse_both_destinations() {
        // The high prefixes take quotients 2 and 8. The first exact
        // row is positive, but the second is negative for (a + 1, b).
        let scaled = |coefficient: u128, low: u64| {
            let high = (coefficient << 58) << 2;
            let mut value = Nat(vec![low, 0, high as u64, (high >> 64) as u64]);
            value.normalize();
            value
        };
        let (a, b) = (scaled(17, 1), scaled(8, 0));
        let (mut m, mut n) = (Nat(Vec::new()), Nat(Vec::new()));
        assert!(!batch_into(&a, &b, &mut m, &mut n));
        assert!(!m.0.is_empty() && !n.0.is_empty());
        assert_eq!(gcd(&a, &b), reference(a.clone(), b.clone()));

        // Both exact rows are now nonnegative. Reusing the rejected
        // destinations must yield the same pair as fresh destinations.
        let (a, b) = (scaled(17, 0), scaled(8, 1));
        let (mut fresh_m, mut fresh_n) = (Nat(Vec::new()), Nat(Vec::new()));
        assert!(batch_into(&a, &b, &mut m, &mut n));
        assert!(batch_into(&a, &b, &mut fresh_m, &mut fresh_n));
        assert_eq!((&m, &n), (&fresh_m, &fresh_n));
        assert_eq!(gcd(&m, &n), reference(a, b));
    }

    #[test]
    fn accepted_batches_reuse_destination_storage() {
        let (mut a, mut b) = (Nat::from_u128(1), Nat::from_u128(1));
        while a.bits() < 1024 {
            let c = a.add(&b);
            (a, b) = (c, a);
        }
        let (mut m, mut n) = (Nat(Vec::new()), Nat(Vec::new()));
        assert!(batch_into(&a, &b, &mut m, &mut n));
        let ptrs = [m.0.as_ptr(), n.0.as_ptr()];
        let expected = (m.clone(), n.clone());
        for _ in 0..32 {
            assert!(batch_into(&a, &b, &mut m, &mut n));
            assert_eq!((&m, &n), (&expected.0, &expected.1));
            assert!(ptrs.contains(&m.0.as_ptr()));
            assert!(ptrs.contains(&n.0.as_ptr()));
        }
        assert_eq!(gcd(&a, &b), Nat::from_u128(1));
    }
}

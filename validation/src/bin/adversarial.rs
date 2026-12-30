#![forbid(unsafe_code)]
//! Cross-check products with 32-bit columns and verify signed division identities.
use exact_rational::Integer as Z;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}
fn magnitude(seed: &mut u64, count: usize, variant: usize) -> Vec<u64> {
    let mut words = (0..count)
        .map(|index| match variant {
            0 => next(seed),
            1 => u64::MAX,
            2 => 0,
            3 if index % 3 == 1 => u64::MAX,
            4 if index == 0 => next(seed),
            _ => 0,
        })
        .collect::<Vec<_>>();
    if let Some(top) = words.last_mut() {
        *top |= 1;
    }
    words
}

fn reference_product(left: &[u64], right: &[u64]) -> Vec<u64> {
    let split = |words: &[u64]| {
        words
            .iter()
            .flat_map(|&word| [word as u32, (word >> 32) as u32])
            .collect::<Vec<_>>()
    };
    let (left, right) = (split(left), split(right));
    let mut columns = vec![0u128; left.len() + right.len()];
    for (i, &x) in left.iter().enumerate() {
        if x == 0 {
            continue;
        }
        for (j, &y) in right.iter().enumerate() {
            columns[i + j] += u128::from(x) * u128::from(y);
        }
    }
    let mut carry = 0;
    let low_digits = columns
        .into_iter()
        .map(|column| {
            let digit = column + carry;
            carry = digit >> 32;
            digit as u32
        })
        .collect::<Vec<_>>();
    assert_eq!(carry, 0);
    low_digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u64::from(pair[0]) | (u64::from(pair[1]) << 32))
        .collect()
}

fn canonical(value: &Z) {
    value.with_words_le(|sign, words| {
        assert_ne!(words.last(), Some(&0));
        assert!(!sign || !words.is_empty());
        assert_eq!(value.is_inline(), words.len() <= 2);
    });
}

fn main() {
    let mut seed = 0x53a925c7d4842b;
    let mut cases = 0;
    for shorter in [
        0usize, 1, 2, 3, 19, 23, 24, 25, 38, 39, 40, 41, 42, 74, 75, 76, 77, 78, 79, 80, 81, 82,
        128, 159, 160, 161, 191, 192, 193, 253,
    ] {
        for longer in [
            shorter,
            shorter + 1,
            (2 * shorter).saturating_sub(1),
            2 * shorter,
            2 * shorter + 1,
            5 * shorter + 1,
        ] {
            for (lp, rp) in [(0, 0), (1, 1), (2, 2), (0, 1), (1, 4), (3, 4), (4, 3)] {
                let left = magnitude(&mut seed, longer, lp);
                let right = magnitude(&mut seed, shorter, rp);
                let negative = cases % 2 == 1;
                let a = Z::from_words_le(negative, left.clone());
                let b = Z::from_words_le(!negative, right.clone());
                let expected = Z::from_words_le(true, reference_product(&left, &right));
                let actual = a.mul(&b);
                assert!(
                    actual == expected,
                    "product failed at {longer} by {shorter} words with patterns {lp}:{rp}"
                );
                assert_eq!(b.mul(&a), actual);
                canonical(&actual);
                cases += 1;
            }
        }
    }
    let mut div_cases = 0;
    for n in 0..20 {
        for m in 1..20 {
            for pattern in 0..5 {
                let a = Z::from_words_le(false, magnitude(&mut seed, n, pattern));
                let b = Z::from_words_le(false, magnitude(&mut seed, m, (pattern + 2) % 5));
                for (ls, rs) in [(false, false), (false, true), (true, false), (true, true)] {
                    let (a, b) = (
                        if ls { a.negated() } else { a.clone() },
                        if rs { b.negated() } else { b.clone() },
                    );
                    let (tq, tr) = a.checked_div_rem(&b).unwrap();
                    let (fq, fr) = a.checked_div_mod_floor(&b).unwrap();
                    let (eq, er) = a.checked_div_rem_euclid(&b).unwrap();
                    assert!(tr.is_zero() || tr.is_negative() == a.is_negative());
                    assert!(fr.is_zero() || fr.is_negative() == b.is_negative());
                    assert!(!er.is_negative());
                    for (q, r) in [(tq, tr), (fq, fr), (eq, er)] {
                        assert!(
                            q.mul(&b).add(&r) == a,
                            "recomposition failed for {n} by {m} words"
                        );
                        assert!(r.abs() < b.abs());
                        canonical(&q);
                        canonical(&r);
                    }
                    div_cases += 1;
                }
            }
        }
    }
    println!(
        "{cases} independent multiplication checks and {div_cases} signed division cases passed"
    );
}

use exact_rational::{BigUint, Integer, Sign};
use std::fmt::Write;

#[test]
fn decimal_split_retains_sparse_remainders() {
    for exponent in [19, 38, 76, 152, 304, 608, 1216, 2432, 4864, 19_456] {
        let place = BigUint::from(10u64).pow(exponent);
        let exponent = exponent as usize;
        check(&(&place - BigUint::ONE), &"9".repeat(exponent));
        check(&place, &format!("1{}", "0".repeat(exponent)));
        check(
            &(&place + BigUint::ONE),
            &format!("1{}1", "0".repeat(exponent - 1)),
        );
        check(
            &(&place * &place + &place + BigUint::from(42u64)),
            &format!(
                "1{}1{}42",
                "0".repeat(exponent - 1),
                "0".repeat(exponent - 2)
            ),
        );
    }
}

#[test]
fn decimal_matches_word_reference_across_conversion_thresholds() {
    let mut seed = 0x921d_795e_ef37_52a3u64;
    for size in [
        1, 2, 3, 15, 16, 17, 23, 24, 25, 31, 32, 33, 80, 129, 257, 1024,
    ] {
        let mut words = vec![u64::MAX; size];
        check(&BigUint::from_words_le(words.clone()), &reference(&words));
        for word in &mut words {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *word = seed;
        }
        check(&BigUint::from_words_le(words.clone()), &reference(&words));
        words[..size / 2].fill(0);
        check(&BigUint::from_words_le(words.clone()), &reference(&words));
    }
}

fn check(value: &BigUint, expected: &str) {
    assert_eq!(value.to_string(), expected);
    assert_eq!(value.to_str_radix(10), expected);
    let expected_be: Vec<_> = expected.bytes().map(|digit| digit - b'0').collect();
    let expected_le: Vec<_> = expected_be.iter().rev().copied().collect();
    assert_eq!(value.to_radix_be(10), expected_be);
    assert_eq!(value.to_radix_le(10), expected_le);
    let negative = Integer::from_biguint(Sign::Minus, value.clone());
    assert_eq!(negative.to_string(), format!("-{expected}"));
    assert_eq!(negative.to_str_radix(10), format!("-{expected}"));
    assert_eq!(negative.to_radix_be(10), (Sign::Minus, expected_be));
    assert_eq!(negative.to_radix_le(10), (Sign::Minus, expected_le));
    assert_eq!(
        format!("{negative:0>width$}", width = expected.len() + 3),
        format!("00-{expected}")
    );
    assert_eq!(
        format!("{value:+0width$}", width = expected.len() + 3),
        format!("+00{expected}")
    );
}

fn reference(words: &[u64]) -> String {
    let mut words = words.to_vec();
    let mut chunks = Vec::new();
    while !words.is_empty() {
        let mut remainder = 0u128;
        for word in words.iter_mut().rev() {
            let partial = (remainder << u64::BITS) | u128::from(*word);
            *word = (partial / 1_000_000_000) as u64;
            remainder = partial % 1_000_000_000;
        }
        chunks.push(remainder);
        while words.last() == Some(&0) {
            words.pop();
        }
    }

    let mut result = chunks.pop().unwrap_or(0).to_string();
    for chunk in chunks.into_iter().rev() {
        write!(result, "{chunk:09}").unwrap();
    }
    result
}

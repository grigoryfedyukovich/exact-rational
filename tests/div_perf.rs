use exact_rational::{BigUint, Integer};

#[test]
fn power_of_two_division_preserves_truncating_signs_and_word_boundaries() {
    for shift in [
        0usize, 1, 63, 64, 65, 127, 128, 129, 191, 192, 198, 512, 1025, 8191,
    ] {
        let divisor = &Integer::ONE << shift;
        let quotient = Integer::from_words_le(false, vec![u64::MAX, 0, 3]);
        let remainder = divisor.sub(&Integer::ONE);
        let dividend = (&quotient << shift).add(&remainder);

        for negative_dividend in [false, true] {
            for negative_divisor in [false, true] {
                let signed = |integer: &Integer, negative| {
                    if negative {
                        integer.negated()
                    } else {
                        integer.clone()
                    }
                };
                let a = signed(&dividend, negative_dividend);
                let b = signed(&divisor, negative_divisor);
                let q = signed(&quotient, negative_dividend ^ negative_divisor);
                let r = signed(&remainder, negative_dividend);
                assert_eq!(a.checked_div_rem(&b), Some((q.clone(), r.clone())));
                assert_eq!(a.checked_div(&b), Some(q));
                assert_eq!(a.checked_rem(&b), Some(r));
            }
        }
    }
}

#[test]
fn normalized_division_keeps_small_results_inline_and_handles_large_workspaces() {
    for (q_words, d_words) in [(1, 2), (2, 2), (2, 4), (5, 4), (32, 16), (129, 257)] {
        for high in [1, 7, 1 << 63, u64::MAX] {
            let mut digits = vec![u64::MAX; d_words];
            digits[d_words - 1] = high;
            let divisor = Integer::from_words_le(false, digits);
            let quotient = Integer::from_words_le(false, vec![u64::MAX; q_words]);
            let remainder = divisor.sub(&Integer::ONE);
            let dividend = quotient.mul(&divisor).add(&remainder);
            let (q, r) = dividend.div_rem(&divisor);
            assert_eq!(q, quotient);
            assert_eq!(r, remainder);
            assert_eq!(q.is_inline(), q_words <= 2);
            assert_eq!(r.is_inline(), d_words <= 2);
            assert_eq!(dividend.checked_div(&divisor), Some(q));
            assert_eq!(dividend.checked_rem(&divisor), Some(r));
        }
    }
}

#[test]
fn same_width_division_handles_the_transition_from_quotient_one_to_two() {
    let divisor = Integer::from_words_le(false, vec![u64::MAX; 64])
        .shr_bits(2)
        .sub(&Integer::ONE);
    let twice = divisor.add(&divisor);
    assert_eq!(
        twice.sub(&Integer::ONE).div_rem(&divisor),
        (Integer::ONE, divisor.sub(&Integer::ONE))
    );
    assert_eq!(twice.div_rem(&divisor), (Integer::from(2), Integer::ZERO));

    let adjacent = divisor.add(&Integer::ONE);
    assert_eq!(adjacent.div_rem(&divisor), (Integer::ONE, Integer::ONE));
}

#[test]
fn short_multiword_division_recomposes_and_matches_single_outputs() {
    let mut seed = 0x4bac_39be_75a1_a0e1u64;
    let mut word = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for (n, d) in [(3, 2), (3, 3), (4, 2), (4, 3), (4, 4)] {
        for high in [1, 3, 1 << 63, u64::MAX] {
            for _ in 0..64 {
                let mut divisor: Vec<_> = (0..d - 1).map(|_| word()).collect();
                divisor.push(high);
                let divisor = BigUint::from_words_le(divisor);
                let dividend = BigUint::from_words_le((0..n).map(|_| word()).collect());

                let (q, r) = dividend.div_rem(&divisor);
                assert!(r < divisor);
                assert_eq!(&q * &divisor + &r, dividend);
                assert_eq!(dividend.checked_div(&divisor), Some(q));
                assert_eq!(dividend.checked_rem(&divisor), Some(r));
            }
        }
    }
}

use exact_rational::Integer;

fn sample(words: usize, high: u64, seed: &mut u64) -> Integer {
    let mut digits = Vec::with_capacity(words);
    for _ in 1..words {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        digits.push(*seed);
    }
    digits.push(high);
    Integer::from_words_le(false, digits)
}

#[test]
fn wide_division_recovers_quotients_and_remainders_at_block_boundaries() {
    let mut seed = 0x3ec6_5b2d_c3a5_a3bd;
    for (d_words, q_words) in [
        (127, 256),
        (128, 128),
        (129, 129),
        (255, 129),
        (256, 256),
        (257, 257),
        (513, 1031),
        (2048, 2048),
    ] {
        for (high, remainder_case) in [(1, 0), (1 << 63, 1), (u64::MAX, 2)] {
            let divisor = sample(d_words, high, &mut seed);
            let quotient = sample(q_words, u64::MAX, &mut seed);
            let remainder = match remainder_case {
                0 => Integer::ZERO,
                1 => Integer::from(23),
                _ => divisor.sub(&Integer::ONE),
            };
            let dividend = divisor.mul(&quotient).add(&remainder);
            assert_eq!(
                dividend.checked_div_rem(&divisor),
                Some((quotient.clone(), remainder.clone()))
            );
            assert_eq!(dividend.checked_rem(&divisor), Some(remainder));
            assert_eq!(dividend.checked_div(&divisor), Some(quotient));
        }
    }
}

#[test]
fn wide_division_preserves_truncating_signs_for_an_all_ones_quotient() {
    let divisor = sample(257, 1, &mut 0xa407_40a1_6cc3_ba1d);
    let quotient = Integer::from_words_le(false, vec![u64::MAX; 528]);
    let remainder = divisor.sub(&Integer::ONE);
    let dividend = divisor.mul(&quotient).add(&remainder);

    for (a, b, q, r) in [
        (
            dividend.clone(),
            divisor.negated(),
            quotient.negated(),
            remainder.clone(),
        ),
        (
            dividend.negated(),
            divisor.clone(),
            quotient.negated(),
            remainder.negated(),
        ),
        (
            dividend.negated(),
            divisor.negated(),
            quotient,
            remainder.negated(),
        ),
    ] {
        assert_eq!(a.checked_div_rem(&b), Some((q.clone(), r.clone())));
        assert_eq!(a.checked_div(&b), Some(q));
        assert_eq!(a.checked_rem(&b), Some(r));
    }
}

#[test]
fn wide_division_corrects_a_block_estimate_that_is_two_too_large() {
    let block_bits = 4096usize;
    let radix = &Integer::ONE << block_bits;
    let half_radix = radix.shr_bits(1);
    let divisor = (&half_radix << block_bits).add(&radix.sub(&Integer::ONE));
    // For the leading three blocks, division by the high divisor block
    // estimates radix - 2. Including the low divisor block gives radix - 4.
    let dividend = &half_radix.mul(&radix.sub(&Integer::from(2))) << (2 * block_bits);
    let quotient = (&radix.sub(&Integer::from(4)) << block_bits).add(&Integer::from(9));
    let remainder = (&half_radix << block_bits)
        .sub(&radix.mul(&Integer::from(13)))
        .add(&Integer::from(9));
    assert_eq!(
        dividend.checked_div_rem(&divisor),
        Some((quotient, remainder))
    );
}

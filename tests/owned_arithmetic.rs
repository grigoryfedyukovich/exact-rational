use exact_rational::{BigUint as U, Integer as Z};

#[test]
fn owned_sums_normalize_and_match_borrowed_sums() {
    let mut seed = 0x3fad_128a_4db9_cfc1u64;
    let mut word = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for limbs in [0, 1, 2, 3, 4, 8, 64] {
        for right_limbs in [0, 1, 2, 3, 4, 8, 64] {
            for _ in 0..16 {
                let a = U::from_words_le((0..limbs).map(|_| word()).collect());
                let b = U::from_words_le((0..right_limbs).map(|_| word()).collect());
                let mut acc = a.clone();
                acc += &b;
                assert_eq!(acc, &a + &b);
                acc -= &b;
                assert_eq!(acc, a);
                for x in [Z::from(a.clone()), -Z::from(a.clone())] {
                    for y in [Z::from(b.clone()), -Z::from(b.clone())] {
                        let mut sum = x.clone();
                        sum += &y;
                        assert_eq!(sum, &x + &y);
                        let mut difference = x.clone();
                        difference -= &y;
                        assert_eq!(difference, &x - &y);
                        assert_eq!(x.clone() + y.clone(), &x + &y);
                        assert_eq!(x.clone() - y.clone(), &x - &y);
                        let mut zero = x.clone();
                        zero -= &x;
                        assert_eq!(zero, Z::ZERO);
                    }
                }
            }
        }
    }
}

#[test]
fn mixed_width_gcd_preserves_canonical_sign_and_zero() {
    let n = &Z::ONE << 255u32;
    for word in [0, 1, 2, 3, 17, u64::MAX] {
        let a = Z::from(word);
        let common = if word == 0 {
            n.clone()
        } else {
            Z::from(1u64 << word.trailing_zeros())
        };
        assert_eq!(n.gcd(&a), common);
        assert_eq!((-&n).gcd(&a), common);
        assert_eq!(a.gcd(&n), common);
        assert_eq!(n.magnitude().gcd(a.magnitude()), *common.magnitude());
    }
}

#[test]
fn owned_word_products_reuse_the_wide_operand() {
    for factor in [0, 1, -1, 2, i64::MIN, i64::MAX] {
        let mut words = Vec::with_capacity(4);
        words.extend([u64::MAX, 0, u64::MAX]);
        let allocation = words.as_ptr();
        let value = Z::from_words_le(true, words);
        let factor = Z::from(factor);
        let expected = &factor * &value;
        let product = &factor * value;
        assert_eq!(product, expected);
        if product.is_zero() {
            assert!(!product.is_negative());
            assert!(product.is_inline());
        } else {
            assert_eq!(product.into_words_le().1.as_ptr(), allocation);
        }
    }

    let mut words = Vec::with_capacity(4);
    words.extend([u64::MAX; 3]);
    let allocation = words.as_ptr();
    let mut product = U::from_words_le(words);
    product *= u64::MAX;
    let words = product.into_words_le();
    assert_eq!(words, [1, u64::MAX, u64::MAX, u64::MAX - 1]);
    assert_eq!(words.as_ptr(), allocation);

    let words = vec![u64::MAX, 0, 1];
    let allocation = words.as_ptr();
    let product = U::from_words_le(words) * 2u32;
    let words = product.into_words_le();
    assert_eq!(words, [u64::MAX - 1, 1, 2]);
    assert_eq!(words.as_ptr(), allocation);

    let product = U::from_words_le(vec![u64::MAX; 3]) * 2u32;
    assert_eq!(
        product.into_words_le(),
        [u64::MAX - 1, u64::MAX, u64::MAX, 1]
    );
}

#[test]
fn owned_word_quotients_reuse_wide_storage() {
    for divisor in [1u64, 3, 1u64 << 63, u64::MAX] {
        let mut words = Vec::with_capacity(8);
        words.extend([17, u64::MAX, 1, 1]);
        let allocation = words.as_ptr();
        let value = U::from_words_le(words);
        let expected = &value / divisor;
        let quotient = value / U::from(divisor);
        assert_eq!(quotient, expected);
        let words = quotient.into_words_le();
        assert_eq!(words.as_ptr(), allocation);
    }

    for divisor in [1i64, -1, 3, -3, i64::MIN, i64::MAX] {
        for negative in [false, true] {
            let words = vec![17, u64::MAX, 1, 1];
            let allocation = words.as_ptr();
            let mut value = Z::from_words_le(negative, words);
            let divisor = Z::from(divisor);
            let expected = &value / &divisor;
            value /= &divisor;
            assert_eq!(value, expected);
            let (_, words) = value.into_words_le();
            assert_eq!(words.as_ptr(), allocation);
        }
    }
}

#[test]
fn owned_word_quotients_shrink_to_canonical_inline_values() {
    let value = Z::from_words_le(true, vec![1, 0, 1]);
    let bound = Z::from(1u128 << 127);
    let quotient = value.clone() / 2u32;
    assert!(quotient.is_inline());
    assert_eq!(quotient, -&bound);
    let mut quotient = value;
    quotient /= -2i64;
    assert!(quotient.is_inline());
    assert_eq!(quotient, bound);

    let mut quotient = U::from_words_le(vec![1, 0, 1]);
    quotient /= 3u64;
    assert!(quotient.is_inline());
    assert_eq!(quotient, U::from(u128::MAX / 3));
}

#[test]
fn owned_quotient_fallback_matches_borrowed_division() {
    let value = Z::from_words_le(true, vec![17, 0, 1, 1]);
    let divisor = Z::from((1u128 << 64) + 13);
    let mut quotient = value.clone();
    quotient /= divisor.clone();
    assert_eq!(quotient, &value / &divisor);
    assert_eq!(value.clone() / divisor.clone(), &value / &divisor);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| quotient /= Z::ZERO));
    assert!(result.is_err());
    assert_eq!(quotient, &value / divisor);
}

#[test]
fn owned_shifts_match_borrowed_shifts_at_word_boundaries() {
    for words in [
        vec![],
        vec![1],
        vec![u64::MAX; 2],
        vec![0, 0, 1],
        vec![u64::MAX, u64::MAX, 1],
        vec![u64::MAX; 4],
    ] {
        for negative in [false, true] {
            let value = Z::from_words_le(negative, words.clone());
            for amount in [0, 1, 63, 64, 65, 127, 128, 129, 255, 256, 512] {
                assert_eq!(value.clone() << amount, value.shl_bits(amount));
                let mut shifted = value.clone();
                shifted >>= &amount;
                let expected = value.shr_bits(amount);
                assert_eq!(shifted, expected);
                assert_eq!(shifted.is_inline(), expected.is_inline());
            }
        }
    }
}

#[test]
fn shift_assignments_reuse_capacity_and_round_negative_values() {
    let mut words = Vec::with_capacity(6);
    words.extend([1, 0, 3, 7]);
    let allocation = words.as_ptr();
    let mut value = Z::from_words_le(true, words);
    value <<= 67;
    assert_eq!(value.with_words_le(|_, words| words.as_ptr()), allocation);
    value >>= 68;
    assert_eq!(
        value,
        Z::from_words_le(true, vec![1, 1 << 63, (1 << 63) | 1, 3])
    );
    assert_eq!(value.into_words_le().1.as_ptr(), allocation);

    let mut value = U::from_words_le(vec![0, 0, 1]);
    value >>= 1;
    assert!(value.is_inline());
    assert_eq!(value, U::from(1u128 << 127));
}

#[test]
fn clone_from_and_unsigned_bitwise_operations_reuse_wide_storage() {
    let mut words = Vec::with_capacity(6);
    words.extend([1, 2, 3]);
    let allocation = words.as_ptr();
    let mut value = U::from_words_le(words);
    let source = U::from_words_le(vec![10, 20, 30, 40]);
    value.clone_from(&source);
    assert_eq!(value, source);
    assert_eq!(value.with_words_le(|words| words.as_ptr()), allocation);

    let mask = U::from_words_le(vec![1, 0, 2, 0, 3]);
    value |= &mask;
    assert_eq!(value, &source | &mask);
    assert_eq!(value.with_words_le(|words| words.as_ptr()), allocation);
    value ^= &mask;
    assert_eq!(value, (&source | &mask) ^ &mask);
    assert_eq!(value.with_words_le(|words| words.as_ptr()), allocation);
    value &= U::from(15u8);
    assert_eq!(value, U::from(10u8));
    assert!(value.is_inline());

    let mut integer = Z::from_words_le(false, vec![1, 0, 2, 3]);
    let allocation = integer.with_words_le(|_, words| words.as_ptr());
    let negative = Z::from_words_le(true, vec![5, 0, 6]);
    integer.clone_from(&negative);
    assert_eq!(integer, negative);
    assert_eq!(integer.with_words_le(|_, words| words.as_ptr()), allocation);
    integer.clone_from(&Z::ZERO);
    assert!(integer.is_inline());
    assert!(!integer.is_negative());
}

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

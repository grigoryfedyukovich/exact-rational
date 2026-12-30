use core::cmp::Ordering;
use num_bigint::{BigInt as Z, BigUint as U};
use num_rational::Ratio;

#[test]
fn comparison_matches_cross_products_for_raw_positive_denominators() {
    let mut seed = 0x1493_af79_33dc_9c78u64;
    let mut word = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for limbs in [1, 2, 3, 4, 16, 64] {
        for _ in 0..128 {
            let mut value = || Z::from_words_le(false, (0..limbs).map(|_| word()).collect()) + 1u32;
            let (a, b, c, d) = (value(), value(), value(), value());
            for x in [a.clone(), -&a, Z::ZERO] {
                for y in [c.clone(), -&c, Z::ZERO] {
                    let lhs = Ratio::new_raw(x.clone(), b.clone());
                    let rhs = Ratio::new_raw(y.clone(), d.clone());
                    let expected = (&x * &d).cmp(&(&y * &b));
                    assert_eq!(lhs.cmp(&rhs), expected);
                    assert_eq!(rhs.cmp(&lhs), expected.reverse());
                }
            }
        }
    }
    // Near-equality forces the exact fallback beyond the leading-word bounds.
    let n = &Z::ONE << 2048u32;
    let a = Ratio::new_raw(n.clone(), &n + 1u32);
    let b = Ratio::new_raw(&n - 1u32, n);
    assert_eq!(a.cmp(&b), Ordering::Greater);
    let n = &U::ONE << 2048u32;
    let a = Ratio::new_raw(n.clone(), &n + 1u32);
    let b = Ratio::new_raw(&n - 1u32, n);
    assert_eq!(a.cmp(&b), Ordering::Greater);
}

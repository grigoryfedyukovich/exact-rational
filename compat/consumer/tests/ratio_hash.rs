use num_bigint::BigInt as Z;
use num_rational::Ratio as Q;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

fn hash<T: Hash>(value: &T) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

#[test]
fn equivalent_raw_ratios_hash_like_reduced_values() {
    let mut seed = 0x2ca5_49b1_6542_018f_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for width in [1, 2, 3, 5, 16] {
        for i in 0..64 {
            let n = Z::from_words_le(i % 2 == 1, (0..width).map(|_| next()).collect());
            let d = Z::from_words_le(false, (0..width).map(|_| next()).collect()) + 1u32;
            let q = Q::new(n.clone(), d.clone());
            let expected = hash(&q);
            let scale = Z::from_words_le(false, (0..width).map(|_| next()).collect()) + 1u32;
            for raw in [
                Q::new_raw(n.clone(), d.clone()),
                Q::new_raw(&n * &scale, &d * &scale),
                Q::new_raw(-(&n * &scale), -(&d * &scale)),
            ] {
                assert_eq!(raw, q);
                assert_eq!(hash(&raw), expected);
                let mut map = HashMap::new();
                map.insert(q.clone(), 17);
                assert_eq!(map.get(&raw), Some(&17));
            }
        }
    }
}

#[test]
fn whole_zero_and_invalid_raw_values() {
    let zero = Q::from_integer(Z::ZERO);
    for d in [Z::ZERO, Z::ONE, Z::from(-5), Z::ONE << 189usize] {
        let raw = Q::new_raw(Z::ZERO, d);
        assert_eq!(raw, zero);
        assert_eq!(hash(&raw), hash(&zero));
    }
    let q = Q::from_integer(Z::from(-17));
    let raw = Q::new_raw(Z::from(85), Z::from(-5));
    assert_eq!(q, raw);
    assert_eq!(hash(&q), hash(&raw));
    let _ = hash(&Q::new_raw(Z::ONE, Z::ZERO));
    let distinct: HashSet<_> = (1..1000)
        .map(|n| hash(&Q::new(Z::from(n), Z::from(n + 1))))
        .collect();
    assert_eq!(distinct.len(), 999);
}

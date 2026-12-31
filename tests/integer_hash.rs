use exact_rational::{BigUint, Integer};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

fn hash<T: Hash>(value: &T) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

#[test]
fn canonical_word_stream_across_storage_boundaries() {
    for bits in [0, 1, 63, 64, 65, 127, 128, 129, 192, 1024] {
        let n = &Integer::ONE << (bits as usize);
        let (neg, mut words) = n.clone().into_words_le();
        words.extend([0, 0]);
        let imported = Integer::from_words_le(neg, words);
        assert_eq!(n, imported);
        assert_eq!(hash(&n), hash(&imported));
        assert_eq!(hash(n.magnitude()), hash(imported.magnitude()));
        assert_ne!(hash(&n), hash(&(-n)));
    }
    let z = Integer::from_words_le(true, vec![0, 0, 0]);
    assert_eq!(hash(&z), hash(&Integer::ZERO));
    assert_eq!(hash(z.magnitude()), hash(&BigUint::ZERO));
    assert_eq!(
        (0..1024)
            .map(|n| hash(&Integer::from(n)))
            .collect::<HashSet<_>>()
            .len(),
        1024
    );
}

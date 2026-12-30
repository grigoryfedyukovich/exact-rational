use exact_rational::Integer;

#[test]
fn bit_queries_respect_magnitude_and_sign_extension() {
    let zero = Integer::ZERO;
    assert_eq!(zero.bits(), 0);
    assert_eq!(zero.trailing_zeros(), None);
    assert!(zero.is_even());
    assert!(!zero.bit(u64::MAX));

    let power = Integer::ONE << 192usize;
    let negative = -&power;
    for index in [0, 63, 64, 127, 128, 191] {
        assert!(!power.bit(index));
        assert!(!negative.bit(index));
    }
    assert_eq!(negative.bits(), 193);
    assert_eq!(negative.trailing_zeros(), Some(192));
    assert!(negative.bit(192));
    assert!(negative.magnitude_bit(192));
    for index in [193, 255, 256, u64::MAX] {
        assert!(negative.bit(index));
        assert!(!negative.magnitude_bit(index));
        assert!(!power.bit(index));
    }

    let negative_odd = -(&power + Integer::ONE);
    assert!(negative_odd.is_odd());
    assert!(negative_odd.bit(0));
    assert!(!negative_odd.bit(192));
    assert!(negative_odd.bit(191));
    assert!(negative_odd.bit(193));
}

#[test]
fn shifts_cross_limb_boundaries_and_round_negative_values_down() {
    let value = Integer::from(0x8020_1008_0402_0100u64);
    for amount in [0u64, 1, 7, 63, 64, 65, 127, 128, 129, 191, 192, 193] {
        let positive = &value << amount;
        let negative = -&positive;
        assert_eq!(positive.bits(), value.bits() + amount);
        assert_eq!(&positive >> amount, value);
        assert_eq!(&negative >> amount, -&value);
        assert_eq!(positive.is_inline(), positive.bits() <= 128);
        if amount != 0 {
            assert_eq!((&negative - Integer::ONE) >> amount, -&value - Integer::ONE);
        }
        let mut assigned = value.clone();
        assigned <<= amount;
        assert_eq!(assigned, positive);
        assigned >>= amount;
        assert_eq!(assigned, value);
    }

    let wide = Integer::from_words_le(true, vec![1, u64::MAX, u64::MAX]);
    assert_eq!(wide >> 64usize, -(Integer::ONE << 128usize));
    assert_eq!(Integer::from(-7).shr_bits(1), Integer::from(-4));
    assert_eq!(Integer::from(-8).shr_bits(1), Integer::from(-4));
    assert_eq!(&value >> usize::MAX, Integer::ZERO);
    assert_eq!((-value) >> usize::MAX, Integer::MINUS_ONE);
    assert_eq!(Integer::ZERO << usize::MAX, Integer::ZERO);
}

#[test]
fn bitwise_operators_follow_signed_primitive_values_and_wide_identities() {
    let primitives = [i128::MIN, -313, -128, -7, -1, 0, 1, 64, 127, i128::MAX];
    for a in primitives {
        let left = Integer::from(a);
        assert_eq!(!&left, Integer::from(!a));
        for index in [0, 1, 7, 63, 64, 126, 127, 128, u64::MAX] {
            assert_eq!(left.bit(index), a >> index.min(127) & 1 != 0);
        }
        for b in primitives {
            let right = Integer::from(b);
            assert_eq!(&left & &right, Integer::from(a & b));
            assert_eq!(&left | &right, Integer::from(a | b));
            assert_eq!(&left ^ &right, Integer::from(a ^ b));
        }
    }

    let power = Integer::ONE << 128usize;
    assert_eq!(!Integer::from(u128::MAX), -&power);
    let left = (&power << 67usize) + Integer::from(5);
    let right = -((&power << 3usize) + Integer::from(11));
    assert_eq!(!(&left & &right), !&left | !&right);
    assert_eq!(!(&left | &right), !&left & !&right);
    assert_eq!((&left ^ &right) ^ &right, left);
    for index in [0, 1, 2, 6, 64, 127, 128, 130, 131, 192, 195, 196, u64::MAX] {
        assert_eq!(
            (&left & &right).bit(index),
            left.bit(index) & right.bit(index)
        );
        assert_eq!(
            (&left | &right).bit(index),
            left.bit(index) | right.bit(index)
        );
        assert_eq!(
            (&left ^ &right).bit(index),
            left.bit(index) ^ right.bit(index)
        );
    }

    let mut assigned = left.clone();
    assigned &= &right;
    assert_eq!(assigned, &left & &right);
    assigned |= left.clone();
    assert_eq!(assigned, left);
    assigned ^= right.clone();
    assert_eq!(assigned, left ^ right);
}

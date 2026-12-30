use exact_rational::{BigUint, Integer};

#[test]
fn roots_at_power_boundaries() {
    for degree in [2, 3, 4, 5, 17, 129] {
        for root in [
            BigUint::from(2u64),
            BigUint::from(11u64),
            BigUint::ONE.shl_bits(62).add(&BigUint::from(31u64)),
            BigUint::ONE.shl_bits(139).add(&BigUint::from(53u64)),
        ] {
            let power = root.pow(degree);
            let below = power.sub(&BigUint::ONE);
            let above = power.add(&BigUint::ONE);
            assert_eq!(below.nth_root(degree), root.sub(&BigUint::ONE));
            assert_eq!(power.nth_root(degree), root);
            assert_eq!(above.nth_root(degree), root);
        }
    }
    let max = BigUint::from(u128::MAX);
    assert_eq!(max.sqrt(), BigUint::from(u64::MAX));
    assert_eq!(max.nth_root(1), max);
    assert_eq!(max.nth_root(u32::MAX), BigUint::ONE);
    assert_eq!(BigUint::ZERO.nth_root(u32::MAX), BigUint::ZERO);
    assert_eq!(BigUint::ONE.nth_root(u32::MAX), BigUint::ONE);
}

#[test]
fn signed_odd_roots_truncate_toward_zero() {
    assert_eq!(Integer::from(-26).cbrt(), Integer::from(-2));
    assert_eq!(Integer::from(-28).cbrt(), Integer::from(-3));
    assert_eq!(Integer::from(-250).nth_root(5), Integer::from(-3));
    assert_eq!(Integer::from(17).sqrt(), Integer::from(4));
    assert_eq!(Integer::from(-9).nth_root(1), Integer::from(-9));
    assert_eq!(Integer::ZERO.cbrt(), Integer::ZERO);
}

#[test]
fn invalid_root_degrees_and_negative_even_roots_panic() {
    assert!(std::panic::catch_unwind(|| BigUint::ZERO.nth_root(0)).is_err());
    assert!(std::panic::catch_unwind(|| Integer::ONE.nth_root(0)).is_err());
    assert!(std::panic::catch_unwind(|| Integer::MINUS_ONE.nth_root(4)).is_err());
    assert!(std::panic::catch_unwind(|| Integer::MINUS_ONE.sqrt()).is_err());
}

#[test]
fn float_input_truncates_and_rejects_non_finite_values() {
    assert_eq!(BigUint::from_f64(-0.9), Some(BigUint::ZERO));
    assert_eq!(BigUint::from_f64(-1.0), None);
    assert_eq!(BigUint::from_f32(-0.0), Some(BigUint::ZERO));
    assert_eq!(Integer::from_f64(-0.9), Some(Integer::ZERO));
    assert_eq!(Integer::from_f32(-17.875), Some(Integer::from(-17)));
    assert_eq!(Integer::from_f64(2.999), Some(Integer::from(2)));
    assert_eq!(Integer::from_f64(f64::from_bits(1)), Some(Integer::ZERO));
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert_eq!(Integer::from_f64(value), None);
        assert_eq!(BigUint::from_f64(value), None);
    }
    for value in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        assert_eq!(Integer::from_f32(value), None);
        assert_eq!(BigUint::from_f32(value), None);
    }
    assert_eq!(
        BigUint::from_f32(f32::MAX).unwrap().to_f32(),
        Some(f32::MAX)
    );
    assert_eq!(
        BigUint::from_f64(f64::MAX).unwrap().to_f64(),
        Some(f64::MAX)
    );
}

#[test]
fn float_output_rounds_ties_and_multilimb_sticky_bits() {
    let base = BigUint::ONE.shl_bits(180);
    let midpoint = base.add(&BigUint::ONE.shl_bits(127));
    let initial = 2f64.powi(180).to_bits();
    assert_eq!(midpoint.to_f64().unwrap().to_bits(), initial);
    assert_eq!(
        midpoint.add(&BigUint::ONE).to_f64().unwrap().to_bits(),
        initial + 1
    );
    assert_eq!(
        midpoint
            .add(&BigUint::ONE.shl_bits(128))
            .to_f64()
            .unwrap()
            .to_bits(),
        initial + 2
    );

    let base = BigUint::ONE.shl_bits(91);
    let midpoint = base.add(&BigUint::ONE.shl_bits(67));
    let initial = 2f32.powi(91).to_bits();
    assert_eq!(midpoint.to_f32().unwrap().to_bits(), initial);
    assert_eq!(
        midpoint.add(&BigUint::ONE).to_f32().unwrap().to_bits(),
        initial + 1
    );
    assert_eq!(
        midpoint
            .add(&BigUint::ONE.shl_bits(68))
            .to_f32()
            .unwrap()
            .to_bits(),
        initial + 2
    );
}

#[test]
fn float_output_rounds_at_the_overflow_boundary() {
    let max = BigUint::from_f64(f64::MAX).unwrap();
    let midpoint = max.add(&BigUint::ONE.shl_bits(970));
    assert_eq!(midpoint.sub(&BigUint::ONE).to_f64(), Some(f64::MAX));
    assert_eq!(midpoint.to_f64(), Some(f64::INFINITY));
    assert_eq!((-Integer::from(midpoint)).to_f64(), Some(f64::NEG_INFINITY));

    let max = BigUint::from_f32(f32::MAX).unwrap();
    let midpoint = max.add(&BigUint::ONE.shl_bits(103));
    assert_eq!(midpoint.sub(&BigUint::ONE).to_f32(), Some(f32::MAX));
    assert_eq!(midpoint.to_f32(), Some(f32::INFINITY));
    assert_eq!((-Integer::from(midpoint)).to_f32(), Some(f32::NEG_INFINITY));
}

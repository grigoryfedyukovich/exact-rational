#![forbid(unsafe_code)]

use exact_rational::{BigInt, BigUint};
use std::panic::catch_unwind;

#[test]
fn signed_powers_follow_floor_remainders() {
    for (base, exponent, modulus, expected) in [
        (7, 3, 13, 5),
        (-7, 3, 13, 8),
        (7, 3, -13, -8),
        (-7, 3, -13, -5),
        (-7, 2, 13, 10),
        (-7, 2, -13, -3),
        (-12, 3, 6, 0),
        (12, 3, -6, 0),
        (0, 0, -13, -12),
        (0, 0, -1, 0),
    ] {
        assert_eq!(
            BigInt::from(base).modpow(&BigInt::from(exponent), &BigInt::from(modulus)),
            BigInt::from(expected)
        );
    }
}

#[test]
fn unsigned_powers_accept_wide_exponents() {
    let exponent = (BigUint::ONE << 140usize) + BigUint::from(3u8);
    assert_eq!(
        BigUint::from(3u8).modpow(&exponent, &BigUint::from(10u8)),
        BigUint::from(7u8)
    );
    assert_eq!(
        BigUint::ZERO.modpow(&BigUint::ZERO, &BigUint::from(2u8)),
        BigUint::ONE
    );
    assert_eq!(
        BigUint::ZERO.modpow(&BigUint::ZERO, &BigUint::ONE),
        BigUint::ZERO
    );
}

#[test]
fn signed_inverses_match_upstream_sign_and_unit_moduli() {
    for (base, modulus, expected) in [
        (2, 11, Some(6)),
        (-2, 11, Some(5)),
        (2, -11, Some(-5)),
        (-2, -11, Some(-6)),
        (2, 8, None),
        (0, 11, None),
        (0, 1, Some(0)),
        (0, -1, Some(-1)),
        (2, 1, Some(0)),
        (-2, 1, Some(1)),
        (2, -1, Some(-1)),
        (-2, -1, Some(0)),
    ] {
        assert_eq!(
            BigInt::from(base).modinv(&BigInt::from(modulus)),
            expected.map(BigInt::from)
        );
    }
}

#[test]
fn unsigned_inverses_handle_wide_moduli_and_common_factors() {
    let two = BigUint::from(2u8);
    let even = BigUint::ONE << 140usize;
    assert_eq!(two.modinv(&even), None);
    assert_eq!(
        two.modinv(&(&even + &BigUint::ONE)),
        Some((BigUint::ONE << 139usize) + BigUint::ONE)
    );
    assert_eq!(BigUint::ZERO.modinv(&BigUint::ONE), Some(BigUint::ZERO));
}

#[test]
fn invalid_modular_arguments_panic() {
    assert!(catch_unwind(|| BigInt::ONE.modpow(&BigInt::MINUS_ONE, &BigInt::ONE)).is_err());
    assert!(catch_unwind(|| BigInt::ONE.modpow(&BigInt::ZERO, &BigInt::ZERO)).is_err());
    assert!(catch_unwind(|| BigUint::ONE.modpow(&BigUint::ZERO, &BigUint::ZERO)).is_err());
    assert!(catch_unwind(|| BigInt::ONE.modinv(&BigInt::ZERO)).is_err());
    assert!(catch_unwind(|| BigUint::ONE.modinv(&BigUint::ZERO)).is_err());
}

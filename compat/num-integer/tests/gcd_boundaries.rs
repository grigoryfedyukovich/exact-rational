use num_integer::gcd;

fn reference_gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[test]
fn width_boundaries_match_euclid() {
    let mut values = vec![0, 1, 2, 3, u128::MAX - 1, u128::MAX];
    for width in [8, 16, 32, 63, 64, 65, 96, 127] {
        let boundary = 1u128 << width;
        values.extend([boundary - 1, boundary, boundary + 1]);
    }

    for &a in &values {
        for &b in &values {
            assert_eq!(gcd(a, b), reference_gcd(a, b), "{a:#x}, {b:#x}");
        }
    }
}

#[test]
fn mixed_width_and_shared_factors_match_euclid() {
    let mut state = 0x65aa_cf04_029c_179b_u64;
    let mut next_word = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for shift in 0..128 {
        for _ in 0..64 {
            let a = (u128::from(next_word()) << 64) | u128::from(next_word());
            let b = (u128::from(next_word()) << 64) | u128::from(next_word());
            for (a, b) in [(a << shift, b << shift), (a, b >> 64), (a >> 64, b)] {
                assert_eq!(gcd(a, b), reference_gcd(a, b), "{a:#x}, {b:#x}");
            }

            let (a, b) = (a as u64, b as u64);
            assert_eq!(
                u128::from(gcd(a, b)),
                reference_gcd(u128::from(a), u128::from(b))
            );
        }
    }
}

#[test]
fn signed_wide_magnitudes_match_euclid() {
    let values = [
        i128::MIN,
        i128::MIN + 1,
        -(1 << 96),
        -(1 << 64) - 1,
        -(1 << 63),
        -6,
        -1,
        0,
        1,
        6,
        (1 << 63) - 1,
        (1 << 64) + 1,
        1 << 96,
        i128::MAX,
    ];
    for a in values {
        for b in values {
            let expected = reference_gcd(a.unsigned_abs(), b.unsigned_abs());
            // Existing overflow tests cover the pairs whose gcd cannot fit in i128.
            if expected <= i128::MAX as u128 {
                assert_eq!(gcd(a, b), expected as i128, "{a}, {b}");
            }
        }
    }
}

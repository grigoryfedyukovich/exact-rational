#![forbid(unsafe_code)]
//! Compare wide division and decimal conversion against upstream num-bigint.

use exact_rational::{BigUint, Integer};
use num_bigint::{BigInt as RefInt, BigUint as RefUint, Sign};
use num_integer::Integer as _;

const SEED: u64 = 0x7f4a_7c15_9e37_79b9;
const WORD_BITS: usize = u64::BITS as usize;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn from_words(words: &[u64]) -> RefUint {
    let bytes: Vec<_> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    RefUint::from_bytes_le(&bytes)
}

fn dense(bits: usize, seed: &mut u64) -> RefUint {
    let mut words: Vec<_> = (0..bits.div_ceil(WORD_BITS)).map(|_| next(seed)).collect();
    let high_bit = 1 << ((bits - 1) % WORD_BITS);
    let top = words.last_mut().unwrap();
    *top = (*top & (high_bit - 1)) | high_bit;
    from_words(&words)
}

fn pow2(bits: usize) -> RefUint {
    RefUint::from(1u8) << bits
}

fn sparse(bits: usize) -> RefUint {
    pow2(bits - 1) | pow2(bits / 3) | RefUint::from(37u8)
}

fn compare_unsigned(actual: &BigUint, expected: &RefUint, case: &str, output: &str) {
    assert!(
        actual.with_words_le(|words| words.iter().copied().eq(expected.iter_u64_digits())),
        "{case} {output} differs (actual {} bits, reference {} bits)",
        actual.bits(),
        expected.bits(),
    );
}

fn compare_signed(actual: &Integer, expected: &RefInt, case: &str, output: &str) {
    assert!(
        actual.with_words_le(|negative, words| {
            negative == (expected.sign() == Sign::Minus)
                && words
                    .iter()
                    .copied()
                    .eq(expected.magnitude().iter_u64_digits())
        }),
        "{case} {output} differs (actual {} bits, reference {} bits)",
        actual.bits(),
        expected.bits(),
    );
}

fn unsigned_division(case: &str, a: &RefUint, b: &RefUint) {
    let (q, r) = a.div_rem(b);
    let a = BigUint::from_words_le(a.to_u64_digits());
    let b = BigUint::from_words_le(b.to_u64_digits());
    let (actual_q, actual_r) = a.checked_div_rem(&b).unwrap();
    compare_unsigned(&actual_q, &q, case, "combined quotient");
    compare_unsigned(&actual_r, &r, case, "combined remainder");
    compare_unsigned(&a.checked_div(&b).unwrap(), &q, case, "quotient only");
    compare_unsigned(&a.checked_rem(&b).unwrap(), &r, case, "remainder only");
}

fn signed_division(case: &str, a: &RefInt, b: &RefInt) {
    let (q, r) = a.div_rem(b);
    let a = Integer::from_words_le(a.sign() == Sign::Minus, a.magnitude().to_u64_digits());
    let b = Integer::from_words_le(b.sign() == Sign::Minus, b.magnitude().to_u64_digits());
    let (actual_q, actual_r) = a.checked_div_rem(&b).unwrap();
    compare_signed(&actual_q, &q, case, "combined quotient");
    compare_signed(&actual_r, &r, case, "combined remainder");
    compare_signed(&a.checked_div(&b).unwrap(), &q, case, "quotient only");
    compare_signed(&a.checked_rem(&b).unwrap(), &r, case, "remainder only");
}

fn thresholds(seed: &mut u64) -> usize {
    let mut count = 0;
    for words in [127, 128, 129, 159, 160, 161, 255, 256, 257, 511, 512, 513] {
        for extra in [127, 128, 129, words + 1] {
            for high_bits in [1, 63, 64] {
                let divisor_bits = (words - 1) * WORD_BITS + high_bits;
                // A narrow leading word exercises normalization without a carry
                // for the first dividend, and with a carry for the second.
                for dividend_bits in [
                    divisor_bits + extra * WORD_BITS,
                    (words + extra) * WORD_BITS,
                ] {
                    let a = dense(dividend_bits, seed);
                    let b = dense(divisor_bits, seed);
                    unsigned_division(&format!("threshold {dividend_bits}/{divisor_bits}"), &a, &b);
                    count += 1;
                }
            }
        }
    }
    count
}

fn constructed(seed: &mut u64) -> (usize, usize) {
    let one = RefUint::from(1u8);
    let all_ones = |bits| pow2(bits) - &one;
    let mut unsigned_count = 0;
    let mut signed_count = 0;
    for (case, b, q) in [
        ("dense", dense(16_385, seed), dense(17_031, seed)),
        ("long runs", all_ones(16_320), all_ones(24_640)),
        ("sparse", sparse(17_089), sparse(43_177)),
        ("unequal", dense(8_193, seed), all_ones(61_441)),
    ] {
        let product = &b * &q;
        for (offset, a) in [
            ("below", &product - &one),
            ("exact", product.clone()),
            ("above", &product + &one),
        ] {
            unsigned_division(&format!("{case} {offset}"), &a, &b);
            unsigned_count += 1;
            for lhs in [Sign::Plus, Sign::Minus] {
                for rhs in [Sign::Plus, Sign::Minus] {
                    signed_division(
                        &format!("{case} {offset} signs {lhs:?}/{rhs:?}"),
                        &RefInt::from_biguint(lhs, a.clone()),
                        &RefInt::from_biguint(rhs, b.clone()),
                    );
                    signed_count += 1;
                }
            }
        }
    }
    (unsigned_count, signed_count)
}

fn corrections() -> usize {
    // In the 3-by-2 block division, D = H*B + L with H = B/2 and L = B-1.
    // A dividend of E*H*B gives estimate E and leaves the product E*L to
    // subtract. The selected E values require one and two corrections.
    let half_bits = 64 * WORD_BITS;
    let radix = pow2(half_bits);
    let high = &radix >> 1usize;
    let one = RefUint::from(1u8);
    let low = &radix - &one;
    let divisor = (&high << half_bits) + &low;
    let mut count = 0;
    for (estimate, corrections) in [(&radix >> 2usize, 1u8), (low.clone(), 2)] {
        let probe = (&estimate * &high) << half_bits;
        assert_eq!(&probe / &divisor, &estimate - RefUint::from(corrections));
        // Append a full divisor-width block to select the recursive algorithm.
        let dividend = (&probe << (2 * half_bits)) + &low;
        unsigned_division(
            &format!("estimate correction {corrections}"),
            &dividend,
            &divisor,
        );
        count += 1;
    }

    // Equal high blocks cap the estimate at B-1. The middle block controls
    // whether computing the partial remainder produces a carry.
    for (middle, carry) in [(one.clone(), false), (&low - &one, true)] {
        assert_eq!(&middle + &high >= radix, carry);
        let probe = (&high << (2 * half_bits)) + (middle << half_bits);
        let dividend = (probe << (2 * half_bits)) + &low;
        unsigned_division(
            &format!("capped estimate carry={carry}"),
            &dividend,
            &divisor,
        );
        count += 1;
    }
    count
}

fn wide(seed: &mut u64) -> usize {
    let mut count = 0;
    for (a, b) in [
        (dense(262_144, seed), dense(131_073, seed)),
        (sparse(262_144), dense(8_257, seed)),
        (dense(262_144, seed), sparse(261_937)),
        (dense(1_048_576, seed), dense(524_289, seed)),
        (sparse(1_048_576), dense(16_385, seed)),
    ] {
        assert_ne!(a, b);
        unsigned_division(&format!("wide {}/{} bits", a.bits(), b.bits()), &a, &b);
        count += 1;
    }
    count
}

fn decimal_case(case: &str, value: &RefUint) {
    let expected = value.to_string();
    let unsigned = BigUint::from_words_le(value.to_u64_digits());
    assert!(unsigned.to_string() == expected, "{case} unsigned display");
    compare_unsigned(
        &expected.parse().unwrap(),
        value,
        case,
        "unsigned decimal parse",
    );

    let signed = Integer::from_words_le(true, value.to_u64_digits());
    let signed_ref = RefInt::from_biguint(Sign::Minus, value.clone());
    let signed_expected = signed_ref.to_string();
    assert!(
        signed.to_string() == signed_expected,
        "{case} signed display"
    );
    compare_signed(
        &signed_expected.parse().unwrap(),
        &signed_ref,
        case,
        "signed decimal parse",
    );

    let digits = value.to_radix_be(10);
    assert!(
        unsigned.to_radix_be(10) == digits,
        "{case} big-endian decimal digits"
    );
    assert!(
        unsigned
            .to_radix_le(10)
            .into_iter()
            .eq(digits.into_iter().rev()),
        "{case} little-endian decimal digits"
    );
}

fn decimals() -> usize {
    let one = RefUint::from(1u8);
    let mut count = 0;
    for exponent in [19u32, 38, 608, 1_216, 9_728] {
        let power = RefUint::from(10u8).pow(exponent);
        for (offset, value) in [
            ("below", &power - &one),
            ("exact", power.clone()),
            ("above", &power + &one),
        ] {
            decimal_case(&format!("decimal power {exponent} {offset}"), &value);
            count += 1;
        }
    }
    for bits in [262_144, 1_048_576] {
        decimal_case(&format!("sparse decimal {bits} bits"), &sparse(bits));
        count += 1;
    }
    count
}

fn main() {
    let mut seed = SEED;
    let thresholds = thresholds(&mut seed);
    let (constructed, signed) = constructed(&mut seed);
    let corrections = corrections();
    let wide = wide(&mut seed);
    let decimals = decimals();

    assert_eq!(
        (thresholds, constructed, signed, corrections, wide, decimals),
        (288, 12, 48, 4, 5, 17)
    );
    println!("seed: {SEED:#018x}");
    println!(
        "division cases: {thresholds} thresholds, {constructed} constructed, {signed} signed, {corrections} estimate corrections, {wide} wide"
    );
    println!("decimal cases: {decimals}");
}

#![forbid(unsafe_code)]
//! Compare modular arithmetic and conversion error payloads with num-bigint 0.5.1.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::panic::{self, UnwindSafe};

use exact_rational::{BigUint, Integer};
use num_bigint::{BigInt as RefInt, BigUint as RefUint, Sign};

const SEED: u64 = 0x61cf_03b2_5106_96d5;

#[derive(Default)]
struct Checks(BTreeMap<&'static str, usize>);

impl Checks {
    #[track_caller]
    fn equal<T: Debug + PartialEq>(
        &mut self,
        category: &'static str,
        actual: T,
        expected: T,
        input: impl Debug,
    ) {
        assert_eq!(
            actual, expected,
            "{category} with {input:?}, seed {SEED:#018x}"
        );
        *self.0.entry(category).or_default() += 1;
    }

    #[track_caller]
    fn failed_conversion<T: Debug + PartialEq, E: Debug + PartialEq>(
        &mut self,
        category: &'static str,
        actual: Result<T, E>,
        expected: Result<T, E>,
        input: impl Debug,
    ) {
        assert!(expected.is_err(), "reference accepted {input:?}");
        self.equal(category, actual, expected, input);
    }
}

fn uint(value: &RefUint) -> BigUint {
    BigUint::from_words_le(value.to_u64_digits())
}

fn int(value: &RefInt) -> Integer {
    Integer::from_words_le(
        value.sign() == Sign::Minus,
        value.magnitude().to_u64_digits(),
    )
}

fn signed_words(value: Integer) -> (bool, Vec<u64>) {
    (value.is_negative(), value.to_u64_digits().1)
}

fn reference_signed_words(value: RefInt) -> (bool, Vec<u64>) {
    (
        value.sign() == Sign::Minus,
        value.magnitude().to_u64_digits(),
    )
}

fn unsigned_case(checks: &mut Checks, base: &RefUint, modulus: &RefUint, exponents: &[RefUint]) {
    let subject = uint(base);
    let subject_modulus = uint(modulus);
    checks.equal(
        "BigUint::modinv",
        subject
            .modinv(&subject_modulus)
            .map(|value| value.to_u64_digits()),
        base.modinv(modulus).map(|value| value.to_u64_digits()),
        (base, modulus),
    );
    for exponent in exponents {
        checks.equal(
            "BigUint::modpow",
            subject
                .modpow(&uint(exponent), &subject_modulus)
                .to_u64_digits(),
            base.modpow(exponent, modulus).to_u64_digits(),
            (base, exponent, modulus),
        );
    }
}

fn signed_case(checks: &mut Checks, base: &RefInt, modulus: &RefInt, exponents: &[RefInt]) {
    let subject = int(base);
    let subject_modulus = int(modulus);
    checks.equal(
        "Integer::modinv",
        subject.modinv(&subject_modulus).map(signed_words),
        base.modinv(modulus).map(reference_signed_words),
        (base, modulus),
    );
    for exponent in exponents {
        checks.equal(
            "Integer::modpow",
            signed_words(subject.modpow(&int(exponent), &subject_modulus)),
            reference_signed_words(base.modpow(exponent, modulus)),
            (base, exponent, modulus),
        );
    }
}

fn modular_case(checks: &mut Checks, base: &RefUint, modulus: &RefUint, exponents: &[RefUint]) {
    unsigned_case(checks, base, modulus, exponents);
    let exponents: Vec<_> = exponents.iter().cloned().map(RefInt::from).collect();
    let positive_base = RefInt::from(base.clone());
    let positive_modulus = RefInt::from(modulus.clone());
    let negative_modulus = -&positive_modulus;
    for modulus in [&positive_modulus, &negative_modulus] {
        signed_case(checks, &positive_base, modulus, &exponents);
        if *base != RefUint::ZERO {
            signed_case(checks, &-&positive_base, modulus, &exponents);
        }
    }
}

fn random_uint(seed: &mut u64, words: usize) -> RefUint {
    let bytes: Vec<_> = (0..words)
        .flat_map(|_| {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            seed.to_le_bytes()
        })
        .collect();
    RefUint::from_bytes_le(&bytes)
}

fn modular_arithmetic(checks: &mut Checks) {
    let exponents: Vec<_> = (0u8..=9).map(RefUint::from).collect();
    for base in 0u8..=16 {
        for modulus in 1u8..=16 {
            modular_case(checks, &base.into(), &modulus.into(), &exponents);
        }
    }

    let mut seed = SEED;
    let one = RefUint::from(1u8);
    let sparse = (&one << 257usize) | (&one << 127usize);
    let exponents = [
        RefUint::ZERO,
        one.clone(),
        RefUint::from(2u8),
        RefUint::from(3u8),
        sparse.clone(),
        sparse | &one,
    ];
    for words in [2, 3, 4, 6, 9] {
        let dense = random_uint(&mut seed, words) | (&one << (64 * words - 1));
        for modulus in [&dense | &one, (&dense >> 1usize) << 1usize] {
            let larger = random_uint(&mut seed, words + 2);
            let random_exponent = random_uint(&mut seed, 3);
            for base in [
                RefUint::ZERO,
                one.clone(),
                &modulus - &one,
                modulus.clone(),
                &modulus + &one,
            ] {
                modular_case(checks, &base, &modulus, &exponents);
            }
            let mut wide_exponents = exponents.to_vec();
            wide_exponents.push(random_exponent);
            modular_case(checks, &larger, &modulus, &wide_exponents);
        }
    }
}

fn panic_behavior(checks: &mut Checks) {
    fn panics<T>(call: impl FnOnce() -> T + UnwindSafe) -> bool {
        panic::catch_unwind(call).is_err()
    }

    let zero = Integer::ZERO;
    let one = Integer::ONE;
    let negative = -&one;
    let ref_zero = RefInt::ZERO;
    let ref_one = RefInt::from(1u8);
    let ref_negative = -&ref_one;
    let uzero = BigUint::ZERO;
    let uone = BigUint::ONE;
    let ref_uzero = RefUint::ZERO;
    let ref_uone = RefUint::from(1u8);

    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let outcomes = [
        (
            "Integer::modpow panics",
            "zero modulus",
            panics(|| one.modpow(&zero, &zero)),
            panics(|| ref_one.modpow(&ref_zero, &ref_zero)),
        ),
        (
            "Integer::modpow panics",
            "negative exponent",
            panics(|| zero.modpow(&negative, &one)),
            panics(|| ref_zero.modpow(&ref_negative, &ref_one)),
        ),
        (
            "Integer::modinv panics",
            "zero modulus",
            panics(|| one.modinv(&zero)),
            panics(|| ref_one.modinv(&ref_zero)),
        ),
        (
            "BigUint::modpow panics",
            "zero modulus",
            panics(|| uone.modpow(&uzero, &uzero)),
            panics(|| ref_uone.modpow(&ref_uzero, &ref_uzero)),
        ),
        (
            "BigUint::modinv panics",
            "zero modulus",
            panics(|| uone.modinv(&uzero)),
            panics(|| ref_uone.modinv(&ref_uzero)),
        ),
    ];
    panic::set_hook(hook);
    for (category, input, actual, expected) in outcomes {
        assert!(expected, "reference {category} with {input}");
        checks.equal(category, actual, expected, input);
    }
}

fn conversion_errors(checks: &mut Checks) {
    let wide_unsigned = (RefUint::from(1u8) << 191usize) | RefUint::from(37u8);
    let wide_signed = -RefInt::from(wide_unsigned.clone());
    let one = RefInt::from(1u8);

    macro_rules! primitive_errors {
        ($($primitive:ty),+ $(,)?) => {$(
            let below_min = RefInt::from(<$primitive>::MIN) - &one;
            let above_max = RefInt::from(<$primitive>::MAX) + &one;
            for value in [&below_min, &above_max, &wide_signed] {
                let subject = int(value);
                let input = (stringify!($primitive), value);
                checks.failed_conversion(
                    "Integer owned conversion error",
                    <$primitive>::try_from(subject.clone())
                        .map_err(|error| signed_words(error.into_original())),
                    <$primitive>::try_from(value.clone())
                        .map_err(|error| reference_signed_words(error.into_original())),
                    input,
                );
                checks.failed_conversion(
                    "Integer borrowed conversion error",
                    <$primitive>::try_from(&subject).map_err(|error| error.into_original()),
                    <$primitive>::try_from(value).map_err(|error| error.into_original()),
                    input,
                );
            }
            for value in [&RefUint::try_from(above_max).unwrap(), &wide_unsigned] {
                let subject = uint(value);
                let input = (stringify!($primitive), value);
                checks.failed_conversion(
                    "BigUint owned conversion error",
                    <$primitive>::try_from(subject.clone())
                        .map_err(|error| error.into_original().to_u64_digits()),
                    <$primitive>::try_from(value.clone())
                        .map_err(|error| error.into_original().to_u64_digits()),
                    input,
                );
                checks.failed_conversion(
                    "BigUint borrowed conversion error",
                    <$primitive>::try_from(&subject).map_err(|error| error.into_original()),
                    <$primitive>::try_from(value).map_err(|error| error.into_original()),
                    input,
                );
            }
        )+};
    }

    for value in [
        RefInt::from(-1),
        RefInt::from(i128::MIN),
        wide_signed.clone(),
    ] {
        let subject = int(&value);
        checks.failed_conversion(
            "Integer owned conversion error",
            BigUint::try_from(subject.clone())
                .map(|value| value.to_u64_digits())
                .map_err(|error| signed_words(error.into_original())),
            RefUint::try_from(value.clone())
                .map(|value| value.to_u64_digits())
                .map_err(|error| reference_signed_words(error.into_original())),
            ("BigUint", &value),
        );
        checks.failed_conversion(
            "Integer borrowed conversion error",
            BigUint::try_from(&subject)
                .map(|value| value.to_u64_digits())
                .map_err(|error| error.into_original()),
            RefUint::try_from(&value)
                .map(|value| value.to_u64_digits())
                .map_err(|error| error.into_original()),
            ("BigUint", &value),
        );
    }
    primitive_errors!(
        i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
    );
}

fn parse_diagnostics(checks: &mut Checks) {
    use num_traits::{Num, Signed};
    // Exhaust all strings of length 0 through 4 over signs, separators,
    // digits, case boundaries, whitespace and a non-ASCII decimal digit.
    let symbols = ['+', '-', '_', '0', '1', '9', 'F', 'z', ' ', '１'];
    for len in 0..=4 {
        for mut code in 0..symbols.len().pow(len) {
            let mut input = String::new();
            for _ in 0..len {
                input.push(symbols[code % symbols.len()]);
                code /= symbols.len();
            }
            for radix in 2..=36 {
                let x = Integer::from_str_radix(&input, radix);
                let reference = RefInt::from_str_radix(&input, radix);
                checks.equal(
                    "Integer parse, diagnostic and sign",
                    x.map(|n| (signed_words(n.signum()), signed_words(n)))
                        .map_err(|e| (e.to_string(), format!("{e:?}"))),
                    reference
                        .map(|n| {
                            (
                                reference_signed_words(n.signum()),
                                reference_signed_words(n),
                            )
                        })
                        .map_err(|e| (e.to_string(), format!("{e:?}"))),
                    (&input, radix),
                );
                checks.equal(
                    "BigUint parse and diagnostic",
                    BigUint::from_str_radix(&input, radix)
                        .map(|n| n.to_u64_digits())
                        .map_err(|e| (e.to_string(), format!("{e:?}"))),
                    RefUint::from_str_radix(&input, radix)
                        .map(|n| n.to_u64_digits())
                        .map_err(|e| (e.to_string(), format!("{e:?}"))),
                    (&input, radix),
                );
            }
        }
    }
}

fn main() {
    let mut checks = Checks::default();
    parse_diagnostics(&mut checks);
    modular_arithmetic(&mut checks);
    panic_behavior(&mut checks);
    conversion_errors(&mut checks);
    println!("num-bigint 0.5.1 compatibility seed {SEED:#018x}");
    for (category, count) in &checks.0 {
        println!("{category}: {count}");
    }
    println!("Total: {}", checks.0.values().sum::<usize>());
}

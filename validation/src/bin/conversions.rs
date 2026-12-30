#![forbid(unsafe_code)]
//! Differential checks of the integer APIs against num-bigint 0.5.1.

use std::collections::BTreeMap;
use std::fmt::Debug;

use exact_rational::{BigUint as U, Integer as Z, Sign};
use num_bigint::{BigInt as RefZ, BigUint as RefU, Sign as RefSign};
use num_integer::Integer as _;
use num_traits::{CheckedDiv, CheckedSub, FromPrimitive, Num, ToPrimitive};

const SEED: u64 = 0x86e8_efa1_d14a_935d;

struct Checks(BTreeMap<&'static str, usize>);

impl Checks {
    #[track_caller]
    fn equal<T: Debug + PartialEq>(
        &mut self,
        group: &'static str,
        actual: T,
        expected: T,
        case: impl Debug,
    ) {
        assert_eq!(actual, expected, "{group} case {case:?}, seed {SEED:#018x}");
        *self.0.entry(group).or_default() += 1;
    }

    #[track_caller]
    fn unsigned(&mut self, group: &'static str, actual: &U, expected: &RefU, case: impl Debug) {
        self.equal(
            group,
            actual.to_u64_digits(),
            expected.to_u64_digits(),
            case,
        );
    }

    #[track_caller]
    fn signed(&mut self, group: &'static str, actual: &Z, expected: &RefZ, case: impl Debug) {
        self.equal(group, signed_digits(actual), expected.to_u64_digits(), case);
    }
}

fn signed_digits(value: &Z) -> (RefSign, Vec<u64>) {
    let (sign, digits) = value.to_u64_digits();
    (reference_sign(sign), digits)
}

fn reference_sign(sign: Sign) -> RefSign {
    match sign {
        Sign::NoSign => RefSign::NoSign,
        Sign::Plus => RefSign::Plus,
        Sign::Minus => RefSign::Minus,
    }
}

fn mapped_sign<T>((sign, value): (Sign, T)) -> (RefSign, T) {
    (reference_sign(sign), value)
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn words(&mut self, len: usize) -> Vec<u64> {
        (0..len).map(|_| self.next()).collect()
    }
}

fn reference_from_words(words: &[u64]) -> RefU {
    let digits = words
        .iter()
        .flat_map(|&word| [word as u32, (word >> 32) as u32])
        .collect();
    RefU::new(digits)
}

fn subject_from_reference(value: &RefU) -> U {
    U::from_words_le(value.to_u64_digits())
}

fn root_case(checks: &mut Checks, value: &RefU, degree: u32) {
    let input = subject_from_reference(value);
    let case = (value, degree);
    let expected = value.nth_root(degree);
    checks.unsigned("roots", &input.nth_root(degree), &expected, case);
    let signed = Z::from(input.clone());
    let signed_ref = RefZ::from(value.clone());
    checks.signed(
        "roots",
        &signed.nth_root(degree),
        &signed_ref.nth_root(degree),
        case,
    );
    if degree % 2 == 1 {
        checks.signed(
            "roots",
            &(-&signed).nth_root(degree),
            &(-&signed_ref).nth_root(degree),
            case,
        );
    }
    if degree == 2 {
        checks.unsigned("roots", &input.sqrt(), &expected, case);
        checks.signed("roots", &signed.sqrt(), &signed_ref.sqrt(), case);
    }
    if degree == 3 {
        checks.unsigned("roots", &input.cbrt(), &expected, case);
        checks.signed("roots", &(-signed).cbrt(), &(-signed_ref).cbrt(), case);
    }
}

fn roots(checks: &mut Checks, rng: &mut Rng) {
    for value in [
        0u128,
        1,
        2,
        3,
        8,
        9,
        u64::MAX as u128,
        1u128 << 127,
        u128::MAX,
    ] {
        for degree in [1, 2, 3, 5, 31, 64, 127, 128, 129, 1023, u32::MAX] {
            root_case(checks, &RefU::from(value), degree);
        }
    }
    let one = RefU::from(1u8);
    for base in [2u64, 3, 7, 255, 256, 257, u32::MAX.into(), u64::MAX] {
        for degree in [2, 3, 5, 17, 31, 127, 256, 513] {
            if base.ilog2() * degree > 5000 {
                continue;
            }
            let power = RefU::from(base).pow(degree);
            for value in [&power - &one, power.clone(), &power + &one] {
                root_case(checks, &value, degree);
            }
        }
    }
    for len in [2, 3, 4, 7, 8, 15, 31, 32, 64, 127] {
        for _ in 0..4 {
            let value = reference_from_words(&rng.words(len));
            for degree in [2, 3, 4, 7, 19, 129, 257, 65537, u32::MAX] {
                root_case(checks, &value, degree);
            }
        }
    }
    // Invalid degree and imaginary roots must panic. Keep expected panic output quiet.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let unsigned_zero = std::panic::catch_unwind(|| U::ONE.nth_root(0)).is_err();
    let signed_zero = std::panic::catch_unwind(|| Z::ONE.nth_root(0)).is_err();
    let imaginary = std::panic::catch_unwind(|| Z::from(-9).nth_root(2)).is_err();
    let imaginary_square = std::panic::catch_unwind(|| Z::from(-9).sqrt()).is_err();
    std::panic::set_hook(hook);
    for (case, panicked) in [
        ("unsigned degree 0", unsigned_zero),
        ("signed degree 0", signed_zero),
        ("signed even degree", imaginary),
        ("negative sqrt", imaginary_square),
    ] {
        checks.equal("roots", panicked, true, case);
    }
}

fn float_output_case(checks: &mut Checks, value: &RefU) {
    let unsigned = subject_from_reference(value);
    checks.equal(
        "float output",
        unsigned.to_f32().map(f32::to_bits),
        value.to_f32().map(f32::to_bits),
        ("u32", value),
    );
    checks.equal(
        "float output",
        unsigned.to_f64().map(f64::to_bits),
        value.to_f64().map(f64::to_bits),
        ("u64", value),
    );
    for sign in [Sign::Plus, Sign::Minus] {
        let actual = Z::from_biguint(sign, unsigned.clone());
        let expected = RefZ::from_biguint(reference_sign(sign), value.clone());
        checks.equal(
            "float output",
            actual.to_f32().map(f32::to_bits),
            expected.to_f32().map(f32::to_bits),
            ("i32", sign, value),
        );
        checks.equal(
            "float output",
            actual.to_f64().map(f64::to_bits),
            expected.to_f64().map(f64::to_bits),
            ("i64", sign, value),
        );
    }
}

fn float_input_f32(checks: &mut Checks, bits: u32) {
    let value = f32::from_bits(bits);
    checks.equal(
        "float input",
        U::from_f32(value).map(|n| n.to_u64_digits()),
        RefU::from_f32(value).map(|n| n.to_u64_digits()),
        ("f32 unsigned", bits),
    );
    checks.equal(
        "float input",
        Z::from_f32(value).as_ref().map(signed_digits),
        RefZ::from_f32(value).map(|n| n.to_u64_digits()),
        ("f32 signed", bits),
    );
}

fn float_input_f64(checks: &mut Checks, bits: u64) {
    let value = f64::from_bits(bits);
    checks.equal(
        "float input",
        U::from_f64(value).map(|n| n.to_u64_digits()),
        RefU::from_f64(value).map(|n| n.to_u64_digits()),
        ("f64 unsigned", bits),
    );
    checks.equal(
        "float input",
        Z::from_f64(value).as_ref().map(signed_digits),
        RefZ::from_f64(value).map(|n| n.to_u64_digits()),
        ("f64 signed", bits),
    );
}

fn floats(checks: &mut Checks, rng: &mut Rng) {
    let one = RefU::from(1u8);
    float_output_case(checks, &RefU::from(0u8));
    for (precision, largest_exponent) in [(24usize, 127usize), (53, 1023)] {
        // All exponents from the first inexact integer through overflow. Include
        // even and odd ties and a significand carry to the next binade.
        for exponent in precision..=largest_exponent {
            let shift = exponent - precision + 1;
            let half_ulp = &one << (shift - 1);
            for significand in [
                1u64 << (precision - 1),
                (1u64 << (precision - 1)) + 1,
                (1u64 << precision) - 1,
            ] {
                let midpoint = (RefU::from(significand) << shift) + &half_ulp;
                for value in [&midpoint - &one, midpoint.clone(), &midpoint + &one] {
                    float_output_case(checks, &value);
                }
            }
        }
        let boundary = &one << (largest_exponent + 1);
        float_output_case(checks, &boundary);
        float_output_case(checks, &(&boundary * &boundary));
    }
    // Sweep exponent fields of both formats, including denormal and special
    // classes, with zero, smallest, random and largest fraction fields.
    for exponent in 0..=0xffu32 {
        for fraction in [0, 1, rng.next() as u32 & 0x7f_ffff, 0x7f_ffff] {
            let bits = (exponent << 23) | fraction;
            float_input_f32(checks, bits);
            float_input_f32(checks, bits | (1 << 31));
        }
    }
    for exponent in 0..=0x7ffu64 {
        let mask = (1u64 << 52) - 1;
        for fraction in [0, 1, rng.next() & mask, mask] {
            let bits = (exponent << 52) | fraction;
            float_input_f64(checks, bits);
            float_input_f64(checks, bits | (1 << 63));
        }
    }
    for len in 0..=20 {
        for _ in 0..40 {
            float_output_case(checks, &reference_from_words(&rng.words(len)));
        }
    }
}

fn text_case(checks: &mut Checks, input: &str, radix: u32) {
    let case = (input, radix);
    let unsigned = RefU::from_str_radix(input, radix)
        .ok()
        .map(|n| n.to_u64_digits());
    let signed = RefZ::from_str_radix(input, radix)
        .ok()
        .map(|n| n.to_u64_digits());
    checks.equal(
        "text radix",
        U::from_str_radix(input, radix)
            .ok()
            .map(|n| n.to_u64_digits()),
        unsigned.clone(),
        case,
    );
    checks.equal(
        "text radix",
        U::parse_bytes(input.as_bytes(), radix).map(|n| n.to_u64_digits()),
        unsigned,
        case,
    );
    checks.equal(
        "text radix",
        Z::from_str_radix(input, radix)
            .ok()
            .as_ref()
            .map(signed_digits),
        signed.clone(),
        case,
    );
    checks.equal(
        "text radix",
        Z::parse_bytes(input.as_bytes(), radix)
            .as_ref()
            .map(signed_digits),
        signed,
        case,
    );
}

fn radices(checks: &mut Checks, rng: &mut Rng) {
    for radix in 2..=36 {
        for input in [
            "",
            "+",
            "-",
            "0",
            "-0",
            "-00_",
            "+0",
            "1",
            "-1",
            "_0",
            "_",
            "__",
            "+_0",
            "-_0",
            "0__",
            "1_0",
            "+1__0_",
            "-1__0_",
            "00_0",
            "++1",
            "+-1",
            "--1",
            "-+1",
            "1+",
            "1-",
            " 1",
            "1\n",
            "0xFF",
            "aA_zZ",
            "\0",
            "１",
            "١",
            "−1",
            "1\u{200d}",
        ] {
            text_case(checks, input, radix);
        }
        for len in [0, 1, 2, 3, 8, 33, 65, 100] {
            let expected = reference_from_words(&rng.words(len));
            let actual = subject_from_reference(&expected);
            let formatted = expected.to_str_radix(radix);
            checks.equal(
                "text radix",
                actual.to_str_radix(radix),
                formatted.clone(),
                (radix, len),
            );
            text_case(checks, &formatted, radix);
            let mut decorated = String::from("-00_");
            for character in formatted.to_ascii_uppercase().chars() {
                decorated.push(character);
                if rng.next() & 7 == 0 {
                    decorated.push_str("__");
                }
            }
            text_case(checks, &decorated, radix);
            let expected = -RefZ::from(expected);
            checks.equal(
                "text radix",
                (-Z::from(actual)).to_str_radix(radix),
                expected.to_str_radix(radix),
                (radix, len),
            );
        }
    }
    for radix in 2..=256 {
        for len in [0, 1, 3, 20, 64, 1100] {
            let digits: Vec<_> = (0..len)
                .map(|_| (rng.next() % u64::from(radix)) as u8)
                .collect();
            let case = (radix, len);
            let actual = U::from_radix_be(&digits, radix).unwrap();
            let expected = RefU::from_radix_be(&digits, radix).unwrap();
            checks.unsigned("digit radix", &actual, &expected, ("from BE", case));
            checks.unsigned(
                "digit radix",
                &U::from_radix_le(&digits, radix).unwrap(),
                &RefU::from_radix_le(&digits, radix).unwrap(),
                ("from LE", case),
            );
            checks.equal(
                "digit radix",
                actual.to_radix_be(radix),
                expected.to_radix_be(radix),
                ("to BE", case),
            );
            checks.equal(
                "digit radix",
                actual.to_radix_le(radix),
                expected.to_radix_le(radix),
                ("to LE", case),
            );
            for sign in [Sign::NoSign, Sign::Plus, Sign::Minus] {
                let actual = Z::from_radix_be(sign, &digits, radix).unwrap();
                let expected = RefZ::from_radix_be(reference_sign(sign), &digits, radix).unwrap();
                checks.signed(
                    "digit radix",
                    &actual,
                    &expected,
                    ("signed from BE", case, sign),
                );
                checks.signed(
                    "digit radix",
                    &Z::from_radix_le(sign, &digits, radix).unwrap(),
                    &RefZ::from_radix_le(reference_sign(sign), &digits, radix).unwrap(),
                    ("signed from LE", case, sign),
                );
                checks.equal(
                    "digit radix",
                    mapped_sign(actual.to_radix_be(radix)),
                    expected.to_radix_be(radix),
                    ("signed to BE", case, sign),
                );
                checks.equal(
                    "digit radix",
                    mapped_sign(actual.to_radix_le(radix)),
                    expected.to_radix_le(radix),
                    ("signed to LE", case, sign),
                );
            }
        }
        if radix < 256 {
            let digits = [1, radix as u8, 0];
            checks.equal(
                "digit radix",
                U::from_radix_be(&digits, radix).is_none(),
                RefU::from_radix_be(&digits, radix).is_none(),
                ("invalid BE", radix),
            );
            checks.equal(
                "digit radix",
                U::from_radix_le(&digits, radix).is_none(),
                RefU::from_radix_le(&digits, radix).is_none(),
                ("invalid LE", radix),
            );
        }
    }
}

fn check_iterator<T: Copy + Debug + PartialEq>(
    checks: &mut Checks,
    mut actual: impl ExactSizeIterator<Item = T> + DoubleEndedIterator,
    expected: &[T],
    name: &str,
) {
    let mut expected = expected.iter().copied();
    let mut front = false;
    while expected.len() != 0 {
        checks.equal("digit iterators", actual.len(), expected.len(), name);
        front = !front;
        let (item, reference) = if front {
            (actual.next(), expected.next())
        } else {
            (actual.next_back(), expected.next_back())
        };
        checks.equal("digit iterators", item, reference, name);
    }
    checks.equal("digit iterators", actual.len(), 0, name);
    checks.equal("digit iterators", actual.next(), None, name);
    checks.equal("digit iterators", actual.next_back(), None, name);
}

fn bytes_and_digits(checks: &mut Checks, bytes: &[u8]) {
    let unsigned = U::from_bytes_be(bytes);
    let unsigned_ref = RefU::from_bytes_be(bytes);
    checks.unsigned("bytes", &unsigned, &unsigned_ref, ("unsigned BE", bytes));
    checks.unsigned(
        "bytes",
        &U::from_bytes_le(bytes),
        &RefU::from_bytes_le(bytes),
        ("unsigned LE", bytes),
    );
    checks.equal(
        "bytes",
        unsigned.to_bytes_be(),
        unsigned_ref.to_bytes_be(),
        ("unsigned to BE", bytes),
    );
    checks.equal(
        "bytes",
        unsigned.to_bytes_le(),
        unsigned_ref.to_bytes_le(),
        ("unsigned to LE", bytes),
    );
    for sign in [Sign::NoSign, Sign::Plus, Sign::Minus] {
        let actual = Z::from_bytes_be(sign, bytes);
        let expected = RefZ::from_bytes_be(reference_sign(sign), bytes);
        checks.signed("bytes", &actual, &expected, ("sign and BE", sign, bytes));
        checks.signed(
            "bytes",
            &Z::from_bytes_le(sign, bytes),
            &RefZ::from_bytes_le(reference_sign(sign), bytes),
            ("sign and LE", sign, bytes),
        );
        checks.equal(
            "bytes",
            mapped_sign(actual.to_bytes_be()),
            expected.to_bytes_be(),
            ("sign and to BE", sign, bytes),
        );
        checks.equal(
            "bytes",
            mapped_sign(actual.to_bytes_le()),
            expected.to_bytes_le(),
            ("sign and to LE", sign, bytes),
        );
        checks.equal(
            "bytes",
            actual.to_signed_bytes_be(),
            expected.to_signed_bytes_be(),
            ("sign and to signed BE", sign, bytes),
        );
        checks.equal(
            "bytes",
            actual.to_signed_bytes_le(),
            expected.to_signed_bytes_le(),
            ("sign and to signed LE", sign, bytes),
        );
        let signed_ref = expected.to_u32_digits();
        checks.equal(
            "digit iterators",
            mapped_sign(actual.to_u32_digits()),
            signed_ref.clone(),
            (sign, bytes),
        );
        check_iterator(
            checks,
            actual.iter_u32_digits(),
            &signed_ref.1,
            "signed u32",
        );
        check_iterator(
            checks,
            actual.iter_u64_digits(),
            &expected.to_u64_digits().1,
            "signed u64",
        );
    }
    checks.signed(
        "bytes",
        &Z::from_signed_bytes_be(bytes),
        &RefZ::from_signed_bytes_be(bytes),
        ("signed BE", bytes),
    );
    checks.signed(
        "bytes",
        &Z::from_signed_bytes_le(bytes),
        &RefZ::from_signed_bytes_le(bytes),
        ("signed LE", bytes),
    );
    let digits = unsigned_ref.to_u32_digits();
    checks.equal(
        "digit iterators",
        unsigned.to_u32_digits(),
        digits.clone(),
        ("unsigned digit vector", bytes),
    );
    check_iterator(checks, unsigned.iter_u32_digits(), &digits, "unsigned u32");
    check_iterator(
        checks,
        unsigned.iter_u64_digits(),
        &unsigned_ref.to_u64_digits(),
        "unsigned u64",
    );
    let mut padded = digits;
    padded.extend([0, 0, 0]);
    let mut assigned = U::ONE;
    assigned.assign_from_slice(&padded);
    checks.unsigned(
        "digit iterators",
        &assigned,
        &unsigned_ref,
        ("assign padded u32", bytes),
    );
    let mut assigned = Z::ONE;
    assigned.assign_from_slice(Sign::Minus, &padded);
    checks.signed(
        "digit iterators",
        &assigned,
        &(-RefZ::from(unsigned_ref)),
        ("assign negative padded u32", bytes),
    );
}

fn arithmetic(checks: &mut Checks, rng: &mut Rng) {
    for len in [0, 1, 2, 3, 4, 8, 19, 25, 40, 71] {
        for j in 0..24 {
            let left_words = rng.words(len);
            let right_words = rng.words((j * 7) % (len + 1));
            let a = U::from_words_le(left_words.clone());
            let b = U::from_words_le(right_words.clone());
            let ra = reference_from_words(&left_words);
            let rb = reference_from_words(&right_words);
            let case = (len, j);
            checks.unsigned(
                "arithmetic",
                &(&a + &b),
                &(&ra + &rb),
                ("unsigned add", case),
            );
            checks.unsigned(
                "arithmetic",
                &(&a * &b),
                &(&ra * &rb),
                ("unsigned mul", case),
            );
            checks.unsigned(
                "arithmetic",
                &a.pow(j as u32 % 6),
                &ra.pow(j as u32 % 6),
                ("unsigned pow", case),
            );
            checks.equal(
                "arithmetic",
                a.checked_sub(&b).map(|n| n.to_u64_digits()),
                CheckedSub::checked_sub(&ra, &rb).map(|n| n.to_u64_digits()),
                ("unsigned checked sub", case),
            );
            checks.equal(
                "arithmetic",
                a.checked_div(&b).map(|n| n.to_u64_digits()),
                CheckedDiv::checked_div(&ra, &rb).map(|n| n.to_u64_digits()),
                ("unsigned checked div", case),
            );
            if !b.is_zero() {
                let (q, r) = a.div_rem(&b);
                let (rq, rr) = ra.div_rem(&rb);
                checks.unsigned("arithmetic", &q, &rq, ("unsigned div", case));
                checks.unsigned("arithmetic", &r, &rr, ("unsigned rem", case));
            }
            checks.unsigned(
                "arithmetic",
                &a.gcd(&b),
                &ra.gcd(&rb),
                ("unsigned gcd", case),
            );
            checks.unsigned(
                "arithmetic",
                &a.lcm(&b),
                &ra.lcm(&rb),
                ("unsigned lcm", case),
            );
            for (sign_a, sign_b) in [
                (Sign::Plus, Sign::Plus),
                (Sign::Minus, Sign::Plus),
                (Sign::Plus, Sign::Minus),
                (Sign::Minus, Sign::Minus),
            ] {
                let x = Z::from_biguint(sign_a, a.clone());
                let y = Z::from_biguint(sign_b, b.clone());
                let rx = RefZ::from_biguint(reference_sign(sign_a), ra.clone());
                let ry = RefZ::from_biguint(reference_sign(sign_b), rb.clone());
                let case = (case, sign_a, sign_b);
                for (operation, actual, expected) in [
                    ("signed add", &x + &y, &rx + &ry),
                    ("signed sub", &x - &y, &rx - &ry),
                    ("signed mul", &x * &y, &rx * &ry),
                    ("signed AND", &x & &y, &rx & &ry),
                    ("signed OR", &x | &y, &rx | &ry),
                    ("signed XOR", &x ^ &y, &rx ^ &ry),
                ] {
                    checks.signed("arithmetic", &actual, &expected, (operation, case));
                }
                if !y.is_zero() {
                    let (q, r) = x.div_mod_floor(&y);
                    let (rq, rr) = rx.div_mod_floor(&ry);
                    checks.signed("arithmetic", &q, &rq, ("signed floor div", case));
                    checks.signed("arithmetic", &r, &rr, ("signed floor mod", case));
                }
            }
            let sum: U = [&a, &b].into_iter().sum();
            let product: U = [&a, &b].into_iter().product();
            checks.unsigned(
                "arithmetic",
                &sum,
                &[&ra, &rb].into_iter().sum(),
                ("unsigned sum", case),
            );
            checks.unsigned(
                "arithmetic",
                &product,
                &[&ra, &rb].into_iter().product(),
                ("unsigned product", case),
            );
            bits(checks, &a, &ra, len, j, rng);
        }
    }
}

fn bits(
    checks: &mut Checks,
    unsigned: &U,
    reference: &RefU,
    len: usize,
    iteration: usize,
    rng: &mut Rng,
) {
    let mut actual = unsigned.clone();
    let mut expected = reference.clone();
    let mut signed = -Z::from(unsigned.clone());
    let mut signed_ref = -RefZ::from(reference.clone());
    for index in [0, 31, 32, 63, 64, 127, 128, 129, 513, rng.next() % 1024] {
        for value in [true, false, true] {
            let case = (len, iteration, index, value);
            checks.equal(
                "bits",
                actual.bit(index),
                expected.bit(index),
                ("unsigned bit", case),
            );
            checks.equal(
                "bits",
                signed.bit(index),
                signed_ref.bit(index),
                ("signed bit", case),
            );
            actual.set_bit(index, value);
            expected.set_bit(index, value);
            signed.set_bit(index, value);
            signed_ref.set_bit(index, value);
            checks.unsigned("bits", &actual, &expected, ("unsigned set_bit", case));
            checks.signed("bits", &signed, &signed_ref, ("signed set_bit", case));
        }
    }
    let case = (len, iteration);
    checks.equal("bits", unsigned.bits(), reference.bits(), ("bits", case));
    checks.equal(
        "bits",
        unsigned.trailing_zeros(),
        reference.trailing_zeros(),
        ("trailing zeros", case),
    );
    checks.equal(
        "bits",
        unsigned.count_ones(),
        reference.count_ones(),
        ("count ones", case),
    );
}

macro_rules! primitive_forms {
    ($checks:ident, $check:ident, $base:expr, $reference:expr, $scalar:expr, $reference_scalar:expr, $op:tt, $assign:tt) => {{
        let scalar = $scalar;
        let reference_scalar = $reference_scalar;
        let base = $base;
        let reference = $reference;
        let right = &reference $op &reference_scalar;
        let left = &reference_scalar $op &reference;
        let case = (stringify!($scalar), scalar, stringify!($op));
        for actual in [base.clone() $op scalar, base.clone() $op &scalar, &base $op scalar, &base $op &scalar] {
            $checks.$check("primitive operators", &actual, &right, ("primitive RHS", case));
        }
        for actual in [scalar $op base.clone(), scalar $op &base, &scalar $op base.clone(), &scalar $op &base] {
            $checks.$check("primitive operators", &actual, &left, ("primitive LHS", case));
        }
        let mut assigned = base.clone();
        assigned $assign scalar;
        $checks.$check("primitive operators", &assigned, &right, ("primitive assignment", case));
        let mut assigned = base;
        assigned $assign &scalar;
        $checks.$check("primitive operators", &assigned, &right, ("borrowed primitive assignment", case));
    }};
}

macro_rules! signed_primitives {
    ($checks:ident; $($ty:ty),+) => {$(
        for scalar in [<$ty>::MIN, <$ty>::MAX, 1 as $ty] {
            let base = Z::MINUS_ONE << 178usize;
            let reference = RefZ::from(-1) << 178usize;
            let converted = RefZ::from(scalar);
            let case = (stringify!($ty), scalar);
            $checks.signed("primitive operators", &Z::from(scalar), &converted, ("from", case));
            $checks.equal("primitive operators", <$ty>::try_from(Z::from(scalar)).ok(), Some(scalar), ("try_from", case));
            primitive_forms!($checks, signed, base.clone(), reference.clone(), scalar, converted.clone(), +, +=);
            primitive_forms!($checks, signed, base.clone(), reference.clone(), scalar, converted.clone(), -, -=);
            primitive_forms!($checks, signed, base.clone(), reference.clone(), scalar, converted.clone(), *, *=);
            if scalar != 0 {
                primitive_forms!($checks, signed, base.clone(), reference.clone(), scalar, converted.clone(), /, /=);
                primitive_forms!($checks, signed, base, reference, scalar, converted, %, %=);
            }
        }
    )+};
}

macro_rules! unsigned_primitives {
    ($checks:ident; $($ty:ty),+) => {$(
        for scalar in [1 as $ty, 2, <$ty>::MAX] {
            let base = U::ONE << 173usize;
            let reference = RefU::from(1u8) << 173usize;
            let converted = RefU::from(scalar);
            let case = (stringify!($ty), scalar);
            $checks.unsigned("primitive operators", &U::from(scalar), &converted, ("from", case));
            $checks.equal("primitive operators", <$ty>::try_from(U::from(scalar)).ok(), Some(scalar), ("try_from", case));
            primitive_forms!($checks, unsigned, base.clone(), reference.clone(), scalar, converted.clone(), +, +=);
            primitive_forms!($checks, unsigned, U::from(scalar), converted.clone(), scalar, converted.clone(), -, -=);
            primitive_forms!($checks, unsigned, base.clone(), reference.clone(), scalar, converted.clone(), *, *=);
            primitive_forms!($checks, unsigned, base.clone(), reference.clone(), scalar, converted.clone(), /, /=);
            primitive_forms!($checks, unsigned, base.clone(), reference.clone(), scalar, converted.clone(), %, %=);
            let mut left = scalar;
            let mut right = scalar;
            left %= &base;
            right %= &reference;
            $checks.equal("primitive operators", left, right, ("wide remainder assignment", case));
            left %= U::from(2u8);
            right %= RefU::from(2u8);
            $checks.equal("primitive operators", left, right, ("inline remainder assignment", case));
        }
    )+};
}

macro_rules! primitive_shifts {
    ($checks:ident; $($ty:ty),+) => {$(
        let unsigned = U::ONE << 150usize;
        let unsigned_ref = RefU::from(1u8) << 150usize;
        let signed = -(Z::ONE << 150usize) - 1u8;
        let signed_ref = -(RefZ::from(1u8) << 150usize) - 1u8;
        for amount in [0 as $ty, 1, 63, 64, 127] {
            let case = (stringify!($ty), amount);
            $checks.unsigned("primitive operators", &(&unsigned << &amount), &(&unsigned_ref << amount as usize), ("unsigned <<", case));
            $checks.signed("primitive operators", &(&signed << amount), &(&signed_ref << amount as usize), ("signed <<", case));
            let mut actual = unsigned.clone();
            actual >>= &amount;
            $checks.unsigned("primitive operators", &actual, &(&unsigned_ref >> amount as usize), ("unsigned >>=", case));
            let mut actual = signed.clone();
            actual >>= amount;
            $checks.signed("primitive operators", &actual, &(&signed_ref >> amount as usize), ("signed >>=", case));
        }
    )+};
}

fn primitives(checks: &mut Checks) {
    signed_primitives!(checks; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    unsigned_primitives!(checks; u8, u16, u32, u64, u128, usize);
    primitive_shifts!(checks; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    checks.unsigned(
        "primitive operators",
        &(U::ONE >> u128::MAX),
        &RefU::from(0u8),
        "oversize unsigned right shift",
    );
    checks.signed(
        "primitive operators",
        &(Z::MINUS_ONE >> u128::MAX),
        &RefZ::from(-1),
        "oversize signed right shift",
    );
    checks.unsigned(
        "primitive operators",
        &(U::ZERO << u128::MAX),
        &RefU::from(0u8),
        "oversize zero left shift",
    );
}

fn main() {
    let mut checks = Checks(BTreeMap::new());
    let mut rng = Rng(SEED);
    println!("num-bigint 0.5.1 differential checks, seed {SEED:#018x}");
    roots(&mut checks, &mut rng);
    floats(&mut checks, &mut rng);
    radices(&mut checks, &mut rng);
    for bytes in [
        &[][..],
        &[0],
        &[0x7f],
        &[0x80],
        &[0xff],
        &[0, 0x80],
        &[0xff, 0x7f],
        &[0xff, 0xff],
        &[0; 17],
        &[0xff; 17],
    ] {
        bytes_and_digits(&mut checks, bytes);
    }
    for len in [1, 7, 8, 9, 15, 16, 17, 24, 31, 39, 127] {
        for _ in 0..20 {
            let bytes: Vec<_> = (0..len).map(|_| rng.next() as u8).collect();
            bytes_and_digits(&mut checks, &bytes);
        }
    }
    arithmetic(&mut checks, &mut rng);
    primitives(&mut checks);
    for (group, count) in &checks.0 {
        println!("{group}: {count} checks passed");
    }
    println!("total: {} checks passed", checks.0.values().sum::<usize>());
}

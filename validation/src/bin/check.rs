#![forbid(unsafe_code)]
use exact_rational::{Integer, ParseError, Rational};
use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer as _;
type BigRational = num_rational::Ratio<BigInt>;
use num_traits::{Euclid, One, Signed, ToPrimitive, Zero};
use std::fmt::Debug;

const SEED: u64 = 0x243f_6a88_85a3_08d3;

struct Rng(u64);

impl Rng {
    // SplitMix64 gives an identical stream for a fixed seed on every target.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn magnitude(&mut self, limbs: usize, pattern: usize) -> BigUint {
        let mut words: Vec<_> = (0..limbs)
            .map(|index| match pattern % 5 {
                0 => self.next(),
                1 => u64::MAX,
                2 => self.next() & 1,
                3 if index.is_multiple_of(3) => self.next(),
                3 => 0,
                _ => 1u64 << (self.next() % 64),
            })
            .collect();
        if let Some(top) = words.last_mut() {
            *top |= 1;
        }
        from_words(&words)
    }

    fn integer(&mut self, limbs: usize) -> BigInt {
        let sign = if self.next() & 1 == 0 {
            Sign::Plus
        } else {
            Sign::Minus
        };
        BigInt::from_biguint(sign, self.magnitude(limbs, 0))
    }
}

fn from_words(words: &[u64]) -> BigUint {
    let digits = words
        .iter()
        .flat_map(|&word| [word as u32, (word >> 32) as u32]);
    BigUint::new(digits.collect())
}

fn integer(value: &BigInt) -> Integer {
    Integer::from_words_le(value.is_negative(), value.iter_u64_digits().collect())
}

fn integer_matches(actual: &Integer, expected: &BigInt) -> bool {
    actual.with_words_le(|negative, words| {
        negative == expected.is_negative() && words.iter().copied().eq(expected.iter_u64_digits())
    })
}

fn rational_matches(actual: &Rational, expected: &BigRational) -> bool {
    actual.with_words_le(|negative, numerator, denominator| {
        negative == expected.is_negative()
            && numerator
                .iter()
                .copied()
                .eq(expected.numer().iter_u64_digits())
            && denominator
                .iter()
                .copied()
                .eq(expected.denom().iter_u64_digits())
    })
}

struct Check {
    group: &'static str,
    case: usize,
    comparisons: usize,
}

impl Check {
    fn next_case(&mut self) {
        self.case += 1;
    }

    #[track_caller]
    fn equal<T: Debug + PartialEq>(&mut self, operation: &str, actual: T, expected: T) {
        assert_eq!(
            actual, expected,
            "{} case {}: {operation}",
            self.group, self.case,
        );
        self.comparisons += 1;
    }

    #[track_caller]
    fn integer(&mut self, operation: &str, actual: &Integer, expected: &BigInt) {
        assert!(
            integer_matches(actual, expected),
            "{} case {}: {operation}\nactual: {actual}\nexpected: {expected}",
            self.group,
            self.case,
        );
        self.comparisons += 1;
    }

    #[track_caller]
    fn optional_integer(
        &mut self,
        operation: &str,
        actual: Option<Integer>,
        expected: Option<&BigInt>,
    ) {
        match (actual.as_ref(), expected) {
            (Some(actual), Some(expected)) => self.integer(operation, actual, expected),
            (None, None) => self.comparisons += 1,
            _ => panic!(
                "{} case {}: {operation}\nactual: {actual:?}\nexpected: {expected:?}",
                self.group, self.case,
            ),
        }
    }

    #[track_caller]
    fn division(
        &mut self,
        operation: &str,
        actual: Option<(Integer, Integer)>,
        expected: Option<(BigInt, BigInt)>,
    ) {
        let matches = match (&actual, &expected) {
            (Some((aq, ar)), Some((eq, er))) => integer_matches(aq, eq) && integer_matches(ar, er),
            (None, None) => true,
            _ => false,
        };
        assert!(
            matches,
            "{} case {}: {operation}\nactual: {actual:?}\nexpected: {expected:?}",
            self.group, self.case,
        );
        self.comparisons += 1;
    }

    #[track_caller]
    fn rational(&mut self, operation: &str, actual: &Rational, expected: &BigRational) {
        assert!(
            rational_matches(actual, expected),
            "{} case {}: {operation}\nactual: {actual}\nexpected: {expected}",
            self.group,
            self.case,
        );
        self.comparisons += 1;
    }
}

fn check_division(check: &mut Check, a: &Integer, b: &Integer, x: &BigInt, y: &BigInt) {
    let truncated = (!y.is_zero()).then(|| x.div_rem(y));
    let floored = (!y.is_zero()).then(|| x.div_mod_floor(y));
    let ceiling = (!y.is_zero()).then(|| x.div_ceil(y));
    check.optional_integer("checked_div_ceil", a.checked_div_ceil(b), ceiling.as_ref());
    let euclidean = (!y.is_zero()).then(|| x.div_rem_euclid(y));
    check.optional_integer(
        "checked_div",
        a.checked_div(b),
        truncated.as_ref().map(|(q, _)| q),
    );
    check.optional_integer(
        "checked_rem",
        a.checked_rem(b),
        truncated.as_ref().map(|(_, r)| r),
    );
    check.optional_integer(
        "checked_div_floor",
        a.checked_div_floor(b),
        floored.as_ref().map(|(q, _)| q),
    );
    check.optional_integer(
        "checked_mod_floor",
        a.checked_mod_floor(b),
        floored.as_ref().map(|(_, r)| r),
    );
    check.division("checked_div_rem", a.checked_div_rem(b), truncated);
    check.division("checked_div_mod_floor", a.checked_div_mod_floor(b), floored);
    check.division(
        "checked_div_rem_euclid",
        a.checked_div_rem_euclid(b),
        euclidean,
    );
}

fn integer_pair(check: &mut Check, x: &BigInt, y: &BigInt) {
    check.next_case();
    let a = integer(x);
    let b = integer(y);
    check.integer("word import", &a, x);
    check.integer("add", &(&a + &b), &(x + y));
    check.integer("sub", &(&a - &b), &(x - y));
    check.integer("mul", &(&a * &b), &(x * y));
    check.integer("neg", &(-&a), &(-x));
    check.integer("abs", &a.abs(), &x.abs());
    check.integer("gcd", &a.gcd(&b), &x.gcd(y));
    check.integer("lcm", &a.lcm(&b), &x.lcm(y));
    check.equal("cmp", a.cmp(&b), x.cmp(y));
    check_division(check, &a, &b, x, y);
}

fn integer_boundaries() -> Vec<BigInt> {
    let mut values = vec![0.into(), 1.into(), (-1).into()];
    for bit in [
        7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 129, 191, 192, 255, 256,
    ] {
        let power = BigInt::one() << bit;
        for offset in [-1, 0, 1] {
            let n = &power + BigInt::from(offset);
            values.push(-&n);
            values.push(n);
        }
    }
    values
}

fn check_conversion(check: &mut Check, a: &Integer, reference: &BigInt) {
    macro_rules! primitives {
        ($($kind:ty => $method:ident),* $(,)?) => {
            $(
                let expected = reference.$method();
                check.equal(stringify!($method), a.$method(), expected);
                check.equal(concat!("TryFrom<&Integer> ", stringify!($kind)), <$kind>::try_from(a).ok(), expected);
                if let Some(value) = expected {
                    check.integer(concat!("From<", stringify!($kind), ">"), &Integer::from(value), reference);
                }
            )*
        };
    }
    primitives!(i8 => to_i8, i16 => to_i16, i32 => to_i32, i64 => to_i64, i128 => to_i128, isize => to_isize,
                u8 => to_u8, u16 => to_u16, u32 => to_u32, u64 => to_u64, u128 => to_u128, usize => to_usize);
}

fn check_integer_text(check: &mut Check, value: &BigInt) {
    let a = integer(value);
    let expected = value.to_string();
    check.equal("integer Display", a.to_string(), expected.clone());
    let sign = if value.is_negative() { '-' } else { '+' };
    let padded = format!("{sign}000{}", value.magnitude());
    for input in [expected, padded] {
        let reference: BigInt = input.parse().unwrap();
        check.integer("integer parse", &input.parse().unwrap(), &reference);
    }
}

fn integer_boundary_cases(check: &mut Check, _: &mut Rng) {
    let values = integer_boundaries();
    for x in &values {
        for y in &values {
            integer_pair(check, x, y);
        }
        check.next_case();
        let a = integer(x);
        check_conversion(check, &a, x);
        check_integer_text(check, x);
        for exponent in [0, 1, 2, 3, 8, 17] {
            check.integer("pow", &a.pow(exponent), &x.pow(exponent));
        }
        let mut words: Vec<_> = x.iter_u64_digits().collect();
        words.extend([0, 0]);
        let exported =
            Integer::from_words_le(x.is_negative() || x.is_zero(), words).into_words_le();
        check.equal(
            "canonical word export",
            exported,
            (x.is_negative(), x.iter_u64_digits().collect()),
        );
    }
    for input in [
        "", "+", "-", "+-1", "--1", "0/1", " 1", "1 ", "0x10", "_1000", "١", "1e5",
    ] {
        assert_eq!(
            input.parse::<Integer>().map_err(ParseError::from),
            Err(ParseError::InvalidInteger),
            "{input:?}"
        );
    }
}

fn integer_random_cases(check: &mut Check, rng: &mut Rng) {
    for index in 0..42_000 {
        let x_limbs = (rng.next() % 5) as usize;
        let y_limbs = (rng.next() % 5) as usize;
        let x = rng.integer(x_limbs);
        let y = rng.integer(y_limbs);
        integer_pair(check, &x, &y);
        if index % 4 == 0 {
            let a = integer(&x);
            check_conversion(check, &a, &x);
            let exponent = (rng.next() % 20) as u32;
            check.integer("pow", &a.pow(exponent), &x.pow(exponent));
        }
        if index % 23 == 0 {
            check_integer_text(check, &x);
        }
    }
}

fn integer_large_cases(check: &mut Check, rng: &mut Rng) {
    let sizes = [
        (39, 39),
        (39, 40),
        (40, 40),
        (40, 41),
        (41, 41),
        (40, 79),
        (40, 80),
        (40, 81),
        (41, 82),
        (79, 80),
        (80, 80),
        (81, 81),
        (160, 160),
        (257, 2),
        (39, 257),
        (40, 257),
        (81, 257),
        (257, 513),
        (512, 512),
        (1024, 1),
        (40, 1024),
    ];
    for (left, right) in sizes {
        for pattern in 0..10 {
            let x = BigInt::from(rng.magnitude(left, pattern));
            let y = BigInt::from(rng.magnitude(right, pattern + 1));
            let product = &x * &y;
            for sx in [-1, 1] {
                for sy in [-1, 1] {
                    integer_pair(check, &(&x * sx), &(&y * sy));
                    check.next_case();
                    // Remainders just below and above an exact multiple stress quotient correction.
                    for bump in [-sx, 0, sx] {
                        let dividend = &product * sx + BigInt::from(bump);
                        let divisor = &y * sy;
                        check_division(
                            check,
                            &integer(&dividend),
                            &integer(&divisor),
                            &dividend,
                            &divisor,
                        );
                    }
                }
            }
            if pattern == 0 {
                check_integer_text(check, &product);
                let base = -&x;
                check.integer("large cube", &integer(&base).pow(3), &base.pow(3));
            }
        }
    }
    let (mut x, mut y) = (BigInt::one(), BigInt::one());
    for index in 0..8192 {
        (x, y) = (&x + &y, x);
        if index % 255 == 0 {
            let factor = BigInt::from(rng.magnitude(4, 0));
            integer_pair(check, &(&x * &factor), &(-&y * &factor));
        }
    }
}

fn rational_words(numerator: &BigInt, denominator: &BigInt) -> Option<Rational> {
    Rational::from_words_le(
        numerator.is_negative() ^ denominator.is_negative(),
        numerator.iter_u64_digits().chain([0]).collect(),
        denominator.iter_u64_digits().chain([0]).collect(),
    )
}

type Fraction = (Rational, BigRational);

fn fraction(check: &mut Check, numerator: BigInt, denominator: BigInt) -> Fraction {
    let actual = rational_words(&numerator, &denominator).unwrap();
    let expected = BigRational::new(numerator, denominator);
    check.rational("rational word import", &actual, &expected);
    (actual, expected)
}

fn rational_triple(check: &mut Check, (a, x): &Fraction, (b, y): &Fraction, (c, z): &Fraction) {
    check.rational("rational add", &a.add(b), &(x + y));
    check.rational("rational sub", &a.sub(b), &(x - y));
    check.rational("rational mul", &a.mul(b), &(x * y));
    check.rational("rational negated", &a.negated(), &(-x));
    if y.is_zero() {
        check.equal("rational checked_div by zero", a.checked_div(b), None);
    } else {
        check.rational("rational checked_div", &a.checked_div(b).unwrap(), &(x / y));
    }
    check.equal("rational cmp", a.cmp(b), x.cmp(y));
    check.equal("rational eq", a == b, x == y);
    check.rational("sub_mul", &a.sub_mul(b, c), &(x - y * z));
}

fn check_rational_text(check: &mut Check, (actual, expected): &Fraction) {
    check.equal("rational Display", actual.to_string(), expected.to_string());
    let (n, d) = (expected.numer(), expected.denom());
    let sign = if n.is_negative() { '+' } else { '-' };
    let input = format!("{sign}000{}/-000{d}", n.magnitude());
    let reference: BigRational = input.parse().unwrap();
    check.rational("rational parse", &input.parse().unwrap(), &reference);
}

fn rational_inline_cases(check: &mut Check, rng: &mut Rng) {
    let numerators = [
        i128::MIN,
        -1 - i128::from(i64::MAX),
        -1,
        0,
        1,
        i128::from(i64::MAX),
        1 + i128::from(i64::MAX),
        i128::MAX,
    ];
    let denominators = [
        i128::MIN,
        -1,
        0,
        1,
        i128::from(u64::MAX),
        1 + i128::from(u64::MAX),
        i128::MAX,
    ];
    let mut boundary = Vec::new();
    for n in numerators {
        for d in denominators {
            check.next_case();
            let actual = Rational::new(n, d);
            if d == 0 {
                check.equal("Rational::new zero denominator", actual, None);
                check.equal(
                    "rational word import zero denominator",
                    rational_words(&n.into(), &d.into()),
                    None,
                );
            } else {
                let pair = (actual.unwrap(), BigRational::new(n.into(), d.into()));
                check.rational("Rational::new", &pair.0, &pair.1);
                check_rational_text(check, &pair);
                boundary.push(pair);
            }
        }
    }
    for a in &boundary {
        for b in &boundary {
            check.next_case();
            rational_triple(check, a, b, b);
        }
    }
    for sx in [-1, 1] {
        for sy in [-1, 1] {
            check.next_case();
            let a = fraction(check, (13 * sx).into(), 35.into());
            let b = fraction(check, (2 * sy).into(), 5.into());
            let c = fraction(check, 4.into(), 7.into());
            rational_triple(check, &a, &b, &c);
        }
    }
    let mut generate = |check: &mut Check, index| {
        let n = match index % 7 {
            0 => 0,
            1 => i64::MIN,
            2 => rng.next() as i16 as i64,
            _ => rng.next() as i64,
        };
        let d = match index % 11 {
            0 => 1,
            1 => u64::MAX,
            2 => rng.next() % 117 + 1,
            _ => rng.next() | 1,
        };
        let actual = Rational::new(n.into(), d.into()).unwrap();
        let expected = BigRational::new(n.into(), d.into());
        check.rational("Rational::new", &actual, &expected);
        (actual, expected)
    };
    for index in 0..12_000 {
        check.next_case();
        let a = generate(check, index);
        let b = generate(check, index + 1);
        let c = generate(check, index + 3);
        rational_triple(check, &a, &b, &c);
    }
}

fn rational_wide_cases(check: &mut Check, rng: &mut Rng) {
    for index in 0..3_000 {
        check.next_case();
        let a = fraction(
            check,
            rng.integer(index % 5 + 1),
            rng.integer(index % 3 + 1),
        );
        let b = fraction(
            check,
            rng.integer(index % 6 + 1),
            rng.integer(index % 5 + 1),
        );
        let c = fraction(
            check,
            rng.integer(index % 4 + 1),
            rng.integer(index % 5 + 1),
        );
        rational_triple(check, &a, &b, &c);
        if index % 13 == 0 {
            check_rational_text(check, &a);
        }
    }
    let denominator = BigInt::from(i64::MAX);
    let numerator = &denominator - BigInt::one();
    let scale = BigInt::one() << 128;
    for sign in [-1, 1] {
        check.next_case();
        // Mixed inline and wide fractions whose cross products differ by one.
        let a = fraction(check, &numerator * sign, denominator.clone());
        let b = fraction(
            check,
            (&numerator * &scale + BigInt::one()) * sign,
            &denominator * &scale + BigInt::one(),
        );
        rational_triple(check, &a, &b, &a);
        rational_triple(check, &b, &a, &b);
    }
    for limbs in [1, 2, 3, 8, 39, 40, 41, 79, 80, 81] {
        for pattern in 0..5 {
            let n = BigInt::from(rng.magnitude(limbs, pattern));
            let common = BigInt::from(rng.magnitude(limbs, pattern + 1));
            let next = &n + BigInt::one();
            let following = &next + BigInt::one();
            for sx in [-1, 1] {
                for sy in [-1, 1] {
                    check.next_case();
                    let a = fraction(check, &n * &common * sx, &next * &common);
                    let b = fraction(check, &next * sy, following.clone());
                    let c = fraction(check, &following * sx * sy, next.clone());
                    // b*c cancels to ±1. Neighboring ratios differ by exactly one in their cross products.
                    rational_triple(check, &a, &b, &c);
                    check_rational_text(check, &a);
                    let one = (Rational::from(sx), BigRational::from_integer(sx.into()));
                    rational_triple(check, &one, &b, &c);
                    let reciprocal = fraction(check, next.clone(), &n * sx);
                    rational_triple(check, &one, &a, &reciprocal);
                    if limbs > 1 {
                        // Three wide integers with an exactly cancelling or off-by-one product.
                        let b = fraction(check, &n * sx, BigInt::one());
                        let c = fraction(check, &next * sy, BigInt::one());
                        for bump in [-1, 0, 1] {
                            let a = fraction(
                                check,
                                &n * &next * sx * sy + BigInt::from(bump),
                                BigInt::one(),
                            );
                            check.rational(
                                "wide integer sub_mul",
                                &a.0.sub_mul(&b.0, &c.0),
                                &(&a.1 - &b.1 * &c.1),
                            );
                        }
                    }
                }
            }
        }
    }
    for input in ["", "1/", "/1", "1/2/3", "1.0", "1/ 2", "1/--2"] {
        assert_eq!(
            input.parse::<Rational>(),
            Err(ParseError::InvalidInteger),
            "{input:?}"
        );
    }
    for input in [
        "1/0",
        "0/-0",
        "340282366920938463463374607431768211457/+000",
    ] {
        assert_eq!(
            input.parse::<Rational>(),
            Err(ParseError::ZeroDenominator),
            "{input:?}"
        );
    }
}

fn bit_and_bridge_cases(check: &mut Check, rng: &mut Rng) {
    for i in 0..20_000 {
        check.next_case();
        let x = rng.integer(i % 9);
        let y = rng.integer((i / 9) % 8);
        let a = integer(&x);
        let b = integer(&y);
        let position = match i % 7 {
            0 => 0,
            1 => 63,
            2 => 64,
            3 => 127,
            4 => 128,
            _ => (rng.next() % 640) as usize,
        };
        check.equal("bit length", a.bits(), x.bits());
        check.equal("bit", a.bit(position as u64), x.bit(position as u64));
        check.equal(
            "magnitude bit",
            a.magnitude_bit(position as u64),
            x.magnitude().bit(position as u64),
        );
        check.equal("trailing zeros", a.trailing_zeros(), x.trailing_zeros());
        check.integer("shift left", &(&a << position), &(&x << position));
        check.integer("shift right", &(&a >> position), &(&x >> position));
        check.integer("not", &(!&a), &(!&x));
        check.integer("and", &(&a & &b), &(&x & &y));
        check.integer("or", &(&a | &b), &(&x | &y));
        check.integer("xor", &(&a ^ &b), &(&x ^ &y));
        if !y.is_zero() {
            let q = Rational::from_integers(a, b).unwrap();
            let reference = BigRational::new(x, y);
            check.rational("from integers", &q, &reference);
            check.integer("round down", &q.floor(), &reference.floor().to_integer());
            check.integer("round up", &q.ceil(), &reference.ceil().to_integer());
            check.integer("round toward zero", &q.trunc(), &reference.to_integer());
            let (n, d) = q.into_integers();
            check.integer("numerator", &n, reference.numer());
            check.integer("denominator", &d, reference.denom());
        }
    }
}

fn crossover_cases(check: &mut Check, rng: &mut Rng) {
    for length in [
        22, 23, 24, 25, 26, 47, 48, 49, 190, 191, 192, 193, 194, 256, 319, 320, 576, 1025, 2048,
        4096,
    ] {
        for pattern in 0..5 {
            let a = rng.magnitude(length, pattern);
            for other in [
                length - 1,
                length,
                length + 1,
                length * 3 / 2 - 2,
                length * 3 / 2 + 2,
                length * 2,
                length * 2 + 1,
            ] {
                check.next_case();
                let b = rng.magnitude(other, pattern + 1);
                let x = BigInt::from(a.clone());
                let y = -BigInt::from(b);
                let result = integer(&x).mul(&integer(&y));
                check.integer("recursive product", &result, &(x * y));
            }
        }
    }
}
fn main() {
    type Group = (&'static str, fn(&mut Check, &mut Rng));
    let groups: [Group; 7] = [
        ("integer boundaries", integer_boundary_cases),
        ("integer random", integer_random_cases),
        ("integer large", integer_large_cases),
        ("rational inline and boundaries", rational_inline_cases),
        ("rational wide and cancellation", rational_wide_cases),
        (
            "bit operations and rational conversions",
            bit_and_bridge_cases,
        ),
        ("multiplication crossovers", crossover_cases),
    ];
    println!("splitmix64 seed {SEED:#018x}");
    let mut rng = Rng(SEED);
    let mut total = 0;
    for (group, run) in groups {
        let mut check = Check {
            group,
            case: 0,
            comparisons: 0,
        };
        run(&mut check, &mut rng);
        println!(
            "{group}: {} comparisons across {} cases",
            check.comparisons, check.case
        );
        total += check.comparisons;
    }
    println!("total: {total} differential comparisons");
}

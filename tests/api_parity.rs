use exact_rational::{BigInt, BigUint, ParseBigIntError, ParseError, Rational};

#[test]
fn signed_and_unsigned_error_classes() {
    let empty: ParseBigIntError = "".parse::<BigInt>().unwrap_err();
    let bad: ParseBigIntError = "_".parse::<BigUint>().unwrap_err();
    assert_eq!(format!("{empty:?}"), "ParseBigIntError { kind: Empty }");
    assert_eq!(
        format!("{bad:?}"),
        "ParseBigIntError { kind: InvalidDigit }"
    );
    for base in 2..=36 {
        for s in ["", "+", "-"] {
            assert_eq!(BigInt::from_str_radix(s, base), Err(empty));
            assert_eq!(
                BigUint::from_str_radix(s, base),
                Err(if s == "-" { bad } else { empty })
            );
        }
        for s in ["_", "--", "++", "+-", "-+", "+_", "-_", " 1", "1 ", "０"] {
            assert_eq!(BigInt::from_str_radix(s, base), Err(bad));
            assert_eq!(BigUint::from_str_radix(s, base), Err(bad));
        }
    }
    fn number(s: &str) -> Result<BigInt, ParseError> {
        Ok(s.parse()?)
    }
    assert_eq!(number("-"), Err(ParseError::InvalidInteger));
    assert_eq!("1/".parse::<Rational>(), Err(ParseError::InvalidInteger));
    assert_eq!("1/0".parse::<Rational>(), Err(ParseError::ZeroDenominator));
}

#[test]
fn digit_iterators_do_not_resurrect_consumed_data() {
    fn assert_digits<
        T,
        I: ExactSizeIterator<Item = T> + DoubleEndedIterator + core::iter::FusedIterator,
    >() {
    }
    assert_digits::<u32, exact_rational::U32Digits<'static>>();
    assert_digits::<u64, exact_rational::U64Digits<'static>>();
    for n in 0..75 {
        let digits: Vec<u32> = (1..=n).collect();
        let value = BigUint::new(digits.clone());
        for start in 0..=digits.len() {
            let mut iter = value.iter_u32_digits();
            if start != 0 {
                assert_eq!(iter.nth(start - 1), Some(digits[start - 1]));
            }
            assert_eq!(iter.clone().count(), digits.len() - start);
            assert_eq!(iter.clone().last(), digits[start..].last().copied());
            assert_eq!(
                iter.nth_back(2),
                digits[start..].iter().rev().nth(2).copied()
            );
            assert_eq!(iter.nth(usize::MAX), None);
            assert_eq!(iter.next_back(), None);
            assert_eq!(iter.last(), None);
        }
    }
}

use exact_rational::{BigUint, Integer, ParseError, Sign};

#[test]
fn text_radix_accepts_underscores_and_signs() {
    assert_eq!(
        Integer::from_str_radix("-f_F_", 16),
        Ok(Integer::from(-255))
    );
    assert_eq!(Integer::parse_bytes(b"+1__2", 10), Some(Integer::from(12)));
    assert_eq!(Integer::parse_bytes(b"-0_", 10), Some(Integer::ZERO));
    assert_eq!("1_2".parse::<Integer>(), Ok(Integer::from(12)));
    assert_eq!("1_2".parse::<BigUint>(), Ok(BigUint::from(12u64)));
    assert_eq!(
        BigUint::parse_bytes(b"+Z_z", 36),
        Some(BigUint::from(1295u64))
    );

    for input in [
        "", "+", "-", "--1", "++1", "+-1", "-+1", "_1", "+_1", "-_1", " 1", "1\n", "1h",
    ] {
        assert_eq!(
            Integer::from_str_radix(input, 16).map_err(ParseError::from),
            Err(ParseError::InvalidInteger)
        );
    }
    for input in ["-", "-1", "0x1", "１０"] {
        assert_eq!(
            BigUint::from_str_radix(input, 16).map_err(ParseError::from),
            Err(ParseError::InvalidInteger)
        );
    }
    assert_eq!(BigUint::parse_bytes(&[0xff], 10), None);
    assert_eq!(Integer::parse_bytes(&[0xff], 10), None);
}

#[test]
fn signed_bytes_preserve_minimal_twos_complement_boundaries() {
    let examples: &[(i128, &[u8])] = &[
        (-32769, &[0xff, 0x7f, 0xff]),
        (-32768, &[0x80, 0x00]),
        (-259, &[0xfe, 0xfd]),
        (-256, &[0xff, 0x00]),
        (-255, &[0xff, 0x01]),
        (-129, &[0xff, 0x7f]),
        (-128, &[0x80]),
        (-127, &[0x81]),
        (-1, &[0xff]),
        (0, &[0]),
        (127, &[0x7f]),
        (128, &[0x00, 0x80]),
        (255, &[0x00, 0xff]),
        (256, &[0x01, 0x00]),
        (32767, &[0x7f, 0xff]),
        (32768, &[0x00, 0x80, 0x00]),
        (i128::MIN, &i128::MIN.to_be_bytes()),
        (i128::MAX, &i128::MAX.to_be_bytes()),
    ];

    for &(native, big_endian) in examples {
        let value = Integer::from(native);
        let little_endian: Vec<_> = big_endian.iter().rev().copied().collect();
        assert_eq!(value.to_signed_bytes_be(), big_endian);
        assert_eq!(value.to_signed_bytes_le(), little_endian);
        assert_eq!(Integer::from_signed_bytes_be(big_endian), value);
        assert_eq!(Integer::from_signed_bytes_le(&little_endian), value);

        let sign_extension = if native < 0 { 0xff } else { 0 };
        let mut padded = vec![sign_extension; 19];
        padded.extend_from_slice(big_endian);
        assert_eq!(Integer::from_signed_bytes_be(&padded), value);
        padded.reverse();
        assert_eq!(Integer::from_signed_bytes_le(&padded), value);
    }

    assert_eq!(Integer::from_signed_bytes_be(&[]), Integer::ZERO);
    assert_eq!(Integer::from_signed_bytes_le(&[]), Integer::ZERO);
}

#[test]
fn unsigned_magnitudes_and_zero_are_canonical() {
    assert_eq!(BigUint::ZERO.to_bytes_be(), [0]);
    assert_eq!(BigUint::ZERO.to_bytes_le(), [0]);
    assert_eq!(Integer::ZERO.to_bytes_be(), (Sign::NoSign, vec![0]));
    assert_eq!(Integer::ZERO.to_bytes_le(), (Sign::NoSign, vec![0]));
    assert_eq!(Integer::from_bytes_be(Sign::NoSign, &[1]), Integer::ZERO);
    assert_eq!(Integer::from_bytes_le(Sign::Minus, &[]), Integer::ZERO);

    let bytes: Vec<_> = (1..=25).collect();
    let be_reversed: Vec<_> = bytes.iter().rev().copied().collect();
    let magnitude = BigUint::from_bytes_le(&bytes);
    assert_eq!(magnitude.to_bytes_be(), be_reversed);
    assert_eq!(magnitude.to_bytes_le(), bytes);
    assert_eq!(BigUint::from_bytes_be(&be_reversed), magnitude);

    let negative = Integer::from_bytes_be(Sign::Minus, &be_reversed);
    assert_eq!(negative.to_bytes_le(), (Sign::Minus, bytes));
    assert_eq!(negative.magnitude(), &magnitude);
    assert_eq!(
        Integer::from_signed_bytes_be(&negative.to_signed_bytes_be()),
        negative
    );
}

#[test]
fn numeric_digits_match_native_arithmetic_in_every_radix() {
    let native = 0xFEDC_BA98_7654_3210_0123_4567_89AB_CDEFu128;
    let value = BigUint::from(native);
    let signed = Integer::from_biguint(Sign::Minus, value.clone());
    for radix in 2..=256u32 {
        let base = u128::from(radix);
        let mut remaining = native;
        let mut le = Vec::new();
        while remaining != 0 {
            le.push((remaining % base) as u8);
            remaining /= base;
        }
        let mut be = le.clone();
        be.reverse();

        assert_eq!(value.to_radix_le(radix), le);
        assert_eq!(value.to_radix_be(radix), be);
        assert_eq!(BigUint::from_radix_le(&le, radix), Some(value.clone()));
        assert_eq!(BigUint::from_radix_be(&be, radix), Some(value.clone()));
        assert_eq!(signed.to_radix_le(radix), (Sign::Minus, le.clone()));
        assert_eq!(signed.to_radix_be(radix), (Sign::Minus, be.clone()));
        assert_eq!(
            Integer::from_radix_le(Sign::Minus, &le, radix),
            Some(signed.clone())
        );
        assert_eq!(
            Integer::from_radix_be(Sign::Minus, &be, radix),
            Some(signed.clone())
        );
        assert_eq!(
            Integer::from_radix_be(Sign::NoSign, &be, radix),
            Some(Integer::ZERO)
        );

        assert_eq!(BigUint::ZERO.to_radix_be(radix), [0]);
        assert_eq!(BigUint::from_radix_le(&[], radix), Some(BigUint::ZERO));
        assert_eq!(BigUint::from_radix_be(&[0, 0], radix), Some(BigUint::ZERO));
        if radix < 256 {
            assert_eq!(BigUint::from_radix_be(&[radix as u8], radix), None);
            assert_eq!(
                Integer::from_radix_le(Sign::NoSign, &[radix as u8], radix),
                None
            );
        }
    }
}

#[test]
fn large_radix_conversions_preserve_internal_zeroes() {
    let text = format!("1{}2345{}6789", "0".repeat(800), "0".repeat(1024));
    let value = BigUint::from_str_radix(&text, 10).unwrap();
    let expected = BigUint::from(10u64).pow(1832)
        + BigUint::from(2345u64) * BigUint::from(10u64).pow(1028)
        + BigUint::from(6789u64);
    assert_eq!(value, expected);
    assert_eq!(value.to_str_radix(10), text);

    let signed = Integer::from_biguint(Sign::Minus, value.clone());
    assert_eq!(signed.to_str_radix(10), format!("-{text}"));
    for radix in [2, 3, 5, 8, 16, 31, 32, 36, 159, 255, 256] {
        let mut digits = value.to_radix_be(radix);
        assert_ne!(digits.first(), Some(&0));
        assert_eq!(BigUint::from_radix_be(&digits, radix), Some(value.clone()));
        digits.reverse();
        assert_eq!(value.to_radix_le(radix), digits);
        assert_eq!(BigUint::from_radix_le(&digits, radix), Some(value.clone()));
        if radix <= 36 {
            let formatted = signed.to_str_radix(radix);
            assert_eq!(
                Integer::from_str_radix(&formatted, radix),
                Ok(signed.clone())
            );
        }
    }
}

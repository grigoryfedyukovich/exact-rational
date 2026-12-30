use exact_rational::Integer;

fn integer(decimal: &str) -> Integer {
    decimal.parse().unwrap()
}

#[test]
fn division_rounding_and_zero_divisors() {
    for (a, b, trunc, floor, euclid) in [
        (7, 3, (2, 1), (2, 1), (2, 1)),
        (7, -3, (-2, 1), (-3, -2), (-2, 1)),
        (-7, 3, (-2, -1), (-3, 2), (-3, 2)),
        (-7, -3, (2, -1), (2, -1), (3, 2)),
        (6, -3, (-2, 0), (-2, 0), (-2, 0)),
        (-6, 3, (-2, 0), (-2, 0), (-2, 0)),
        (-6, -3, (2, 0), (2, 0), (2, 0)),
        (0, -3, (0, 0), (0, 0), (0, 0)),
        (1, -3, (0, 1), (-1, -2), (0, 1)),
        (-1, 3, (0, -1), (-1, 2), (-1, 2)),
        (-1, -3, (0, -1), (0, -1), (1, 2)),
    ] {
        let (a, b) = (Integer::from(a), Integer::from(b));
        let pair = |(q, r)| (Integer::from(q), Integer::from(r));
        assert_eq!(a.checked_div_rem(&b), Some(pair(trunc)));
        assert_eq!(a.checked_div_mod_floor(&b), Some(pair(floor)));
        assert_eq!(a.checked_div_rem_euclid(&b), Some(pair(euclid)));
        assert_eq!(a.checked_div(&b), Some(Integer::from(trunc.0)));
        assert_eq!(a.checked_rem(&b), Some(Integer::from(trunc.1)));
        assert_eq!(a.checked_div_floor(&b), Some(Integer::from(floor.0)));
        assert_eq!(a.checked_mod_floor(&b), Some(Integer::from(floor.1)));
    }

    for a in [Integer::ZERO, Integer::ONE, Integer::from(u128::MAX).pow(2)] {
        assert_eq!(a.checked_div_rem(&Integer::ZERO), None);
        assert_eq!(a.checked_div_mod_floor(&Integer::ZERO), None);
        assert_eq!(a.checked_div_rem_euclid(&Integer::ZERO), None);
        assert_eq!(a.checked_div(&Integer::ZERO), None);
        assert_eq!(a.checked_rem(&Integer::ZERO), None);
        assert_eq!(a.checked_div_floor(&Integer::ZERO), None);
        assert_eq!(a.checked_mod_floor(&Integer::ZERO), None);
    }
}

#[test]
fn division_promotes_signed_primitive_minima() {
    for (minimum, magnitude) in [
        (Integer::from(i64::MIN), Integer::from(1u64 << 63)),
        (Integer::from(i128::MIN), Integer::from(1u128 << 127)),
    ] {
        assert_eq!(
            minimum.checked_div_rem(&Integer::MINUS_ONE),
            Some((magnitude, Integer::ZERO))
        );
    }
}

#[test]
fn wide_division_matches_decimal_reference_vectors() {
    let dividend = integer(concat!(
        "2293498615990071511610820895302086940796564989218497937620682285497",
        "609191474146139398837396665837962658523"
    ));
    for (divisor, quotient, remainder) in [
        (
            "97",
            concat!(
                "2364431562876362383103939067321739114223262875482987564557404418038",
                "7723623444805560812756666658123326376"
            ),
            "51",
        ),
        (
            "2417851639229258349412709",
            "948568795032094272909753451358700525819444649029973939594880505791261100296110080",
            "1091160672747651803",
        ),
        (
            "12554203470773361527671578846415332832204710888928069026245",
            "182687704666362864775460604089535377456991567875",
            "12554203388015831313809201103131679179645184900910888779148",
        ),
    ] {
        let (divisor, quotient, remainder) =
            (integer(divisor), integer(quotient), integer(remainder));
        assert_eq!(
            dividend.checked_div_rem(&divisor),
            Some((quotient.clone(), remainder.clone()))
        );
        assert_eq!(
            dividend.negated().checked_div_rem(&divisor),
            Some((quotient.negated(), remainder.negated()))
        );
        assert_eq!(
            dividend.negated().checked_rem(&divisor),
            Some(remainder.negated())
        );
        assert_eq!(
            dividend.checked_div_mod_floor(&divisor.negated()),
            Some((
                quotient.negated().sub(&Integer::ONE),
                remainder.sub(&divisor)
            ))
        );
        assert_eq!(
            dividend
                .negated()
                .checked_div_rem_euclid(&divisor.negated()),
            Some((quotient.add(&Integer::ONE), divisor.sub(&remainder)))
        );
        assert_eq!(
            divisor.checked_div_rem(&dividend),
            Some((Integer::ZERO, divisor))
        );
    }
    assert_eq!(
        dividend.checked_div(&Integer::MINUS_ONE),
        Some(dividend.negated())
    );
}

#[test]
fn gcd_and_lcm_are_nonnegative_across_magnitude_boundaries() {
    let a = Integer::from(-54);
    let b = Integer::from(-24);
    assert_eq!(a.gcd(&b), Integer::from(6));
    assert_eq!(a.lcm(&b), Integer::from(216));
    assert_eq!(a.gcd(&Integer::ZERO), Integer::from(54));
    assert_eq!(Integer::ZERO.gcd(&a), Integer::from(54));
    assert_eq!(Integer::ZERO.gcd(&Integer::ZERO), Integer::ZERO);
    assert_eq!(a.lcm(&Integer::ZERO), Integer::ZERO);

    let a = Integer::from(u128::MAX);
    let b = Integer::from(u128::MAX - 1);
    assert_eq!(a.gcd(&b), Integer::ONE);
    assert_eq!(
        a.lcm(&b),
        integer("115792089237316195423570985008687907852249137564877748649067460185617825005570")
    );

    let a = integer(concat!(
        "-895897896871121684222976912227377711248658200776990334578711640",
        "1523948992083750463250116714069804187705"
    ));
    let b = integer(concat!(
        "33374797436264220037422214158899251822052766838756103349702493565940",
        "168902174975153010261360735"
    ));
    let expected_gcd = integer("6277101735386680763835789423207666416102355444464034512915");
    let expected_lcm = integer(concat!(
        "4763410263543689317904048507374826520819513515768455291869342987398",
        "2782754412615527353605957833255764366417906205430970577610317169751490845"
    ));
    assert_eq!(a.gcd(&b), expected_gcd);
    assert_eq!(b.gcd(&a), expected_gcd);
    assert_eq!(a.lcm(&b), expected_lcm);
    assert_eq!(b.lcm(&a), expected_lcm);
    assert_eq!(a.lcm(&Integer::ONE), a.abs());
    assert_eq!(Integer::ONE.lcm(&a), a.abs());
}

#[test]
fn powers_handle_zero_sign_and_promotion() {
    assert_eq!(Integer::ZERO.pow(0), Integer::ONE);
    assert_eq!(Integer::ZERO.pow(u32::MAX), Integer::ZERO);
    assert_eq!(Integer::MINUS_ONE.pow(u32::MAX), Integer::MINUS_ONE);
    assert_eq!(Integer::MINUS_ONE.pow(u32::MAX - 1), Integer::ONE);
    assert_eq!(Integer::from(-12).pow(4), Integer::from(20_736));
    assert_eq!(Integer::from(2).pow(127), Integer::from(1u128 << 127));
    assert_eq!(
        Integer::from(-2).pow(129),
        integer("-680564733841876926926749214863536422912")
    );
    let base = integer("-340282366920938463463374607431768211457");
    assert_eq!(base.pow(1), base);
    assert_eq!(
        base.pow(3),
        integer(concat!(
            "-39402006196394479212279040100143613805427115538177395254219006359",
            "271785495058041412511950762393678516652662683860993"
        ))
    );
}

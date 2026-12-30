#![forbid(unsafe_code)]
use exact_rational::{Integer as Z, Rational as Q};
use std::collections::HashSet;

#[test]
fn canonical_signed_boundaries_and_conversions() {
    for s in [
        "", " ", "--2", "++1", "+-1", "-+1", "1/1", "4.0", "1 ", "١", "_1",
    ] {
        assert!(s.parse::<Z>().is_err(), "{s}");
    }
    let zeros: HashSet<_> = [
        Z::ZERO,
        -Z::ZERO,
        "-000".parse().unwrap(),
        Z::from_words_le(true, vec![0; 4]),
    ]
    .into_iter()
    .collect();
    assert_eq!(zeros.len(), 1);
    for n in [
        i128::MIN,
        i64::MIN as i128,
        -1,
        0,
        1,
        i64::MAX as i128,
        i128::MAX,
    ] {
        let z = Z::from(n);
        assert!(z.is_inline());
        assert_eq!(z.to_i128(), Some(n));
        assert_eq!(z.to_i64(), i64::try_from(n).ok());
        assert_eq!(z.to_u64(), u64::try_from(n).ok());
        assert_eq!(z.to_usize(), usize::try_from(n).ok());
        assert_eq!(z.to_string().parse::<Z>().unwrap(), z);
        assert_eq!(z.signum_i8(), n.signum() as i8);
        assert_eq!(z.signum(), Z::from(n.signum()));
        assert_eq!(z.abs().to_u128(), Some(n.unsigned_abs()));
    }
    assert_eq!(i8::try_from(Z::from(-128)), Ok(-128));
    assert!(u8::try_from(&Z::MINUS_ONE).is_err());
    assert!(i128::try_from(-Z::from(i128::MIN)).is_err());
    let x = Z::from(u128::MAX);
    assert_eq!(x.to_u128(), Some(u128::MAX));
    assert_eq!(x.to_i128(), None);
    assert_eq!((-&x).to_i128(), None);
    let next = &x + Z::ONE;
    assert_eq!(next.clone().into_words_le(), (false, vec![0, 0, 1]));
    assert!(!next.is_inline());
    assert_eq!(&next - &Z::ONE, x);
    assert!((&next - &Z::ONE).is_inline());
    assert_eq!(-&next + &x, Z::MINUS_ONE);
    assert_eq!(&x - &next, Z::MINUS_ONE);
    assert_eq!(&next * &Z::ZERO, Z::ZERO);
    let sq = &x * &x;
    assert_eq!(
        sq.into_words_le(),
        (false, vec![1, 0, u64::MAX - 1, u64::MAX])
    );
    assert_eq!(
        (&next + &x).into_words_le(),
        (false, vec![u64::MAX, u64::MAX, 1])
    );
    let n = Z::from_words_le(true, vec![1, 0, 0, 1, 0]);
    assert_eq!(
        n.with_words_le(|neg, words| (neg, words.to_vec())),
        (true, vec![1, 0, 0, 1])
    );
    let mut m = n.clone();
    m += &x;
    m -= &x;
    m *= Z::from(-3);
    m /= &Z::from(-3);
    assert_eq!(m, n);
    m %= &n;
    assert_eq!(m, Z::ZERO);
    assert_eq!([&next, &x].into_iter().sum::<Z>(), &next + &x);
    assert_eq!(
        [next.clone(), x.clone()].into_iter().product::<Z>(),
        &next * &x
    );
}

#[test]
fn fractions_and_integer_rounding() {
    assert_eq!(Q::from_integers(Z::ZERO, Z::ZERO), None);
    for a in -20i64..=20 {
        for b in 1i64..=15 {
            let q = Q::from_integers(Z::from(-a), Z::from(-b)).unwrap();
            assert_eq!(q, Q::new(a.into(), b.into()).unwrap());
            assert_eq!(q.floor(), Z::from(a.div_euclid(b)));
            assert_eq!(q.ceil(), Z::from(-(-a).div_euclid(b)));
            assert_eq!(q.trunc(), Z::from(a / b));
            assert_eq!(q.to_integer_exact(), (a % b == 0).then_some(Z::from(a / b)));
            assert_eq!(q.clone().into_integers(), (q.numerator(), q.denominator()));
        }
    }
    let huge = Z::from(10).pow(90);
    let n = &huge * Z::from(7) + Z::ONE;
    for value in [Z::from(i128::MIN), Z::from(u128::MAX), n.clone(), -&n] {
        let q = Q::from(&value);
        assert_eq!(q.to_integer_exact().unwrap(), value);
        assert_eq!(q.clone().into_integers(), (value.clone(), Z::ONE));
        assert_eq!(q.floor(), value);
        assert_eq!(q.ceil(), value);
    }
    let q = Q::from_integers(-&n, huge.clone()).unwrap();
    assert_eq!(q.floor(), Z::from(-8));
    assert_eq!(q.ceil(), Z::from(-7));
    assert_eq!(q.trunc(), Z::from(-7));
    assert_eq!(q.into_integers(), (-n, huge.clone()));
    let reduced = Q::from_integers(&huge * Z::from(6), &huge * Z::from(-9)).unwrap();
    assert_eq!(reduced.as_inline(), Some((-2, 3)));
}

#[test]
fn signed_decimal_formatting() {
    assert_eq!(format!("{:+05}", Z::from(7)), "+0007");
    assert_eq!(format!("{:05}", Z::from(-7)), "-0007");
    let big = Z::from(10).pow(45);
    assert_eq!(format!("{big:+050}"), format!("+000{big}"));
}

#[test]
fn signed_quotient_convenience_methods() {
    for a in -20..=20 {
        for b in -10..=10 {
            let (x, y) = (Z::from(a), Z::from(b));
            if b == 0 {
                assert_eq!(x.checked_div_ceil(&y), None);
                continue;
            }
            assert_eq!(x.div_rem(&y), (Z::from(a / b), Z::from(a % b)));
            assert_eq!(x.div_mod_floor(&y), (x.div_floor(&y), x.mod_floor(&y)));
            assert_eq!(x.div_ceil(&y), -(-&x).div_floor(&y));
        }
    }
}

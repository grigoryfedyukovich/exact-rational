#![forbid(unsafe_code)]
// Exercise the entire local graph using the same public interfaces as an application.
// Keep the reference and local trait identities separate in this binary.
use local_bigint::BigInt as Z;
use local_integer::Integer as _;
use local_rational::BigRational as Q;
use num_bigint::BigInt as Ref;
use num_integer::Integer as _;
type RefQ = num_rational::Ratio<Ref>;

fn pair(seed: &mut u64, len: usize) -> (Z, Ref) {
    let mut data = Vec::with_capacity(len);
    while data.len() < len {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        data.extend_from_slice(&seed.to_le_bytes());
    }
    data.truncate(len);
    (
        Z::from_signed_bytes_le(&data),
        Ref::from_signed_bytes_le(&data),
    )
}

fn check(actual: Q, expected: RefQ) {
    assert_eq!(
        actual.numer().to_signed_bytes_le(),
        expected.numer().to_signed_bytes_le()
    );
    assert_eq!(
        actual.denom().to_signed_bytes_le(),
        expected.denom().to_signed_bytes_le()
    );
}

#[test]
fn mixed_rows_and_bezout() {
    let mut seed = 0x21e7_0321_90a2_d389;
    let lengths = [1, 2, 7, 8, 15, 16, 17, 24, 32, 48, 64];
    for i in 0..4096 {
        let mut next = |offset| pair(&mut seed, lengths[(i + offset) % lengths.len()]);
        let (x, a) = next(0usize);
        let (mut y, mut b) = next(4);
        let (mut z, mut c) = next(7);
        if y == Z::ZERO {
            (y, b) = (Z::ONE, 1.into());
        }
        if z == Z::ZERO {
            (z, c) = (Z::MINUS_ONE, (-1).into());
        }
        let cert = x.extended_gcd(&y);
        assert_eq!(
            cert.gcd.to_signed_bytes_le(),
            a.gcd(&b).to_signed_bytes_le()
        );
        assert_eq!(cert.x * &x + cert.y * &y, cert.gcd);
        let (q, r) = local_integer::Integer::div_mod_floor(&x, &y);
        let (s, t) = a.div_mod_floor(&b);
        assert_eq!(q.to_signed_bytes_le(), s.to_signed_bytes_le());
        assert_eq!(r.to_signed_bytes_le(), t.to_signed_bytes_le());
        let u = Q::new(x.clone(), y.clone());
        let v = Q::new(y, z.clone());
        let k = Q::new(x, z);
        let p = RefQ::new(a.clone(), b.clone());
        let d = RefQ::new(b, c.clone());
        let w = RefQ::new(a, c);
        assert_eq!(u.cmp(&v), p.cmp(&d));
        check(&u - &v * &k, &p - &d * &w);
        check(&u / &v, &p / &d);
        check((&u + &k).floor(), (&p + &w).floor());
    }
    println!(
        "4096 signed input triples passed GCD, Bézout, floor division, ratio ordering, row updates, division and floor checks"
    );
}

use num_bigint::BigInt as Z;
use num_integer::Integer;
use num_rational::Ratio as Q;

#[test]
fn exact_word_quotients_preserve_sign_and_truncation() {
    for width in [63, 64, 127, 128, 129, 192, 256, 512, 1024] {
        let n = (Z::ONE << (width as usize)) + 17u32;
        for divisor in [1u64, 2, 3, 1 << 32, 1 << 63, u64::MAX, 0x1234567812345678] {
            let d = Z::from(divisor);
            for q in [n.clone(), -&n] {
                for d in [d.clone(), -&d] {
                    let num = &q * &d;
                    assert_eq!(num.clone().div_exact(d.clone()), q);
                    let inexact = &num + 1u32;
                    assert_eq!(inexact.clone().div_exact(d.clone()), &inexact / &d);
                    assert_eq!(Q::new(num, d), Q::from_integer(q.clone()));
                }
            }
        }
    }
}

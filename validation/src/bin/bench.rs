#![forbid(unsafe_code)]
#[path = "../timing.rs"]
mod timing;
use exact_rational::Integer as Z;
use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
type BQ = num_rational::Ratio<BigInt>;
use std::hint::black_box as b;
use timing::measure;
fn big(words: &[u64]) -> BigInt {
    BigInt::new(
        Sign::Plus,
        words
            .iter()
            .flat_map(|&x| [x as u32, (x >> 32) as u32])
            .collect(),
    )
}
fn main() {
    eprintln!(
        "Storage in bytes on this target: Integer = {}, Rational = {}, BigInt = {}, BigRational = {}",
        std::mem::size_of::<Z>(),
        std::mem::size_of::<exact_rational::Rational>(),
        std::mem::size_of::<BigInt>(),
        std::mem::size_of::<BQ>()
    );
    timing::header();
    timing::fractions("Rational-0.1.4");
    let a = BQ::new(2347.into(), 3137.into());
    let c = BQ::new(2861.into(), 3533.into());
    let d = BQ::new((-537).into(), 193.into());
    measure("compare", 12, "BigRational", || b(&a).cmp(b(&c)));
    measure("sub_mul", 12, "BigRational", || b(&a) - (b(&c) * b(&d)));
    let (wa, wc) = timing::pair(256);
    let q = BQ::new(big(&wa), big(&wc));
    measure("mixed_compare", 256, "BigRational", || b(&a).cmp(b(&q)));
    for bits in [64, 127, 128, 256, 1024, 4096, 16384, 65536, 262144] {
        let (wa, wc) = timing::pair(bits);
        let (u, v) = (big(&wa), big(&wc));
        let (x, y) = (Z::from_words_le(false, wa), Z::from_words_le(false, wc));
        if bits <= 4096 {
            measure("whole_add", bits, "Integer", || b(&x).add(b(&y)));
            measure("whole_add", bits, "BigInt", || b(&u) + b(&v));
        }
        measure("whole_mul", bits, "Integer", || b(&x).mul(b(&y)));
        measure("whole_mul", bits, "BigInt", || b(&u) * b(&v));
        if matches!(bits, 64 | 128 | 1024) {
            let (divisor, _) = timing::pair(bits / 2);
            let ud = big(&divisor);
            let xd = Z::from_words_le(false, divisor);
            measure("div_rem", bits, "Integer", || {
                b(&x).checked_div_rem(b(&xd)).unwrap()
            });
            measure("div_rem", bits, "BigInt", || b(&u).div_rem(b(&ud)));
            measure("gcd", bits, "Integer", || b(&x).gcd(b(&y)));
            measure("gcd", bits, "BigInt", || b(&u).gcd(b(&v)));
            measure("shift_right", bits, "Integer", || b(&x) >> b(17usize));
            measure("shift_right", bits, "BigInt", || b(&u) >> b(17usize));
        }
    }
}

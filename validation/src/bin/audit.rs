#![forbid(unsafe_code)]
// The same source runs against the previous release with rustc and no features.
#[allow(dead_code)]
#[path = "../timing.rs"]
mod timing;
use exact_rational::Integer as Z;
#[cfg(feature = "reference")]
use num_integer::Integer as _;
use std::hint::black_box as b;
use timing::measure;
#[cfg(feature = "reference")]
fn big(words: &[u64]) -> num_bigint::BigInt {
    num_bigint::BigInt::new(
        num_bigint::Sign::Plus,
        words
            .iter()
            .flat_map(|&x| [x as u32, (x >> 32) as u32])
            .collect(),
    )
}
fn main() {
    timing::header();
    let kind = if option_env!("CARGO_PKG_VERSION").is_some() {
        "Integer-0.1.4"
    } else {
        "Integer-0.1.3"
    };
    for bits in [128, 256, 2048, 4096, 16_384, 65_536, 131_103, 262_144] {
        let (a, c) = timing::pair(bits);
        // Use separate random words. Restarting the generator at half size
        // would reuse the high half of the dividend as the divisor.
        let divisor_bits = bits / 2;
        let mut d = c[..divisor_bits.div_ceil(64)].to_vec();
        let high = d.last_mut().unwrap();
        let top = 1u64 << ((divisor_bits - 1) % 64);
        *high = (*high & (top - 1)) | top;
        #[cfg(feature = "reference")]
        let (p, q, r) = (big(&a), big(&c), big(&d));
        let (x, y, z) = (
            Z::from_words_le(false, a),
            Z::from_words_le(false, c),
            Z::from_words_le(false, d),
        );
        let neg = -&x;
        measure("div_rem", bits, kind, || {
            b(&x).checked_div_rem(b(&z)).unwrap()
        });
        measure("xor", bits, kind, || b(&x) ^ b(&y));
        measure("negative_and", bits, kind, || b(&neg) & b(&y));
        measure("decimal", bits, kind, || b(&x).to_string());
        if bits == 128 {
            measure("add", bits, kind, || b(&x) + b(&y));
        }
        if bits == 262144 {
            // Almost-equal inputs should use the short-quotient path.
            let near = &y >> 97usize;
            let sparse = (&Z::ONE << (bits / 2 - 1)) + 1u8;
            measure("div_short_quotient", bits, kind, || b(&x).div_rem(b(&near)));
            measure("div_sparse", bits, kind, || b(&x).div_rem(b(&sparse)));
            let positive =
                exact_rational::Rational::from_integers(&x * 2u8 + 1u8, Z::from(2)).unwrap();
            let text = positive.to_string();
            assert_eq!(text.parse::<exact_rational::Rational>().unwrap(), positive);
            let native = if option_env!("CARGO_PKG_VERSION").is_some() {
                "Rational-0.1.4"
            } else {
                "Rational-0.1.3"
            };
            measure("format_half_integer", bits, native, || {
                b(&positive).to_string()
            });
            measure("parse_half_integer", bits, native, || {
                b(&text).parse::<exact_rational::Rational>().unwrap()
            });
            measure("mul", bits, kind, || b(&x) * b(&y));
        }
        #[cfg(feature = "reference")]
        {
            let negative = -&p;
            let reference = "num-bigint-0.5.1";
            assert_eq!(x.to_string(), p.to_string());
            assert_eq!((&neg & &y).to_string(), (&negative & &q).to_string());
            assert_eq!((&x ^ &y).to_string(), (&p ^ &q).to_string());
            let (u, v) = x.checked_div_rem(&z).unwrap();
            let (s, t) = p.div_rem(&r);
            assert_eq!(
                (u.to_string(), v.to_string()),
                (s.to_string(), t.to_string())
            );
            measure("div_rem", bits, reference, || b(&p).div_rem(b(&r)));
            measure("xor", bits, reference, || b(&p) ^ b(&q));
            measure("negative_and", bits, reference, || b(&negative) & b(&q));
            measure("decimal", bits, reference, || b(&p).to_string());
            if bits == 128 {
                measure("add", bits, reference, || b(&p) + b(&q));
            }
            if bits == 262144 {
                let near = &q >> 97usize;
                let sparse = (num_bigint::BigInt::from(1u8) << (bits / 2 - 1)) + 1u8;
                measure("div_short_quotient", bits, reference, || {
                    b(&p).div_rem(b(&near))
                });
                measure("div_sparse", bits, reference, || b(&p).div_rem(b(&sparse)));
                measure("mul", bits, reference, || b(&p) * b(&q));
            }
        }
    }
}

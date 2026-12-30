#![forbid(unsafe_code)]
// Compare every float-to-integer ToPrimitive method across both trait sources.
// Include the exact endpoints and their immediate representable neighbours.
use num_traits::ToPrimitive as Reference;
use safe_num_traits::ToPrimitive as Local;

fn main() {
    let mut count = 0usize;
    macro_rules! check {
        ($f:expr; $($method:ident),+) => {{
            let value = std::hint::black_box($f);
            $(
                assert_eq!(Local::$method(&value), Reference::$method(&value),
                    "{}({value:?})", stringify!($method));
                count += 1;
            )+
        }};
        ($f:expr) => {check!($f; to_i8, to_i16, to_i32, to_i64, to_i128, to_isize,
            to_u8, to_u16, to_u32, to_u64, to_u128, to_usize)};
    }
    for v in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        -0.75,
        0.75,
    ] {
        check!(v);
        check!(v as f32);
    }
    for exp in [0, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128] {
        let p = 2f64.powi(exp);
        for v in [p, -p, -p - 1.0] {
            for n in [v.next_down(), v, v.next_up()] {
                check!(n);
            }
            let f = v as f32;
            for n in [f.next_down(), f, f.next_up()] {
                check!(n);
            }
        }
    }
    let mut seed = 0x12e4_e516_9705_ab25u64;
    for _ in 0..100_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        check!(f64::from_bits(seed));
        check!(f32::from_bits(seed as u32));
    }
    println!("{count} local vs registry num-traits float-to-integer comparisons passed");
}

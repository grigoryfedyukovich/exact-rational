use exact_rational::Rational as Q;
use std::{hint::black_box as b, time::Instant};

pub fn pair(size: usize) -> (Vec<u64>, Vec<u64>) {
    let mut seed = 0x718b_7b26_8ad0_2741u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut value = || {
        let mut words: Vec<_> = (0..size.div_ceil(64)).map(|_| next()).collect();
        let hi = words.last_mut().unwrap();
        let n = (size - 1) % 64;
        *hi = (*hi & ((1u64 << n) - 1)) | (1u64 << n);
        words
    };
    (value(), value())
}

fn time<R>(n: u64, f: &mut impl FnMut() -> R) -> u128 {
    let start = Instant::now();
    for _ in 0..n {
        drop(b(f()));
    }
    start.elapsed().as_nanos()
}

// An adaptive warmup then the median of nine batches. Inputs are borrowed and
// black-boxed. The timed region includes creating and dropping the result.
pub fn measure<R>(name: &str, bits: usize, kind: &str, mut f: impl FnMut() -> R) {
    let mut count = 1;
    loop {
        let elapsed = time(count, &mut f);
        if elapsed >= 2_000_000 || count >= 1 << 25 {
            count = (count as u128 * 12_000_000 / elapsed.max(1)).clamp(1, 1 << 26) as u64;
            break;
        }
        count *= 2;
    }
    let mut samples = [0f64; 9];
    for sample in &mut samples {
        *sample = time(count, &mut f) as f64 / count as f64;
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{name},{bits},{kind},{count},{:.3},{:.3},{:.3}",
        samples[4], samples[0], samples[8]
    );
}

pub fn header() {
    println!("operation,bits,type,iterations_per_batch,median_ns,min_ns,max_ns");
}
pub fn fractions(name: &str) {
    let a = Q::new(2347, 3137).unwrap();
    let c = Q::new(2861, 3533).unwrap();
    let d = Q::new(-537, 193).unwrap();
    measure("compare", 12, name, || b(&a).cmp(b(&c)));
    measure("sub_mul", 12, name, || b(&a).sub_mul(b(&c), b(&d)));
    let (wa, wc) = pair(256);
    let q = Q::from_words_le(false, wa, wc).unwrap();
    measure("mixed_compare", 256, name, || b(&a).cmp(b(&q)));
    for bits in [128, 1024, 4096, 16384, 65536, 262144] {
        let (wa, wc) = pair(bits);
        let x = Q::from_words_le(false, wa, vec![1]).unwrap();
        let y = Q::from_words_le(false, wc, vec![1]).unwrap();
        if bits <= 4096 {
            measure("whole_add", bits, name, || b(&x).add(b(&y)));
        }
        measure("whole_mul", bits, name, || b(&x).mul(b(&y)));
    }
}

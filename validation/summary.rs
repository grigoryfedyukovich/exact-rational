#![forbid(unsafe_code)]
// Aggregate three runs of each timing executable. Run from validation/.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};
fn main() {
    let mut medians = BTreeMap::new();
    for version in ["old", "new"] {
        for round in 1..=3 {
            let mut seen = BTreeSet::new();
            let csv = fs::read_to_string(format!("results/{version}-{round}.csv")).unwrap();
            for row in csv.lines().skip(1) {
                let c: Vec<_> = row.split(',').collect();
                assert_eq!(c.len(), 7);
                let key = (
                    c[0].to_owned(),
                    c[1].parse::<usize>().unwrap(),
                    c[2].to_owned(),
                );
                assert!(seen.insert(key.clone()));
                medians
                    .entry(key)
                    .or_insert_with(Vec::new)
                    .push(c[4].parse::<f64>().unwrap());
            }
        }
    }
    println!("operation,bits,type,median_of_three_ns");
    for ((op, bits, kind), mut numbers) in medians {
        assert_eq!(numbers.len(), 3);
        numbers.sort_by(f64::total_cmp);
        println!("{op},{bits},{kind},{:.3}", numbers[1]);
    }
}

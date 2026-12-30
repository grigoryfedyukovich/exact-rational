#![forbid(unsafe_code)]
#[path = "src/timing.rs"]
mod timing;
fn main() {
    timing::header();
    timing::fractions("Rational-0.1.0");
}

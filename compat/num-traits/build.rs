#![forbid(unsafe_code)]
// The selected Rust 1.101 toolchain supports total_cmp without a build probe.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_total_cmp)");
    println!("cargo:rustc-cfg=has_total_cmp");
    println!("cargo:rerun-if-changed=build.rs");
}

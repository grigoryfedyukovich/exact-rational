#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

cargo build --locked --offline --release --all-features
cargo test --locked --offline
cargo test --locked --offline --all-features
cargo test --locked --offline --no-default-features
cargo test --locked --offline --no-default-features --features num-compat

for manifest in compat/{num-bigint,num-integer,num-rational,num-traits}/Cargo.toml; do
    cargo test --locked --offline --all-features --manifest-path "$manifest"
done

cargo test --locked --offline --manifest-path compat/consumer/Cargo.toml
cargo test --locked --offline --all-features --manifest-path compat/consumer/Cargo.toml
cargo test --locked --offline --manifest-path validation/alloc-consumer/Cargo.toml
cargo test --locked --offline --manifest-path validation/upstream/Cargo.toml
cargo test --locked --offline --doc --manifest-path validation/bigint-docs/Cargo.toml

RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" \
    cargo doc --locked --offline --no-deps --all-features

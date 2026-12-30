# Numeric test sources

Run `bash scripts/check.sh` from the repository root to reproduce the CI build, tests, and documentation checks with Rust 1.100.1 or later. The test projects have their own lockfiles and use local dependencies.

| Project | Coverage |
| --- | --- |
| `compat/consumer` | Consumer imports and arithmetic through `Ratio<BigInt>`, with a second check of the `BigRational` alias |
| `validation/alloc-consumer` | `no_std` with `alloc` across all four compatibility packages |
| `validation/upstream` | Upstream integer integration tests against the local facade |
| `validation/bigint-docs` | Replayed documentation examples from `num-bigint` |

Run suites individually from the repository root when investigating a failure.

```sh
cargo test --locked --offline --manifest-path compat/consumer/Cargo.toml
cargo test --locked --offline --manifest-path compat/consumer/Cargo.toml --features ratio-alias
cargo test --locked --offline --manifest-path validation/alloc-consumer/Cargo.toml
cargo test --locked --offline --manifest-path validation/upstream/Cargo.toml
cargo test --locked --offline --manifest-path validation/bigint-docs/Cargo.toml --doc
```

The upstream integration tests and documentation examples retain their license notices in [upstream](upstream/) and [bigint-docs](bigint-docs/). The programs in `src/`, `combinations.rs`, `baseline.rs`, and `summary.rs` are reference and benchmark sources from the original archive. To rerun those historical comparisons, use a separate copy of the 0.1.4 validation project with its original manifest and registry dependencies.

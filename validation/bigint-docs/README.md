# Upstream `num-bigint` documentation replay

This fixture runs the public Rust examples in the released `num-bigint` 0.5.1 documentation with its default feature set. The local `num-bigint`, `num-integer`, and `num-traits` packages supply the dependencies. Each Markdown heading identifies the source file and line range in the published crate. The examples preserve rustdoc's hidden lines and their original code.

The fixture contains 34 examples, including one from the crate documentation, 19 from `BigInt` methods, and 14 from `BigUint` methods. The crate-level random-number example requires the optional `rand_0_10` feature and is ignored by upstream rustdoc with default features. The TOML fences in `README.md` and `src/lib.rs` contain dependency declarations.

From the exact-rational repository root, run the fixture and inspect its dependency paths.

```sh
cargo test --offline --locked --manifest-path validation/bigint-docs/Cargo.toml --doc
cargo tree --offline --locked --manifest-path validation/bigint-docs/Cargo.toml
```

To regenerate the fixture, compile `extract.rs` with `rustc` and pass the unpacked `num-bigint` 0.5.1 package directory to it. The released source is available in Cargo's registry source cache after fetching the dependency for `validation/Cargo.toml`.

```sh
rustc --edition 2024 validation/bigint-docs/extract.rs -o /tmp/num-bigint-doc-extract
/tmp/num-bigint-doc-extract /path/to/num-bigint-0.5.1 > /tmp/num-bigint-doc-examples.md
diff -u validation/bigint-docs/examples.md /tmp/num-bigint-doc-examples.md
```

The copied examples retain their upstream copyright and are available under the Apache License, Version 2.0 or the MIT license, at your option. See `LICENSE-APACHE` and `LICENSE-MIT`.

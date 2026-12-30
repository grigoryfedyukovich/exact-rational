# Upstream integer integration tests

This offline test project compiles all eight unchanged integration files from the num-bigint 0.5.1 registry archive against the local import package. The complete tests directory includes the original helper modules. Only the tests, helpers and license notices were copied from the upstream crate. No upstream integer implementation is compiled here.

Run from the root of the extracted repository.

```sh
RUSTFLAGS=-Funsafe-code cargo test --offline --locked --release --manifest-path validation/upstream/Cargo.toml
```

The source archive was `num-bigint-0.5.1.crate`, SHA-256 `93e7820bc0a80a0238e650327316f929ba18d5be054b647490a3a6a339f3e7c0`. The upstream test files are used under the MIT option. The original MIT and Apache-2.0 license texts are included. Each test source and helper matched its cached registry counterpart byte for byte. The local package provides several inherent methods, so some upstream trait imports produce unused-import warnings.

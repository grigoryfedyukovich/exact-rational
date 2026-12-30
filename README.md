# exact-rational

[![CI and release](https://github.com/grigoryfedyukovich/exact-rational/actions/workflows/ci.yml/badge.svg)](https://github.com/grigoryfedyukovich/exact-rational/actions/workflows/ci.yml)

Arbitrary-precision integers and reduced fractions in safe Rust. Small values fit inline. Larger values use heap storage and return inline when they fit again. The library and its bundled compatibility crates compile with `unsafe_code` forbidden and have no crates.io dependencies.

## Applications

- **Symbolic math and constraint solving.** Keep coefficients and intermediate results exact during elimination, substitution, and bound propagation.
- **Computational geometry.** Use exact signs and comparisons for orientation, segment intersections, and rational coordinates.
- **Time and unit conversions.** Carry fractional frame durations, sample rates, and unit conversion factors through a calculation before rounding at the output boundary.
- **Proportional allocation.** Track exact shares and rates, then apply the application's rounding rule when converting to whole units.

## Safe Rust and alternatives

`exact-rational` performs its arithmetic in safe Rust, with no native arithmetic library or foreign-function interface. Other libraries make different implementation choices.

- **Rug** provides arbitrary-precision integers and rationals through GMP, with MPFR and MPC supporting its floating-point and complex types. The Rust bindings call those native libraries through FFI. [Rug documentation](https://docs.rs/rug/latest/rug/#using-rug)
- **`num-bigint` 0.5.1** implements big integers in Rust and contains `unsafe` blocks around its x86 and x86-64 add-with-carry intrinsics. [Upstream addition source](https://github.com/rust-num/num-bigint/blob/33c59ba44b7bdb09975b38a321b1b88c6a444005/src/biguint/addition.rs#L10-L38)

## Add to a project

Use Rust **1.100.1** or later. For development with a sibling checkout, add the path dependency below. Releases are distributed as Git tags and GitHub source archives.

```toml
[dependencies]
exact-rational = { path = "../exact-rational" }
```

For a Git dependency, use `exact-rational = { git = "https://github.com/grigoryfedyukovich/exact-rational.git", tag = "v0.2.0" }`.

```rust
use exact_rational::{Integer, Rational};

let power = &Integer::ONE << 200u32;
assert_eq!(power.bits(), 201);

let a: Rational = "-6/-8".parse().unwrap();
let b = Rational::new(1, 6).unwrap();
assert_eq!(a.add(&b).to_string(), "11/12");
assert_eq!(a.sub_mul(&b, &b).to_string(), "13/18");
assert!(a.checked_div(&Rational::ZERO).is_none());
```

| Type | Use |
| --- | --- |
| `Integer` (also exported as `BigInt`) | Signed arithmetic, bit operations, division with explicit rounding, and GCD and LCM. Magnitudes up to 128 bits fit inline. |
| `BigUint` | Unsigned arithmetic, bit operations, and byte and radix conversions. |
| `Rational` | Exact fraction arithmetic with a positive denominator, coprime parts, and a single representation for zero (`0/1`). A fraction fits inline when its reduced numerator fits `i64` and its denominator fits `u64`. |

The `std` feature is enabled by default. Set `default-features = false` for `no_std` builds with `alloc`. Enable `num-compat` for trait implementations against the local `num-traits` and `num-integer` packages. It also works with `default-features = false`.

## Numeric trait compatibility

Projects that use `num_rational::Ratio<num_bigint::BigInt>` can use the bundled compatibility crates. The local `num-bigint` facade exports this library's integer types, and the four packages share the same local trait definitions. See the [compatibility guide](compat/README.md) for dependency paths, features, and an example.

## Arithmetic and data exchange

| `Integer` division method | Quotient rounding | Remainder for `7` divided by `-3` |
| --- | --- | --- |
| `checked_div_rem` | Toward zero | `1` |
| `checked_div_mod_floor` | Toward negative infinity | `-2` |
| `checked_div_rem_euclid` | Chosen to give a nonnegative remainder | `1` |

All three satisfy `a = b × q + r` and `abs(r) < abs(b)`. Checked methods return `None` for a zero divisor. Integer division operators panic on zero. `Rational::new` and `Rational::from_integers` return `None` for a zero denominator. Use `floor`, `ceil`, or `trunc` to round a fraction and `to_integer_exact` to require an integral value.

Use `from_words_le` and `with_words_le` for little-endian 64-bit word transport. Word slices encode magnitudes. A separate flag records the sign for `Integer` and `Rational`. Zero has an empty magnitude, or an empty numerator magnitude for fractions, and a clear sign flag. For text, use `Display` and `FromStr`. The [arithmetic notes](docs/arithmetic.md) describe how values are stored and compared.

## Build, test, and release

```sh
rustup toolchain install
cargo build --locked --offline
bash scripts/check.sh
cargo fmt --all --check
cargo clippy --locked --offline --all-targets --all-features -- -D warnings
```

The check script builds the optimized library, tests every root feature combination, runs the compatibility and validation projects, and generates Rust API docs. See the [validation guide](validation/README.md) for individual commands. Open the generated API docs with `cargo doc --locked --offline --no-deps --all-features --open`.

GitHub Actions tests the minimum Rust version on Linux and stable Rust on Linux, macOS, and Windows. A pushed `v` tag matching the root `Cargo.toml` version publishes a GitHub release after the checks pass. Each release includes the source tree and its local compatibility crates through GitHub's source archives.

## License and provenance

The original `exact-rational` code and local `num-bigint` facade are [MIT-licensed](LICENSE-MIT). Adapted third-party packages and test inputs retain their own notices and license files. See the [compatibility provenance](compat/README.md#third-party-source-provenance), [validation guide](validation/README.md), and [source archive lineage](SOURCE_PROVENANCE.json).

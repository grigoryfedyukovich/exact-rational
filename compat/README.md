# Local compatibility packages

| Local package | Supplied version | Role |
|---|---|---|
| num-bigint 0.6.0 | 0.5.1 | Re-export exact-rational integer types with num-compat enabled |
| num-integer 0.2.0 | 0.1.47 | Integer traits and algorithms |
| num-rational 0.5.0 | 0.4.2 | Generic Ratio with the same local trait identities |
| num-traits 0.3.0 | 0.2.19 | Numeric traits and checked conversions |

## Dependency setup

Point all four dependencies at the same `exact-rational` checkout. Adjust the paths relative to your project's `Cargo.toml`.

```toml
[dependencies]
num-bigint = { path = "../exact-rational/compat/num-bigint" }
num-integer = { path = "../exact-rational/compat/num-integer" }
num-rational = { path = "../exact-rational/compat/num-rational" }
num-traits = { path = "../exact-rational/compat/num-traits" }
```

```rust
use num_bigint::BigInt;
use num_rational::Ratio;

let amount = Ratio::new(BigInt::from(6), BigInt::from(8));
assert_eq!(amount.to_string(), "3/4");
```

Use the same checkout throughout the dependency graph so `BigInt`, `Ratio`, and the numeric traits resolve to the same types each time. Commit the consuming project's `Cargo.lock` when it is an application. The `num-rational` feature `num-bigint`, enabled by default, also exposes its `BigRational` alias. See [the alloc-only consumer manifest](../validation/alloc-consumer/Cargo.toml) for a `no_std` configuration.

The integer facade supports arithmetic, comparisons, conversions, and numeric traits used by generic code such as `Ratio<T>`. All four local packages compile with `unsafe_code` forbidden. The manifests list the supported feature flags. Upstream optional integrations such as `serde`, `rand`, and `libm` are outside this distribution's compatibility scope.

## Third-party source provenance

The three adapted upstream packages retain their original MIT and Apache-2.0 license files and attribution in their respective directories. The upstream code is used under its MIT option. The local manifests set the tested compiler floor, disable publishing, select local paths, remove unused external options, and forbid unsafe code. Source adjustments also modernize primitive constants and expose the ratio parsing error through `core::error::Error` with or without `std`. Each package's original README describes upstream distribution options. The local manifests and this guide describe the shipped features.

| Original registry archive | SHA-256 before local edits |
| --- | --- |
| num-traits-0.2.19.crate | `071dfc062690e90b734c0b2273ce72ad0ffa95f0c74596bc250dcfd960262841` |
| num-integer-0.1.47.crate | `7ce2d95d4b3734dc35aa2f45e1aa22cd416814592a4f9d9205e11affd5b8e10b` |
| num-rational-0.4.2.crate | `f83d14da390562dca69fc84082e73e548e1ad308d24accdedd2720017cb37824` |

The direct parent is exact-rational-0.1.4.zip. PARENT.json records its SHA-256.

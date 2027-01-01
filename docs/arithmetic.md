# Arithmetic implementation

`Integer` stores a sign and an inline unsigned 128-bit magnitude, or a vector of little-endian 64-bit words. The sign and magnitude are normalized after operations, including when subtraction returns an inline value or zero. `bits()` and `magnitude_bit()` inspect the absolute value. `bit()`, arithmetic right shift, and signed bitwise operators follow infinite two's-complement semantics.

`Rational` stores a reduced fraction as an inline `i64` numerator and `u64` denominator when both fit. Wider values use a boxed pair of magnitudes. Each magnitude shares the integer type’s 128-bit inline representation and allocates separately only when it exceeds 128 bits. Inline comparisons use exact `i128` cross-products. Wide comparisons first bound both cross-products from leading words and compare them exactly if the bounds overlap.

Fraction addition reuses equal denominators. Multiplication cancels common factors before forming products. `a.add_mul(&b, &c)` computes `a + b × c`, and `a.sub_mul(&b, &c)` computes `a − b × c`. Native rational operands use word or checked 128-bit intermediates when possible. The arbitrary-precision path cross-cancels the product and accumulates it before packing the result.

The numeric compatibility layer dispatches comparisons to the exact integer cross-product comparison. Normalization of native magnitudes uses native-width GCD and exact division. Arithmetic on raw positive-denominator fractions uses signed word cross-products when the magnitudes fit within 31 bits, then tries checked 128-bit products. If a native product overflows, a bounded cancellation attempt can reduce the operands before the generic algorithm takes over.

The compatible `Ratio<T>` exposes the same fused methods. With the provided `BigInt`, the methods can normalize once through the native-width path and accept unreduced inputs with positive denominators. Larger intermediates, raw nonpositive denominators, and integer types without the optimization use the ordinary operators. Callers opt in by calling a fused method explicitly.

Large integer products use schoolbook multiplication, Karatsuba, or three-way Toom–Cook according to size and operand balance. Recursive division estimates quotients from normalized blocks and corrects the estimates with exact arithmetic. GCD uses binary GCD at native widths and batched Euclidean steps for larger operands. These algorithms use safe Rust and the standard `core` and `alloc` libraries.

Owned word multiplication, shifts, unsigned bitwise operations, and clone-from can reuse limb buffers when capacity permits. A result that needs more capacity can use the borrowed kernel instead. Operations that grow a value can allocate. Bound operand sizes, exponents, and shifts before evaluating expressions from untrusted inputs. Persist explicit numeric parts or text when a stable representation is needed.

Known-exact word division uses a checked low-to-high modular-inverse quotient pass. Rational normalization and cancellation dispatch to it; ordinary quotient semantics remain available for nonexact inputs.

Integer hashes encode canonical magnitudes and signs. Compatible fraction hashing reduces raw pairs before hashing, avoiding continued-fraction traversal; hashes are not a persistent serialization format.

Owned word quotient division can reuse existing limbs and normalizes the result back to inline storage when it fits.

Short multiword quotients and remainders use fixed-size normalized stack storage.

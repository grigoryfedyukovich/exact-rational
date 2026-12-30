#![forbid(unsafe_code)]
#![no_std]
//! Compatibility imports for consumers of the concrete integer types.
pub use exact_rational::{
    BigInt, BigUint, ParseBigIntError, Sign, ToBigInt, ToBigUint, TryFromBigIntError, U32Digits,
    U64Digits,
};

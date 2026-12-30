#![no_std]
//! Exercises the local numeric packages through their public `no_std` APIs.

extern crate alloc;

use alloc::{boxed::Box, vec::Vec};
use core::error::Error;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::{BigRational, ParseRatioError, Ratio};
use num_traits::{FromBytes, Num, Signed, ToBytes};

pub fn little_endian<T>(big_endian: &[u8]) -> Vec<u8>
where
    T: FromBytes<Bytes = [u8]> + ToBytes<Bytes = Vec<u8>>,
{
    T::from_be_bytes(big_endian).to_le_bytes()
}

pub fn signed_magnitude<T: Signed>(value: &T) -> (T, T) {
    (value.signum(), value.abs())
}

pub fn floor_parts<T: Integer>(value: &T, divisor: &T) -> (T, T) {
    value.div_mod_floor(divisor)
}

pub fn sum_products<T: Num>(terms: impl IntoIterator<Item = (T, T)>) -> T {
    terms.into_iter().fold(T::zero(), |sum, (a, b)| sum + a * b)
}

pub fn parse_integer(text: &str) -> Result<BigInt, Box<dyn Error>> {
    Ok(text.parse::<BigInt>()?)
}

pub fn parse_ratio(text: &str) -> Result<BigRational, ParseRatioError> {
    text.parse::<Ratio<BigInt>>()
}

pub fn parse_boxed_ratio(text: &str) -> Result<BigRational, Box<dyn Error>> {
    Ok(parse_ratio(text)?)
}

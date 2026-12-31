use super::{BigUint, Integer};
use core::ops;

macro_rules! primitive_arithmetic {
    ($big:ty, $primitive:ty, $op:ident, $method:ident, $assign:ident, $assign_method:ident) => {
        impl ops::$op<$primitive> for $big {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: $primitive) -> $big {
                ops::$op::$method(self, <$big>::from(rhs))
            }
        }

        impl ops::$op<&$primitive> for $big {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: &$primitive) -> $big {
                ops::$op::$method(self, *rhs)
            }
        }

        impl ops::$op<$primitive> for &$big {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: $primitive) -> $big {
                ops::$op::$method(self, <$big>::from(rhs))
            }
        }

        impl ops::$op<&$primitive> for &$big {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: &$primitive) -> $big {
                ops::$op::$method(self, *rhs)
            }
        }

        impl ops::$op<$big> for $primitive {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: $big) -> $big {
                ops::$op::$method(<$big>::from(self), rhs)
            }
        }

        impl ops::$op<&$big> for $primitive {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: &$big) -> $big {
                ops::$op::$method(<$big>::from(self), rhs)
            }
        }

        impl ops::$op<$big> for &$primitive {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: $big) -> $big {
                ops::$op::$method(*self, rhs)
            }
        }

        impl ops::$op<&$big> for &$primitive {
            type Output = $big;

            #[inline]
            fn $method(self, rhs: &$big) -> $big {
                ops::$op::$method(*self, rhs)
            }
        }

        impl ops::$assign<$primitive> for $big {
            #[inline]
            fn $assign_method(&mut self, rhs: $primitive) {
                ops::$assign::$assign_method(self, <$big>::from(rhs));
            }
        }

        impl ops::$assign<&$primitive> for $big {
            #[inline]
            fn $assign_method(&mut self, rhs: &$primitive) {
                ops::$assign::$assign_method(self, *rhs);
            }
        }
    };
}

macro_rules! primitive_arithmetic_for {
    ($big:ty; $($primitive:ty),+ $(,)?) => {
        $(
            primitive_arithmetic!($big, $primitive, Add, add, AddAssign, add_assign);
            primitive_arithmetic!($big, $primitive, Sub, sub, SubAssign, sub_assign);
            primitive_arithmetic!($big, $primitive, Mul, mul, MulAssign, mul_assign);
            primitive_arithmetic!($big, $primitive, Div, div, DivAssign, div_assign);
            primitive_arithmetic!($big, $primitive, Rem, rem, RemAssign, rem_assign);
        )+
    };
}

primitive_arithmetic_for!(Integer; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
primitive_arithmetic_for!(BigUint; u8, u16, u32, u64, u128, usize);

// Match num-bigint's assignment behavior when the divisor cannot be converted.
macro_rules! primitive_remainder_assign {
    ($($primitive:ty),+ $(,)?) => {
        $(
            impl ops::RemAssign<&BigUint> for $primitive {
                #[inline]
                fn rem_assign(&mut self, rhs: &BigUint) {
                    if let Some(divisor) = rhs.to_u128().and_then(|n| <$primitive>::try_from(n).ok()) {
                        *self %= divisor;
                    }
                }
            }

            impl ops::RemAssign<BigUint> for $primitive {
                #[inline]
                fn rem_assign(&mut self, rhs: BigUint) {
                    *self %= &rhs;
                }
            }
        )+
    };
}

primitive_remainder_assign!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

#[inline]
fn left_shift_amount(amount: impl TryInto<u128>, is_zero: bool) -> usize {
    let amount = amount
        .try_into()
        .ok()
        .expect("attempt to shift left with negative");
    if is_zero {
        return 0;
    }
    usize::try_from(amount).expect("integer bit length overflow")
}

#[inline]
fn right_shift_amount(amount: impl TryInto<u128>) -> usize {
    let amount = amount
        .try_into()
        .ok()
        .expect("attempt to shift right with negative");
    usize::try_from(amount).unwrap_or(usize::MAX)
}

macro_rules! primitive_shift {
    ($big:ty, $primitive:ty, $op:ident, $method:ident, $assign:ident, $assign_method:ident, $shift:ident, $shift_assign:ident, $convert:expr) => {
        impl ops::$op<$primitive> for $big {
            type Output = $big;

            #[inline]
            fn $method(mut self, amount: $primitive) -> $big {
                ops::$assign::$assign_method(&mut self, amount);
                self
            }
        }

        impl ops::$op<&$primitive> for $big {
            type Output = $big;

            #[inline]
            fn $method(self, amount: &$primitive) -> $big {
                ops::$op::$method(self, *amount)
            }
        }

        impl ops::$op<$primitive> for &$big {
            type Output = $big;

            #[inline]
            fn $method(self, amount: $primitive) -> $big {
                self.$shift(($convert)(self, amount))
            }
        }

        impl ops::$op<&$primitive> for &$big {
            type Output = $big;

            #[inline]
            fn $method(self, amount: &$primitive) -> $big {
                ops::$op::$method(self, *amount)
            }
        }

        impl ops::$assign<$primitive> for $big {
            #[inline]
            fn $assign_method(&mut self, amount: $primitive) {
                let amount = ($convert)(self, amount);
                self.$shift_assign(amount);
            }
        }

        impl ops::$assign<&$primitive> for $big {
            #[inline]
            fn $assign_method(&mut self, amount: &$primitive) {
                ops::$assign::$assign_method(self, *amount);
            }
        }
    };
}

macro_rules! primitive_shift_for {
    ($big:ty; $($primitive:ty),+ $(,)?) => {
        $(
            primitive_shift!($big, $primitive, Shl, shl, ShlAssign, shl_assign,
                shl_bits, shl_assign_bits, |n: &$big, amount| left_shift_amount(amount, n.is_zero()));
            primitive_shift!($big, $primitive, Shr, shr, ShrAssign, shr_assign,
                shr_bits, shr_assign_bits, |_: &$big, amount| right_shift_amount(amount));
        )+
    };
}

primitive_shift_for!(Integer; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
primitive_shift_for!(BigUint; i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

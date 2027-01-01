use super::{BigUint, Integer};
use core::{fmt, iter, ops};

/// A checked conversion involving a big integer failed.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TryFromBigIntError<T> {
    original: T,
}

impl<T> TryFromBigIntError<T> {
    const DESCRIPTION: &str = "out of range conversion regarding big integer attempted";

    pub(super) const fn new(original: T) -> Self {
        Self { original }
    }

    /// Returns the original big integer for an owned conversion, or `()` otherwise.
    pub fn into_original(self) -> T {
        self.original
    }
}

impl<T> fmt::Display for TryFromBigIntError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::DESCRIPTION)
    }
}

impl<T: fmt::Debug> core::error::Error for TryFromBigIntError<T> {
    fn description(&self) -> &str {
        Self::DESCRIPTION
    }
}

/// A conversion error that does not carry the original input.
pub type OutOfRange = TryFromBigIntError<()>;

/// The conversion error value for conversions without an owned big integer input.
#[allow(non_upper_case_globals)]
pub const OutOfRange: OutOfRange = TryFromBigIntError::new(());

impl From<TryFromBigIntError<Integer>> for OutOfRange {
    fn from(_: TryFromBigIntError<Integer>) -> Self {
        OutOfRange
    }
}

impl From<TryFromBigIntError<BigUint>> for OutOfRange {
    fn from(_: TryFromBigIntError<BigUint>) -> Self {
        OutOfRange
    }
}

macro_rules! primitives {
    ($($t:ty, $base:ident, $ctor:expr);* $(;)?) => {
        $(
            impl From<$t> for Integer {
                #[inline]
                fn from(x: $t) -> Self { ($ctor)(x) }
            }
            impl TryFrom<&Integer> for $t {
                type Error = OutOfRange;
                fn try_from(value: &Integer) -> Result<Self, Self::Error> {
                    let n = value.$base().ok_or(OutOfRange)?;
                    <$t>::try_from(n).map_err(|_| OutOfRange)
                }
            }
            impl TryFrom<Integer> for $t {
                type Error = TryFromBigIntError<Integer>;
                fn try_from(value: Integer) -> Result<Self, Self::Error> {
                    Self::try_from(&value).map_err(|_| TryFromBigIntError::new(value))
                }
            }
        )*
    };
}

macro_rules! narrow {
    ($($t:ty => $name:ident),*) => {
        impl Integer {
            $(
                #[inline]
                pub fn $name(&self) -> Option<$t> { <$t>::try_from(self).ok() }
            )*
        }
    };
}

macro_rules! signed {
    ($($t:ty),*) => {
        primitives!($($t, to_i128, |x: $t| Integer::from_u128_parts(x < 0, x.unsigned_abs() as u128));*);
    };
}
macro_rules! unsigned {
    ($($t:ty),*) => {
        primitives!($($t, to_u128, |x: $t| Integer::from_u128_parts(false, x as u128));*);
    };
}
signed!(i8, i16, i32, i64, i128, isize);
unsigned!(u8, u16, u32, u64, u128, usize);
narrow!(i8 => to_i8, i16 => to_i16, i32 => to_i32, i64 => to_i64, isize => to_isize,
        u8 => to_u8, u16 => to_u16, u32 => to_u32, u64 => to_u64, usize => to_usize);

impl ops::Neg for Integer {
    type Output = Integer;
    fn neg(mut self) -> Self {
        if !self.is_zero() {
            self.negative = !self.negative;
        }
        self
    }
}
impl ops::Neg for &Integer {
    type Output = Integer;
    fn neg(self) -> Integer {
        self.negated()
    }
}

macro_rules! binary {
    ($ty:ident, $trait:ident, $method:ident, $assign:ident, $assign_method:ident, $operation:expr) => {
        binary!(
            $ty,
            $trait,
            $method,
            $assign,
            $assign_method,
            $operation,
            |left: $ty, right: &$ty| ($operation)(&left, right),
            |left: &mut $ty, right: &$ty| { *left = ($operation)(left, right) }
        );
    };
    ($ty:ident, $trait:ident, $method:ident, $assign:ident, $assign_method:ident, $operation:expr, $owned:expr, $in_place:expr) => {
        impl ops::$trait<&$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: &$ty) -> $ty {
                ($operation)(self, rhs)
            }
        }
        impl ops::$trait<$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: $ty) -> $ty {
                ($operation)(self, &rhs)
            }
        }
        impl ops::$trait<&$ty> for $ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: &$ty) -> $ty {
                ($owned)(self, rhs)
            }
        }
        impl ops::$trait for $ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: $ty) -> $ty {
                ($owned)(self, &rhs)
            }
        }
        impl ops::$assign<&$ty> for $ty {
            fn $assign_method(&mut self, rhs: &$ty) {
                ($in_place)(self, rhs);
            }
        }
        impl ops::$assign for $ty {
            fn $assign_method(&mut self, rhs: $ty) {
                ($in_place)(self, &rhs);
            }
        }
    };
}
pub(super) use binary;

macro_rules! commutative_ops {
    ($ty:ident, $trait:ident, $method:ident, $assign:ident, $assign_method:ident, $borrowed:expr, $in_place:expr) => {
        impl ops::$trait<&$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: &$ty) -> $ty {
                ($borrowed)(self, rhs)
            }
        }
        impl ops::$trait<$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: $ty) -> $ty {
                rhs.$method(self)
            }
        }
        impl ops::$trait<&$ty> for $ty {
            type Output = $ty;
            #[inline]
            fn $method(mut self, rhs: &$ty) -> $ty {
                ($in_place)(&mut self, rhs);
                self
            }
        }
        impl ops::$trait for $ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: $ty) -> $ty {
                if self.is_inline() && !rhs.is_inline() {
                    rhs.$method(&self)
                } else {
                    self.$method(&rhs)
                }
            }
        }
        impl ops::$assign<&$ty> for $ty {
            #[inline]
            fn $assign_method(&mut self, rhs: &$ty) {
                ($in_place)(self, rhs);
            }
        }
        impl ops::$assign for $ty {
            #[inline]
            fn $assign_method(&mut self, mut rhs: $ty) {
                if self.is_inline() && !rhs.is_inline() {
                    core::mem::swap(self, &mut rhs);
                }
                ($in_place)(self, &rhs);
            }
        }
    };
}
pub(super) use commutative_ops;

// Keep assignment and owned-left operations on the same in-place path.
// A borrowed left operand still uses the allocation-minimal borrowed kernel.
macro_rules! sum_ops {
    ($ty:ident, $trait:ident, $method:ident, $assign:ident, $assign_method:ident, $subtract:expr) => {
        impl ops::$trait<&$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: &$ty) -> $ty {
                self.sum(rhs, $subtract)
            }
        }
        impl ops::$trait<$ty> for &$ty {
            type Output = $ty;
            #[inline]
            fn $method(self, rhs: $ty) -> $ty {
                self.sum(&rhs, $subtract)
            }
        }
        impl ops::$trait<&$ty> for $ty {
            type Output = $ty;
            #[inline]
            fn $method(mut self, rhs: &$ty) -> $ty {
                self.sum_assign(rhs, $subtract);
                self
            }
        }
        impl ops::$trait for $ty {
            type Output = $ty;
            #[inline]
            fn $method(mut self, rhs: $ty) -> $ty {
                self.sum_assign(&rhs, $subtract);
                self
            }
        }
        impl ops::$assign<&$ty> for $ty {
            #[inline]
            fn $assign_method(&mut self, rhs: &$ty) {
                self.sum_assign(rhs, $subtract);
            }
        }
        impl ops::$assign for $ty {
            #[inline]
            fn $assign_method(&mut self, rhs: $ty) {
                self.sum_assign(&rhs, $subtract);
            }
        }
    };
}
pub(super) use sum_ops;
sum_ops!(Integer, Add, add, AddAssign, add_assign, false);
sum_ops!(Integer, Sub, sub, SubAssign, sub_assign, true);
commutative_ops!(
    Integer,
    Mul,
    mul,
    MulAssign,
    mul_assign,
    Integer::mul_ref,
    Integer::mul_assign_ref
);
binary!(
    Integer,
    Div,
    div,
    DivAssign,
    div_assign,
    Integer::div_ref,
    Integer::div_owned,
    Integer::div_assign_ref
);
binary!(
    Integer,
    Rem,
    rem,
    RemAssign,
    rem_assign,
    |a: &Integer, b: &Integer| a.checked_rem(b).expect("integer remainder by zero")
);

impl<T> iter::Sum<T> for Integer
where
    Integer: ops::Add<T, Output = Integer>,
{
    fn sum<I: Iterator<Item = T>>(iter: I) -> Self {
        iter.fold(Self::ZERO, |x, y| x + y)
    }
}
impl<T> iter::Product<T> for Integer
where
    Integer: ops::Mul<T, Output = Integer>,
{
    fn product<I: Iterator<Item = T>>(iter: I) -> Self {
        iter.fold(Self::ONE, |x, y| x * y)
    }
}

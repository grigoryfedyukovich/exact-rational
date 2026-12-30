use super::{BigUint, Integer};
use alloc::{vec, vec::Vec};
use core::ops;

const WORD_BITS: usize = u64::BITS as usize;

impl Integer {
    /// Number of significant bits in the magnitude, or zero for zero.
    pub fn bits(&self) -> u64 {
        self.mag.bits()
    }

    /// Tests a bit of the magnitude, starting at the least significant bit.
    pub fn magnitude_bit(&self, index: u64) -> bool {
        self.mag.bit(index)
    }

    /// Tests a bit of the infinitely sign-extended two's-complement value.
    pub fn bit(&self, index: u64) -> bool {
        let Ok(word_index) = usize::try_from(index / 64) else {
            return self.negative;
        };
        self.with_words_le(|negative, words| {
            let Some(&word) = words.get(word_index) else {
                return negative;
            };
            let mask = 1u64 << (index % 64);
            let set = word & mask != 0;
            // Negation preserves bits through the lowest set bit and flips higher bits.
            let invert = negative
                && (word & (mask - 1) != 0 || words[..word_index].iter().any(|&word| word != 0));
            set ^ invert
        })
    }

    /// Number of consecutive zero low bits, or `None` for zero.
    pub fn trailing_zeros(&self) -> Option<u64> {
        self.mag.trailing_zeros()
    }

    /// Returns whether this integer is even.
    pub fn is_even(&self) -> bool {
        !self.is_odd()
    }

    /// Returns whether this integer is odd.
    pub fn is_odd(&self) -> bool {
        self.magnitude_bit(0)
    }

    /// Multiplies by a power of two.
    ///
    /// Panics if the requested bit length cannot be represented by `usize`.
    pub fn shl_bits(&self, amount: usize) -> Self {
        Self::shl_magnitude(&self.mag, self.negative, amount)
    }
    pub(super) fn shl_magnitude(mag: &BigUint, negative: bool, amount: usize) -> Self {
        if amount == 0 || mag.is_zero() {
            return Self {
                negative,
                mag: mag.clone(),
            };
        }
        let bits = usize::try_from(mag.bits())
            .unwrap()
            .checked_add(amount)
            .expect("integer bit length overflow");
        if bits <= u128::BITS as usize {
            return Self::from_u128_parts(negative, mag.to_u128().unwrap() << amount);
        }

        mag.with_words_le(|words| {
            let whole_words = amount / WORD_BITS;
            let shift = amount % WORD_BITS;
            let len = bits.div_ceil(WORD_BITS);
            let mut output = Vec::with_capacity(len);
            output.resize(whole_words, 0);
            if shift == 0 {
                output.extend_from_slice(words);
            } else {
                let mut carry = 0;
                for &word in words {
                    output.push((word << shift) | carry);
                    carry = word >> (WORD_BITS - shift);
                }
                if carry != 0 {
                    output.push(carry);
                }
            }
            Self::from_words_le(negative, output)
        })
    }

    /// Divides by a power of two, rounding toward negative infinity.
    pub fn shr_bits(&self, amount: usize) -> Self {
        Self::shr_magnitude(&self.mag, self.negative, amount)
    }
    pub(super) fn shr_magnitude(mag: &BigUint, negative: bool, amount: usize) -> Self {
        if amount == 0 {
            return Self {
                negative,
                mag: mag.clone(),
            };
        }
        if amount as u64 >= mag.bits() {
            return if negative {
                Self::MINUS_ONE
            } else {
                Self::ZERO
            };
        }
        if let Some(n) = mag.to_u128() {
            let round_up = negative && amount > n.trailing_zeros() as usize;
            return Self::from_u128_parts(negative, (n >> amount) + u128::from(round_up));
        }

        mag.with_words_le(|words| {
            let (discarded, retained) = words.split_at(amount / WORD_BITS);
            let shift = amount % WORD_BITS;
            let mut carry = negative
                && ((retained[0].trailing_zeros() as usize) < shift
                    || discarded.iter().any(|&word| word != 0));
            let mut output = Vec::with_capacity(retained.len());
            if shift == 0 {
                output.extend_from_slice(retained);
            } else {
                for (&low, high) in retained
                    .iter()
                    .zip(retained.iter().skip(1).copied().chain([0]))
                {
                    output.push((low >> shift) | (high << (WORD_BITS - shift)));
                }
            }
            for word in &mut output {
                if !carry {
                    break;
                }
                (*word, carry) = word.overflowing_add(1);
            }
            if carry {
                output.push(1);
            }
            Self::from_words_le(negative, output)
        })
    }

    fn bitwise(
        &self,
        rhs: &Self,
        combine: impl Fn(u64, u64) -> u64,
        small: impl Fn(u128, u128) -> u128,
    ) -> Self {
        let (x, y) = if self.mag.words().len() >= rhs.mag.words().len() {
            (self, rhs)
        } else {
            (rhs, self)
        };
        let (a, b) = (x.mag.words(), y.mag.words());
        let (xm, ym) = (sign_word(x.negative), sign_word(y.negative));
        let mask = combine(xm, ym);
        let negative = mask != 0;
        if let (Some(p), Some(q)) = (x.magnitude_u128(), y.magnitude_u128()) {
            let word = small(
                if x.negative { p.wrapping_neg() } else { p },
                if y.negative { q.wrapping_neg() } else { q },
            );
            if negative && word == 0 {
                return Self::from_words_le(true, vec![0, 0, 1]);
            }
            return Self::from_u128_parts(
                negative,
                if negative { word.wrapping_neg() } else { word },
            );
        }

        // Above b's highest word the second input is its sign extension.
        // If that determines every output bit, the longer tail is irrelevant.
        let len = if combine(0, ym) == combine(u64::MAX, ym) {
            b.len()
        } else {
            a.len()
        };
        let mut out = Vec::with_capacity(len);
        let mut cx = x.negative;
        let mut cy = y.negative;
        // Only the low zero words and the first nonzero word of each negative
        // input carry a borrow. The remaining words need just an XOR mask.
        let mut i = 0;
        while i < len && (cx || cy) {
            let u = twos_complement_word(a[i], x.negative, &mut cx);
            let v = twos_complement_word(b.get(i).copied().unwrap_or(0), y.negative, &mut cy);
            out.push(combine(u, v) ^ mask);
            i += 1;
        }
        if i < b.len() {
            out.extend(
                a[i..b.len()]
                    .iter()
                    .zip(&b[i..])
                    .map(|(&u, &v)| combine(u ^ xm, v ^ ym) ^ mask),
            );
            i = b.len();
        }
        out.extend(a[i..len].iter().map(|&u| combine(u ^ xm, ym) ^ mask));
        // The preceding loop produced !result for a negative number.
        // Account for the extra one, including an exact negative power of two.
        if negative {
            let mut carry = true;
            for word in &mut out {
                (*word, carry) = word.overflowing_add(1);
                if !carry {
                    break;
                }
            }
            if carry {
                out.push(1);
            }
        }
        Self::from_words_le(negative, out)
    }
}

fn sign_word(negative: bool) -> u64 {
    if negative { u64::MAX } else { 0 }
}

fn twos_complement_word(word: u64, negative: bool, carry: &mut bool) -> u64 {
    if negative {
        let (digit, next) = (!word).overflowing_add(u64::from(*carry));
        *carry = next;
        digit
    } else {
        word
    }
}

macro_rules! bitwise {
    ($trait:ident, $method:ident, $assign:ident, $assign_method:ident, $operator:tt) => {
        impl ops::$trait<&Integer> for &Integer {
            type Output = Integer;
            fn $method(self, rhs: &Integer) -> Integer {
                self.bitwise(rhs, |a, b| a $operator b, |a,b|a $operator b)
            }
        }

        impl ops::$trait<Integer> for &Integer {
            type Output = Integer;
            fn $method(self, rhs: Integer) -> Integer {
                self $operator &rhs
            }
        }

        impl ops::$trait<&Integer> for Integer {
            type Output = Integer;
            fn $method(self, rhs: &Integer) -> Integer {
                &self $operator rhs
            }
        }

        impl ops::$trait for Integer {
            type Output = Integer;
            fn $method(self, rhs: Integer) -> Integer {
                &self $operator &rhs
            }
        }

        impl ops::$assign<&Integer> for Integer {
            fn $assign_method(&mut self, rhs: &Integer) {
                *self = &*self $operator rhs;
            }
        }

        impl ops::$assign for Integer {
            fn $assign_method(&mut self, rhs: Integer) {
                *self = &*self $operator &rhs;
            }
        }
    };
}

bitwise!(BitAnd, bitand, BitAndAssign, bitand_assign, &);
bitwise!(BitOr, bitor, BitOrAssign, bitor_assign, |);
bitwise!(BitXor, bitxor, BitXorAssign, bitxor_assign, ^);

impl ops::Not for &Integer {
    type Output = Integer;
    fn not(self) -> Integer {
        self ^ Integer::MINUS_ONE
    }
}

impl ops::Not for Integer {
    type Output = Integer;
    fn not(self) -> Integer {
        !&self
    }
}

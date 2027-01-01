use super::{Nat, WORD_BITS};
use alloc::vec::Vec;
use core::cmp::Ordering;

mod recursive;

const STACK_WORDS: usize = 8;
const WORD_RADIX: u128 = 1 << WORD_BITS;

pub(crate) enum Magnitude {
    Inline(u128),
    Wide(Nat),
}

impl Magnitude {
    const ZERO: Self = Self::Inline(0);

    pub(crate) fn into_nat(self) -> Nat {
        match self {
            Self::Inline(value) => Nat::from_u128(value),
            Self::Wide(value) => value,
        }
    }

    fn from_words(words: &[u64]) -> Self {
        Self::from_normalized(trim(words))
    }

    fn from_normalized(words: &[u64]) -> Self {
        match words {
            [] => Self::ZERO,
            &[low] => Self::Inline(u128::from(low)),
            &[low, high] => Self::Inline((u128::from(high) << WORD_BITS) | u128::from(low)),
            _ => Self::Wide(Nat(words.to_vec())),
        }
    }

    fn from_buffer(range: core::ops::Range<usize>, stack: &[u64], mut heap: Vec<u64>) -> Self {
        if heap.is_empty() {
            return Self::from_words(&stack[range]);
        }

        let len = trim(&heap[range.clone()]).len();
        if len <= 2 {
            return Self::from_normalized(&heap[range.start..range.start + len]);
        }

        heap.copy_within(range.start..range.start + len, 0);
        heap.truncate(len);
        Self::Wide(Nat(heap))
    }
}

fn trim(mut words: &[u64]) -> &[u64] {
    while let Some((&0, lower)) = words.split_last() {
        words = lower;
    }
    words
}

fn buffer<'a>(size: usize, stack: &'a mut [u64], heap: &'a mut Vec<u64>) -> &'a mut [u64] {
    if size <= stack.len() {
        &mut stack[..size]
    } else {
        heap.resize(size, 0);
        heap
    }
}

// Inputs are canonical little-endian magnitudes. Unrequested outputs are zero.
pub(crate) fn div_rem<const QUOTIENT: bool, const REMAINDER: bool>(
    dividend: &[u64],
    divisor: &[u64],
) -> (Magnitude, Magnitude) {
    let Some((&high, divisor_low)) = divisor.split_last() else {
        panic!("natural division by zero");
    };
    match dividend
        .len()
        .cmp(&divisor.len())
        .then_with(|| dividend.iter().rev().cmp(divisor.iter().rev()))
    {
        Ordering::Less => {
            let remainder = if REMAINDER {
                Magnitude::from_normalized(dividend)
            } else {
                Magnitude::ZERO
            };
            return (Magnitude::ZERO, remainder);
        }
        Ordering::Equal => return (Magnitude::Inline(u128::from(QUOTIENT)), Magnitude::ZERO),
        Ordering::Greater => {}
    }

    if high.is_power_of_two() && divisor_low.iter().all(|&word| word == 0) {
        return power_of_two::<QUOTIENT, REMAINDER>(
            dividend,
            divisor_low.len(),
            high.trailing_zeros(),
        );
    }

    if divisor_low.is_empty() {
        return word::<QUOTIENT, REMAINDER>(dividend, high);
    }

    // The leading words can prove dividend < 2 * divisor before normalization.
    if dividend.len() == divisor.len() && dividend[dividend.len() - 1] / 2 < high {
        let remainder = if REMAINDER {
            subtract_equal_length(dividend, divisor)
        } else {
            Magnitude::ZERO
        };
        return (Magnitude::Inline(u128::from(QUOTIENT)), remainder);
    }

    if divisor.len() >= recursive::THRESHOLD
        && dividend.len() - divisor.len() >= recursive::THRESHOLD
    {
        return recursive::div_rem::<QUOTIENT, REMAINDER>(dividend, divisor);
    }

    if dividend.len() <= 4 {
        return short::<QUOTIENT, REMAINDER>(dividend, divisor);
    }

    let shift = high.leading_zeros();
    let mut divisor_stack = [0; STACK_WORDS];
    let mut divisor_heap = Vec::new();
    let divisor = if shift == 0 {
        divisor
    } else {
        let normalized = buffer(divisor.len(), &mut divisor_stack, &mut divisor_heap);
        let carry = shift_left(divisor, normalized, shift);
        debug_assert_eq!(carry, 0);
        normalized
    };

    let mut working_stack = [0; STACK_WORDS + 1];
    let mut working_heap = Vec::new();
    let n = dividend.len();
    let m = divisor.len();
    let working = buffer(n + 1, &mut working_stack, &mut working_heap);
    let carry = if shift == 0 {
        working[..n].copy_from_slice(dividend);
        0
    } else {
        shift_left(dividend, &mut working[..n], shift)
    };
    working[n] = carry;

    let divisor_high = divisor[m - 1];
    let divisor_next = divisor[m - 2];
    // Zero carry and a smaller leading word prove the first quotient digit is zero.
    let start = n - m + usize::from(carry != 0 || working[n - 1] >= divisor_high);

    for offset in (0..start).rev() {
        let window = &mut working[offset..=offset + m];
        let estimate = subtract_quotient_word(window, divisor, divisor_high, divisor_next);
        if QUOTIENT {
            // Future windows end one word lower, so this slot can hold the quotient.
            window[m] = estimate;
        }
    }
    if REMAINDER && shift != 0 {
        shift_right(&mut working[..m], shift);
    }

    collect::<QUOTIENT, REMAINDER>(working_heap, &working_stack, 0, m, n + 1)
}

// The caller has established 2 <= divisor.len() <= dividend.len() <= 4.
// Keep the working remainder and up to three quotient words on the stack.
#[inline]
fn short<const QUOTIENT: bool, const REMAINDER: bool>(
    dividend: &[u64],
    divisor: &[u64],
) -> (Magnitude, Magnitude) {
    let n = dividend.len();
    let m = divisor.len();
    let shift = divisor[m - 1].leading_zeros();
    let mut normalized_divisor = [0; 4];
    let mut working = [0; 5];
    let divisor = if shift == 0 {
        working[..n].copy_from_slice(dividend);
        divisor
    } else {
        let normalized = &mut normalized_divisor[..m];
        let carry = shift_left(divisor, normalized, shift);
        debug_assert_eq!(carry, 0);
        working[n] = shift_left(dividend, &mut working[..n], shift);
        normalized
    };

    let high = divisor[m - 1];
    let next = divisor[m - 2];
    let start = n - m + usize::from(working[n] != 0 || working[n - 1] >= high);
    let mut quotient = [0; 3];
    for offset in (0..start).rev() {
        let estimate =
            subtract_quotient_word(&mut working[offset..=offset + m], divisor, high, next);
        if QUOTIENT {
            quotient[offset] = estimate;
        }
    }

    let q = if QUOTIENT {
        Magnitude::from_words(&quotient)
    } else {
        Magnitude::ZERO
    };
    let r = if REMAINDER {
        if shift != 0 {
            shift_right(&mut working[..m], shift);
        }
        Magnitude::from_words(&working[..m])
    } else {
        Magnitude::ZERO
    };
    (q, r)
}

fn collect<const QUOTIENT: bool, const REMAINDER: bool>(
    heap: Vec<u64>,
    stack: &[u64],
    remainder_start: usize,
    quotient_start: usize,
    end: usize,
) -> (Magnitude, Magnitude) {
    let words = if heap.is_empty() { stack } else { &heap };
    let quotient_len = if QUOTIENT {
        trim(&words[quotient_start..end]).len()
    } else {
        0
    };
    let remainder_len = if REMAINDER {
        trim(&words[remainder_start..quotient_start]).len()
    } else {
        0
    };
    let quotient = quotient_start..quotient_start + quotient_len;
    let remainder = remainder_start..remainder_start + remainder_len;
    if quotient_len >= remainder_len {
        let remainder = Magnitude::from_normalized(&words[remainder]);
        let quotient = Magnitude::from_buffer(quotient, stack, heap);
        (quotient, remainder)
    } else {
        let quotient = Magnitude::from_normalized(&words[quotient]);
        let remainder = Magnitude::from_buffer(remainder, stack, heap);
        (quotient, remainder)
    }
}

fn subtract_equal_length(dividend: &[u64], divisor: &[u64]) -> Magnitude {
    let len = dividend.len();
    let mut stack = [0; STACK_WORDS];
    let mut heap = Vec::new();
    let result = buffer(len, &mut stack, &mut heap);
    let mut borrow = false;
    for ((word, &left), &right) in result.iter_mut().zip(dividend).zip(divisor) {
        (*word, borrow) = left.borrowing_sub(right, borrow);
    }
    debug_assert!(!borrow);
    Magnitude::from_buffer(0..len, &stack, heap)
}

fn word<const QUOTIENT: bool, const REMAINDER: bool>(
    dividend: &[u64],
    divisor: u64,
) -> (Magnitude, Magnitude) {
    let divisor = u128::from(divisor);
    let mut stack = [0; STACK_WORDS];
    let mut heap = Vec::new();
    let mut remainder = 0;
    let quotient = if QUOTIENT {
        let len = dividend.len();
        let result = buffer(len, &mut stack, &mut heap);
        for (&digit, quotient) in dividend.iter().zip(result).rev() {
            let partial = (remainder << WORD_BITS) | u128::from(digit);
            let estimate = partial / divisor;
            *quotient = estimate as u64;
            remainder = partial - estimate * divisor;
        }
        Magnitude::from_buffer(0..len, &stack, heap)
    } else {
        for &digit in dividend.iter().rev() {
            let partial = (remainder << WORD_BITS) | u128::from(digit);
            remainder = partial % divisor;
        }
        Magnitude::ZERO
    };
    (
        quotient,
        Magnitude::Inline(if REMAINDER { remainder } else { 0 }),
    )
}

fn power_of_two<const QUOTIENT: bool, const REMAINDER: bool>(
    dividend: &[u64],
    offset: usize,
    shift: u32,
) -> (Magnitude, Magnitude) {
    let quotient = if !QUOTIENT {
        Magnitude::ZERO
    } else if shift == 0 {
        Magnitude::from_normalized(&dividend[offset..])
    } else {
        let words = &dividend[offset..];
        let mut stack = [0; STACK_WORDS];
        let mut heap = Vec::new();
        let quotient = buffer(words.len(), &mut stack, &mut heap);
        quotient.copy_from_slice(words);
        shift_right(quotient, shift);
        Magnitude::from_buffer(0..words.len(), &stack, heap)
    };
    let remainder = if !REMAINDER {
        Magnitude::ZERO
    } else {
        let high = dividend[offset] & ((1 << shift) - 1);
        if high == 0 {
            Magnitude::from_words(&dividend[..offset])
        } else if offset < 2 {
            let low = if offset == 1 {
                u128::from(dividend[0])
            } else {
                0
            };
            Magnitude::Inline(low | (u128::from(high) << (offset * WORD_BITS as usize)))
        } else {
            let mut words = Vec::with_capacity(offset + 1);
            words.extend_from_slice(&dividend[..offset]);
            words.push(high);
            Magnitude::Wide(Nat(words))
        }
    };
    (quotient, remainder)
}

fn shift_left(input: &[u64], output: &mut [u64], shift: u32) -> u64 {
    let mut carry = 0;
    for (&word, result) in input.iter().zip(output) {
        *result = (word << shift) | carry;
        carry = word >> (WORD_BITS - shift);
    }
    carry
}

fn shift_right(words: &mut [u64], shift: u32) {
    let mut carry = 0;
    for word in words.iter_mut().rev() {
        let next_carry = *word << (WORD_BITS - shift);
        *word = (*word >> shift) | carry;
        carry = next_carry;
    }
}

fn subtract_quotient_word(
    window: &mut [u64],
    divisor: &[u64],
    divisor_high: u64,
    divisor_next: u64,
) -> u64 {
    let (window_high, lower) = window.split_last_mut().unwrap();
    let high = u128::from(*window_high);
    let next = u128::from(lower[lower.len() - 1]);
    let divisor_high = u128::from(divisor_high);
    debug_assert!(high <= divisor_high);
    let (mut estimate, mut remainder) = if high == divisor_high {
        (WORD_RADIX - 1, next + divisor_high)
    } else {
        let partial = (high << WORD_BITS) | next;
        let estimate = partial / divisor_high;
        (estimate, partial - estimate * divisor_high)
    };

    let third = u128::from(lower[lower.len() - 2]);
    while remainder < WORD_RADIX
        && estimate * u128::from(divisor_next) > ((remainder << WORD_BITS) | third)
    {
        estimate -= 1;
        remainder += divisor_high;
    }

    let mut carry = 0;
    for (word, &divisor_word) in lower.iter_mut().zip(divisor) {
        let product = estimate * u128::from(divisor_word) + u128::from(carry);
        let (difference, borrow) = word.overflowing_sub(product as u64);
        *word = difference;
        carry = ((product >> WORD_BITS) as u64) + u64::from(borrow);
    }
    let (high_difference, too_large) = window_high.overflowing_sub(carry);
    if too_large {
        // The leading words left the estimate one too high. Undo one subtraction.
        estimate -= 1;
        let mut carry = 0;
        for (word, &divisor_word) in lower.iter_mut().zip(divisor) {
            let sum = u128::from(*word) + u128::from(divisor_word) + carry;
            *word = sum as u64;
            carry = sum >> WORD_BITS;
        }
        debug_assert_eq!(high_difference.wrapping_add(carry as u64), 0);
    } else {
        debug_assert_eq!(high_difference, 0);
    }
    estimate as u64
}

use super::super::multiply;
use super::{Magnitude, collect, shift_left, shift_right, subtract_quotient_word, trim};
use alloc::vec;
use core::cmp::Ordering;

pub(super) const THRESHOLD: usize = 128;
const LEAF_WORDS: usize = 32;

pub(super) fn div_rem<const QUOTIENT: bool, const REMAINDER: bool>(
    dividend: &[u64],
    divisor: &[u64],
) -> (Magnitude, Magnitude) {
    // Round only to the multiple needed for an even split at each recursive level.
    // Multiply both inputs by the same power of two to fill the divisor width and
    // set its leading bit. The low padding also makes the final remainder exact.
    let multiple = (divisor.len() / LEAF_WORDS).next_power_of_two();
    let width = divisor.len().next_multiple_of(multiple);
    let padding = width - divisor.len();
    let shift = divisor.last().unwrap().leading_zeros();
    let mut normalized = vec![0; width];
    let input_end = padding + dividend.len();
    let carry = shift != 0 && dividend.last().unwrap().leading_zeros() < shift;
    let end = (input_end + usize::from(carry)).next_multiple_of(width);
    let mut working = vec![0; end + usize::from(QUOTIENT)];
    if shift == 0 {
        normalized[padding..].copy_from_slice(divisor);
        working[padding..input_end].copy_from_slice(dividend);
    } else {
        shift_left(divisor, &mut normalized[padding..], shift);
        let carry_word = shift_left(dividend, &mut working[padding..input_end], shift);
        if carry {
            working[input_end] = carry_word;
        }
    }

    // The leading block contributes at most one since the divisor's high bit is set.
    let top = end - width;
    if compare(&working[top..end], &normalized) != Ordering::Less {
        subtract(&mut working[top..end], &normalized);
        if QUOTIENT {
            working[end] = 1;
        }
    }

    let mut quotient = vec![0; width];
    let mut product = vec![0; width];
    for offset in (0..top).step_by(width).rev() {
        let window = &mut working[offset..offset + 2 * width];
        divide_two_blocks(window, &normalized, &mut quotient, &mut product);
        if QUOTIENT {
            // The remainder occupies the low block, so the high block can hold the quotient.
            window[width..].copy_from_slice(&quotient);
        }
    }
    if REMAINDER && shift != 0 {
        shift_right(&mut working[padding..width], shift);
    }
    collect::<QUOTIENT, REMAINDER>(working, &[], padding, width, end + usize::from(QUOTIENT))
}

// Burnikel–Ziegler 2n/1n. The upper n words are smaller than the divisor, so
// the quotient fits in n words. The remainder replaces the low half of dividend.
fn divide_two_blocks(
    dividend: &mut [u64],
    divisor: &[u64],
    quotient: &mut [u64],
    product: &mut [u64],
) {
    let width = divisor.len();
    // A partial first block, or a run of zeros in a sparse dividend,
    // may contribute no quotient digits. Its low half already holds
    // the remainder. Do not enter the recursive product tree in this case.
    if dividend[width..].iter().rev().all(|&word| word == 0)
        && compare(&dividend[..width], divisor) == Ordering::Less
    {
        quotient.fill(0);
        return;
    }
    if width <= LEAF_WORDS || !width.is_multiple_of(2) {
        let high = divisor[width - 1];
        let next = divisor[width - 2];
        let len = trim(dividend).len();
        let start = if len < width {
            0
        } else {
            (len - width + usize::from(dividend[len - 1] >= high)).min(width)
        };
        quotient[start..].fill(0);
        for offset in (0..start).rev() {
            let window = &mut dividend[offset..=offset + width];
            quotient[offset] = subtract_quotient_word(window, divisor, high, next);
            window[width] = 0;
        }
        return;
    }

    let half = width / 2;
    let (low, high) = quotient.split_at_mut(half);
    divide_three_blocks(&mut dividend[half..], divisor, high, product);
    divide_three_blocks(&mut dividend[..width + half], divisor, low, product);
}

// Burnikel–Ziegler 3n/2n. Divide the top two blocks by the high divisor block,
// then subtract the product with the low divisor block. The quotient estimate
// exceeds the true quotient by at most two because the divisor is normalized.
fn divide_three_blocks(
    dividend: &mut [u64],
    divisor: &[u64],
    quotient: &mut [u64],
    product: &mut [u64],
) {
    let width = divisor.len();
    let half = width / 2;
    let (divisor_low, divisor_high) = divisor.split_at(half);
    let leading = compare(&dividend[width..], divisor_high);
    let carry = if leading == Ordering::Less {
        divide_two_blocks(&mut dividend[half..], divisor_high, quotient, product);
        false
    } else {
        debug_assert_eq!(leading, Ordering::Equal);
        // The leading blocks are equal. Cap the quotient at one less than the
        // block radix. The partial remainder is the middle dividend block plus
        // the high divisor block, and can overflow the block width.
        quotient.fill(u64::MAX);
        add(&mut dividend[half..width], divisor_high)
    };

    let (left, right) = (trim(quotient), trim(divisor_low));
    if left.is_empty() || right.is_empty() {
        // The low product vanishes, so the estimate is exact.
        debug_assert!(!carry);
        debug_assert_eq!(compare(&dividend[..width], divisor), Ordering::Less);
        return;
    }
    let product = &mut product[..width];
    product.fill(0);
    let (long, short) = if left.len() >= right.len() {
        (left, right)
    } else {
        (right, left)
    };
    multiply::into(long, short, product);

    let remainder = &mut dividend[..width];
    let mut negative = subtract(remainder, product) && !carry;
    while negative {
        negative = !add(remainder, divisor);
        for word in quotient.iter_mut() {
            let (difference, borrow) = word.overflowing_sub(1);
            *word = difference;
            if !borrow {
                break;
            }
        }
    }
    debug_assert_eq!(compare(remainder, divisor), Ordering::Less);
}

fn compare(left: &[u64], right: &[u64]) -> Ordering {
    left.iter().rev().cmp(right.iter().rev())
}

fn subtract(words: &mut [u64], subtrahend: &[u64]) -> bool {
    let mut borrow = false;
    for (word, &right) in words.iter_mut().zip(subtrahend) {
        (*word, borrow) = word.borrowing_sub(right, borrow);
    }
    borrow
}

fn add(words: &mut [u64], addend: &[u64]) -> bool {
    let mut carry = false;
    for (word, &right) in words.iter_mut().zip(addend) {
        (*word, carry) = word.carrying_add(right, carry);
    }
    carry
}

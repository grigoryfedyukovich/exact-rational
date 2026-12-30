use alloc::vec;
pub(super) const KARATSUBA_CUTOFF: usize = 24;
pub(super) const TOOM_CUTOFF: usize = 192;
mod toom;

// The operands are normalized and ordered by length. The destination is zeroed.
pub(super) fn into(long: &[u64], short: &[u64], words: &mut [u64]) {
    if short.len() < KARATSUBA_CUTOFF {
        schoolbook(long, short, words);
        return;
    }

    let capacity = if long.len() / 2 >= short.len() {
        2 * short.len() + scratch_len(short.len())
    } else {
        scratch_len(long.len())
    };
    let mut scratch = vec![0; capacity];
    multiply(long, short, words, &mut scratch);
}

// For 24 <= n < 40 all child products are below the cutoff.
// For n >= 40 limbs Karatsuba needs 4h scratch words plus one child
// of length h = ceil(n/2)+1. Toom needs 8t plus a child of length
// t = ceil(n/3)+1. Both 9h and 13t fit in 5n. Chunking needs at
// most 7 * floor(n/2) words, including recursive workspace.
fn scratch_len(n: usize) -> usize {
    n.checked_mul(5).expect("multiplication workspace overflow")
}

// A zeroed destination large enough for both factors. A u128 can hold
// (2^64-1)^2 plus one output word and one carry without overflow.
pub(super) fn schoolbook(long: &[u64], short: &[u64], words: &mut [u64]) {
    for (offset, &right) in short.iter().enumerate() {
        let end = offset + long.len();
        let mut carry = 0;
        for (word, &left) in words[offset..end].iter_mut().zip(long) {
            (*word, carry) = left.carrying_mul_add(right, *word, carry);
        }
        words[end] = carry;
    }
}

fn significant_words(words: &[u64]) -> &[u64] {
    let len = words
        .iter()
        .rposition(|&word| word != 0)
        .map_or(0, |index| index + 1);
    &words[..len]
}

fn multiply(left: &[u64], right: &[u64], words: &mut [u64], scratch: &mut [u64]) {
    let left = significant_words(left);
    let right = significant_words(right);
    let (long, short) = if left.len() >= right.len() {
        (left, right)
    } else {
        (right, left)
    };
    if short.len() < KARATSUBA_CUTOFF {
        schoolbook(long, short, words);
        return;
    }

    if short.len() >= TOOM_CUTOFF && short.len() > 2 * long.len().div_ceil(3) {
        toom::product(long, short, words, scratch);
        return;
    }

    let split = long.len() / 2;
    if split >= short.len() {
        let (partial, scratch) = scratch.split_at_mut(2 * short.len());
        for (index, chunk) in long.chunks(short.len()).enumerate() {
            let partial = &mut partial[..chunk.len() + short.len()];
            partial.fill(0);
            multiply(chunk, short, partial, scratch);
            add(
                &mut words[index * short.len()..],
                significant_words(partial),
            );
        }
        return;
    }

    let (long_low, long_high) = long.split_at(split);
    let (short_low, short_high) = short.split_at(split);
    let half_sum_len = long_high.len() + 1;
    let (long_sum, scratch) = scratch.split_at_mut(half_sum_len);
    let (short_sum, scratch) = scratch.split_at_mut(half_sum_len);
    let (middle, scratch) = scratch.split_at_mut(2 * half_sum_len);

    let (low, high) = words[..long.len() + short.len()].split_at_mut(2 * split);
    multiply(long_low, short_low, low, scratch);
    multiply(long_high, short_high, high, scratch);

    // The product of the sums includes both outer products and both cross terms.
    // Subtract the outer products before adding the cross terms at the split.
    sum_halves(long_sum, long_low, long_high);
    sum_halves(short_sum, short_low, short_high);
    middle.fill(0);
    multiply(long_sum, short_sum, middle, scratch);
    subtract(middle, low);
    subtract(middle, high);
    add(&mut words[split..], significant_words(middle));
}

fn sum_halves(words: &mut [u64], low: &[u64], high: &[u64]) {
    let (lower, upper) = words.split_at_mut(low.len());
    lower.copy_from_slice(low);
    upper.fill(0);
    add(words, high);
}

fn add(words: &mut [u64], addend: &[u64]) {
    let (overlap, tail) = words.split_at_mut(addend.len());
    let mut carry = false;
    for (word, &addend) in overlap.iter_mut().zip(addend) {
        (*word, carry) = word.carrying_add(addend, carry);
    }
    for word in tail {
        if !carry {
            break;
        }
        (*word, carry) = word.overflowing_add(1);
    }
    debug_assert!(!carry);
}

fn subtract(words: &mut [u64], subtrahend: &[u64]) {
    let (overlap, tail) = words.split_at_mut(subtrahend.len());
    let mut borrow = false;
    for (word, &subtrahend) in overlap.iter_mut().zip(subtrahend) {
        (*word, borrow) = word.borrowing_sub(subtrahend, borrow);
    }
    for word in tail {
        if !borrow {
            break;
        }
        (*word, borrow) = word.overflowing_sub(1);
    }
    debug_assert!(!borrow);
}

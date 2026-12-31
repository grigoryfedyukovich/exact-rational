//! Hash canonical values without hashing unused inline limbs or storage tags.
use super::{BigUint, Integer, Mag};
use core::hash::{Hash, Hasher};

// Width tags delimit the stream, and the sign occupies a disjoint tag bit.
// Large values include the canonical limb count through slice hashing.
#[inline]
fn hash_magnitude<H: Hasher>(magnitude: &BigUint, negative: bool, state: &mut H) {
    let sign = u8::from(negative) << 2;
    match &magnitude.0 {
        Mag::Small([lo, 0]) => {
            state.write_u8(sign);
            state.write_u64(*lo);
        }
        Mag::Small([lo, hi]) => {
            state.write_u8(sign | 1);
            state.write_u64(*lo);
            state.write_u64(*hi);
        }
        Mag::Large(n) => {
            state.write_u8(sign | 2);
            n.0.as_slice().hash(state);
        }
    }
}

impl Hash for BigUint {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_magnitude(self, false, state);
    }
}

impl Hash for Integer {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_magnitude(&self.mag, self.negative, state);
    }
}

#[cfg(feature = "num-compat")]
impl Integer {
    pub(super) fn hash_ratio_value<H: Hasher>(&self, denominator: &Self, state: &mut H) {
        if self.is_zero() {
            // Raw zero with any denominator compares equal to reduced zero.
            Self::ZERO.hash(state);
            Self::ONE.hash(state);
            return;
        }
        if denominator.is_zero() {
            // new_raw permits invalid denominators. Preserve the nonpanicking
            // hash behavior for these values, without attempting reduction.
            denominator.hash(state);
            return;
        }
        if denominator.is_one() {
            self.hash(state);
            denominator.hash(state);
            return;
        }
        if let Some((n, d)) = self.ratio_reduced(denominator) {
            n.hash(state);
            d.hash(state);
            return;
        }
        let negative = self.negative ^ denominator.negative;
        let g = self.mag.gcd(&denominator.mag);
        if g.is_one() {
            hash_magnitude(&self.mag, negative, state);
            hash_magnitude(&denominator.mag, false, state);
        } else {
            hash_magnitude(&self.mag.div_exact(&g), negative, state);
            hash_magnitude(&denominator.mag.div_exact(&g), false, state);
        }
    }
}

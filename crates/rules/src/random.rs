use std::hash::{BuildHasher, Hasher, RandomState};
use std::ops::RangeInclusive;

/// A small random generator with a seed. The same seed always gives the same round.
#[derive(Clone, Debug)]
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator that is different at each start of the game.
    pub fn from_system() -> Self {
        Self::new(RandomState::new().build_hasher().finish())
    }

    pub fn number(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a whole number that is less than the limit. All numbers have the same probability.
    pub fn below(&mut self, limit: u64) -> u64 {
        let mut product = self.number() as u128 * limit as u128;
        if (product as u64) < limit {
            let smallest = limit.wrapping_neg() % limit;
            while (product as u64) < smallest {
                product = self.number() as u128 * limit as u128;
            }
        }
        (product >> 64) as u64
    }

    pub fn whole(&mut self, range: RangeInclusive<i64>) -> i64 {
        let (low, high) = range.into_inner();
        low + self.below((high - low) as u64 + 1) as i64
    }

    pub fn between(&mut self, range: RangeInclusive<f32>) -> f32 {
        let (low, high) = range.into_inner();
        // The generator gives 2^24 + 1 different positions between the two limits.
        const STEPS: u32 = 1 << 24;
        const LIMIT: u32 = STEPS + 1;
        let mut product = self.number() as u32 as u64 * LIMIT as u64;
        if (product as u32) < LIMIT {
            let smallest = LIMIT.wrapping_neg() % LIMIT;
            while (product as u32) < smallest {
                product = self.number() as u32 as u64 * LIMIT as u64;
            }
        }
        let step = (product >> 32) as u32;
        if step == STEPS { high } else { (high - low) * (step as f32 * (f32::EPSILON / 2.0)) + low }
    }

    /// Puts the values into a random order.
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_their_range() {
        let mut random = Random::new(7);
        let mut found = [false; 5];
        for _ in 0..1000 {
            assert!((-1.5..=2.0).contains(&random.between(-1.5..=2.0)));
            found[(random.whole(-2..=2) + 2) as usize] = true;
        }
        assert_eq!(found, [true; 5]);
        assert_eq!(random.whole(3..=3), 3);
    }
}

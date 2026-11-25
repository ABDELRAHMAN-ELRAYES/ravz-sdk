/// Pure-`std` deterministic XorShift64* / SplitMix64 pseudo-random number generator.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Prng {
    state: u64,
}

impl Prng {
    /// Initializes the PRNG from an arbitrary `seed` via SplitMix64avalanche mixing.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let mixed = z ^ (z >> 31);
        Self {
            state: if mixed == 0 {
                0xCAFE_BABE_DEAD_BEEF
            } else {
                mixed
            },
        }
    }

    /// Generates the next 64-bit pseudo-random unsigned integer using XorShift64*.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Generates a uniform index in `0..upper_exclusive` (returns `0` when `upper_exclusive <= 1`).
    pub fn gen_index(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() % (upper_exclusive as u64)) as usize
    }

    /// Generates an integer in `low..=high`.
    pub fn gen_range_inclusive(&mut self, low: usize, high: usize) -> usize {
        if low >= high {
            return low;
        }
        low + self.gen_index(high - low + 1)
    }

    pub fn gen_bool(&mut self, numerator: u32, denominator: u32) -> bool {
        if denominator == 0 {
            return false;
        }
        (self.next_u64() % u64::from(denominator)) < u64::from(numerator)
    }

    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            let idx = self.gen_index(items.len());
            items.get(idx)
        }
    }
}

/// Delta-debugging sequence shrinker: minimizes a failing action trace `failing` while preserving
/// `reproduces(&candidate) == true`.
#[must_use]
pub fn shrink_sequence<T: Clone, F: FnMut(&[T]) -> bool>(
    failing: &[T],
    mut reproduces: F,
) -> Vec<T> {
    let mut current = failing.to_vec();
    if current.is_empty() {
        return current;
    }

    let mut chunk_size = (current.len() / 2).max(1);
    while !current.is_empty() {
        let mut reduced_in_pass = false;
        let mut start = 0usize;

        while start < current.len() {
            let end = (start + chunk_size).min(current.len());
            if end - start == current.len() {
                break;
            }
            let mut candidate = Vec::with_capacity(current.len() - (end - start));
            candidate.extend_from_slice(&current[..start]);
            candidate.extend_from_slice(&current[end..]);

            if reproduces(&candidate) {
                current = candidate;
                reduced_in_pass = true;
                chunk_size = chunk_size.min(current.len().max(1));
            } else {
                start += chunk_size;
            }
        }

        if chunk_size == 1 {
            if !reduced_in_pass {
                break;
            }
        } else {
            chunk_size = (chunk_size / 2).max(1);
        }
    }

    current
}

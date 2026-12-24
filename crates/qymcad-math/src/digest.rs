//! THE ONE HASH OF BYTES whose value is written down, and how 128 bits of it are written ([`Bits128`]): FNV-1a over 64
//! and over 128 bits, spelled out here rather than
//! taken from the standard library, whose hasher may change between compiler releases. A name of a face written into a
//! file, a recipe key stamped into the cache section of a saved file and a key of a memo of the kernel all mean the
//! same on every machine and every release. The one job owned here: the two FNV-1a hashes, and the digest of a whole
//! file ([`digest_of_file`]), which takes sixteen bytes at a step where the others take one.

use crate::work::{WorkKind, did};

/// The FNV-1a 64-bit offset basis.
const OFFSET_64: u64 = 0xcbf2_9ce4_8422_2325;
/// The FNV-1a 64-bit prime.
const PRIME_64: u64 = 0x0000_0100_0000_01b3;
/// The FNV-1a 128-bit offset basis.
const OFFSET_128: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
/// The FNV-1a 128-bit prime.
const PRIME_128: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// FNV-1a over 64 bits, fed byte by byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fnv64 {
    state: u64,
}

impl Fnv64 {
    /// The hash of nothing yet.
    #[must_use]
    pub fn new() -> Fnv64 {
        Fnv64 { state: OFFSET_64 }
    }

    /// Feeds bytes, in their order.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state = (self.state ^ u64::from(*byte)).wrapping_mul(PRIME_64);
        }
    }

    /// The hash of what was fed.
    #[must_use]
    pub fn value(self) -> u64 {
        self.state
    }
}

impl Default for Fnv64 {
    fn default() -> Fnv64 {
        Fnv64::new()
    }
}

/// FNV-1a over 128 bits, fed byte by byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fnv128 {
    state: u128,
}

impl Fnv128 {
    /// The hash of nothing yet.
    #[must_use]
    pub fn new() -> Fnv128 {
        Fnv128 { state: OFFSET_128 }
    }

    /// Feeds bytes, in their order.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state = (self.state ^ u128::from(*byte)).wrapping_mul(PRIME_128);
        }
    }

    /// The hash of what was fed.
    #[must_use]
    pub fn value(self) -> u128 {
        self.state
    }
}

impl Default for Fnv128 {
    fn default() -> Fnv128 {
        Fnv128::new()
    }
}

/// The two odd multipliers of [`spread`]: the 128-bit multiplier and increment of the PCG generator, each odd.
const SPREAD_FIRST: u128 = 0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645;
const SPREAD_SECOND: u128 = 0x5851_f42d_4c95_7f2d_1405_7b7e_f767_814f;

/// A HASH SPREAD OVER ALL ITS BITS: xor-shifts and odd multiplies, each a bijection of the 128 bits, make every bit of
/// the result depend on every bit of `bits`. What hashes that are summed go through first, for the low bits of FNV-1a
/// depend on the low bits of the bytes alone, and the sum of the raw hashes of two entries that differ in a few bits
/// cancels.
#[must_use]
pub fn spread(bits: u128) -> u128 {
    let mut x = bits;
    x ^= x >> 67;
    x = x.wrapping_mul(SPREAD_FIRST);
    x ^= x >> 61;
    x = x.wrapping_mul(SPREAD_SECOND);
    x ^ (x >> 64)
}

/// The bytes [`digest_of_file`] takes at one step.
const WORD: usize = 16;

/// THE DIGEST OF A WHOLE FILE held in memory: sixteen bytes at a step, each step a bijection of the state, so a file of
/// hundreds of megabytes is digested in the time it is read from memory in. Files of different lengths differ from the
/// first step. Written into saved files as part of a key, so its steps never change.
#[must_use]
pub fn digest_of_file(bytes: &[u8]) -> u128 {
    did(WorkKind::ByteDigested, bytes.len());
    let length = u128::from(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    let mut state = spread(OFFSET_128 ^ length);
    let (words, rest) = bytes.as_chunks::<WORD>();
    for word in words {
        state = spread(state ^ u128::from_le_bytes(*word));
    }
    let mut last = [0u8; WORD];
    for (to, from) in last.iter_mut().zip(rest) {
        *to = *from;
    }
    spread(state ^ u128::from_le_bytes(last))
}

/// 128 bits as two halves of 64: how a key or a digest of 128 bits is written into a file whose format holds no integer
/// of 128 bits (RON as the workspace builds it, the cache of the derived data). THE one door of that writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Bits128 {
    high: u64,
    low: u64,
}

impl Bits128 {
    /// The halves of `bits`.
    #[must_use]
    pub fn of(bits: u128) -> Bits128 {
        Bits128 {
            high: u64::try_from(bits >> 64).unwrap_or(0),
            low: u64::try_from(bits & u128::from(u64::MAX)).unwrap_or(0),
        }
    }

    /// The 128 bits again.
    #[must_use]
    pub fn get(self) -> u128 {
        (u128::from(self.high) << 64) | u128::from(self.low)
    }
}

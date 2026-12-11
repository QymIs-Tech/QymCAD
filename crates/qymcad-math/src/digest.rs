//! THE ONE HASH OF BYTES whose value is written down, and how 128 bits of it are written ([`Bits128`]): FNV-1a over 64
//! and over 128 bits, spelled out here rather than
//! taken from the standard library, whose hasher may change between compiler releases. A name of a face written into a
//! file, a recipe key stamped into the cache section of a saved file and a key of a memo of the kernel all mean the
//! same on every machine and every release. The one job owned here: the two FNV-1a hashes.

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

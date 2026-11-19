//! The opaque keys the port receives: a body, the node that made it, a sketch entity, a part. The port allocates
//! none of them; each is the packed form of an id of the document or of the rebuild, carried through and handed back
//! unchanged. The one job owned here is "carry a key the kernel must not interpret".

use serde::{Deserialize, Serialize};

/// A body the session holds a shape for. The rebuild derives it from the node that makes the body and the output slot
/// of that node and packs it into 64 bits; the kernel only compares and stores it. A body handed to the kernel that it
/// does not hold is a refusal, never a fresh empty body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyKey {
    bits: u64,
}

impl BodyKey {
    /// The key packed by the rebuild.
    #[must_use]
    pub const fn from_bits(bits: u64) -> BodyKey {
        BodyKey { bits }
    }

    /// The packed key, for the rebuild to unpack and for the kernel's own records.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }
}

/// The timeline node an operation belongs to: what the faces it makes are named after. Packed by the rebuild from the
/// document's node id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeKey {
    bits: u64,
}

impl NodeKey {
    /// The key packed by the rebuild.
    #[must_use]
    pub const fn from_bits(bits: u64) -> NodeKey {
        NodeKey { bits }
    }

    /// The packed key.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }
}

/// A sketch entity or sketch point a face is named after (the wall of a profile edge, the bore of a hole placed at a
/// point, the caps of a region). Packed by the rebuild from the document's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityKey {
    bits: u64,
}

impl EntityKey {
    /// The key packed by the rebuild.
    #[must_use]
    pub const fn from_bits(bits: u64) -> EntityKey {
        EntityKey { bits }
    }

    /// The packed key.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }
}

/// The part a body belongs to, as a clash question needs it: bodies of one part overlap as they are made and are not
/// asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PartKey {
    bits: u64,
}

impl PartKey {
    /// The key packed by the caller from the document's component id.
    #[must_use]
    pub const fn from_bits(bits: u64) -> PartKey {
        PartKey { bits }
    }

    /// The packed key.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }
}

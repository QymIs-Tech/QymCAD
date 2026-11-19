//! The identity of a derived body: the node that makes it and which of that node's bodies it is. The one job owned
//! here is "name a body without allocating anything": the key is a pure function of the document, so a rebuild, an
//! undo and a reload give every body the same key, and an authored reference ([`BodyRef`]) is the same pair.

use qymcad_doc::{BodyRef, BodySlot, Id, Node};
use qymcad_kernel_port::BodyKey as KernelKey;

use crate::RebuildRefusal;

/// How many bits of a packed kernel key hold the slot; the node id takes the rest. Sixteen bits are 65 536 bodies per
/// node: a cut parts a body into tens of pieces at most, and a split into a handful.
const SLOT_BITS: u32 = 16;

/// A body of the rebuild: made by `node`, the `slot`-th body of that node (slot 0 the node's own body, the further
/// slots the pieces of a cut or a split). Derived, never allocated: the same document gives the same keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyKey {
    /// The node that makes the body.
    pub node: Id<Node>,
    /// Which of its bodies.
    pub slot: BodySlot,
}

impl BodyKey {
    /// The node's own body.
    #[must_use]
    pub fn own(node: Id<Node>) -> BodyKey {
        BodyKey { node, slot: BodySlot::OWN }
    }

    /// The key packed for the kernel port: the node id in the high bits, the slot in the low sixteen.
    ///
    /// # Errors
    ///
    /// [`RebuildRefusal::BodyKeyTooLarge`] when the node id needs more than 48 bits or the slot more than 16: the
    /// kernel would otherwise hold two bodies under one key.
    pub fn kernel(self) -> Result<KernelKey, RebuildRefusal> {
        let node = self.node.raw();
        let slot = u64::from(self.slot.index);
        if node >> (u64::BITS - SLOT_BITS) != 0 || slot >> SLOT_BITS != 0 {
            return Err(RebuildRefusal::BodyKeyTooLarge { node: self.node });
        }
        Ok(KernelKey::from_bits((node << SLOT_BITS) | slot))
    }
}

impl From<BodyRef> for BodyKey {
    fn from(body: BodyRef) -> BodyKey {
        BodyKey { node: body.node, slot: body.slot }
    }
}

impl From<BodyKey> for BodyRef {
    fn from(body: BodyKey) -> BodyRef {
        BodyRef { node: body.node, slot: body.slot }
    }
}

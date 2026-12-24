//! The recipe key of a node: one number that changes exactly when something the node's build reads changes. The one
//! job owned here is "say whether a node needs work": there is no dirty flag anywhere, a node needs work iff its
//! recipe key differs from the one the previous derived data was built with.
//!
//! What goes in: the node's own record without its name (a rename builds nothing), the record it holds its place for
//! (a sketch, a datum, a pattern of components, again without the name), the evaluated number of every value the node
//! or that record owns (a parameter that moves a dimension moves the key even when the formula text stays), the recipe
//! keys of every node it reads (so a change flows down without a walker of its own), the digests of the embedded files
//! it reads, and the quality of the meshes. Records go in through their own serialization, so a field added to a
//! record is in the key without anyone remembering it: by the digest the key of the document takes them by, no text
//! made.
//!
//! The hash is FNV-1a over 128 bits ([`qymcad_math::Fnv128`]): the standard hasher may change between compiler releases, and a
//! key travels in the cache section of a saved file.

use serde::Serialize;

/// The recipe key of a node, of a sketch or of a datum. Two equal keys mean equal inputs (up to a 128-bit collision),
/// so the result built for one stands for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecipeKey {
    bits: u128,
}

impl RecipeKey {
    /// The 128 bits, for a cache stamp.
    #[must_use]
    pub fn bits(self) -> u128 {
        self.bits
    }

    /// The key of 128 bits read back from a cache stamp.
    pub(crate) fn from_bits(bits: u128) -> RecipeKey {
        RecipeKey { bits }
    }
}

/// What a value fed to the recipe is, written before it so two kinds of input never feed the same bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    /// A record, through its serialization.
    Record,
    /// An evaluated number.
    Number,
    /// The key of an input.
    Input,
    /// A digest of embedded bytes.
    Digest,
    /// A count closing a list.
    Count,
}

impl Part {
    fn tag(self) -> u8 {
        match self {
            Part::Record => 1,
            Part::Number => 2,
            Part::Input => 3,
            Part::Digest => 4,
            Part::Count => 5,
        }
    }
}

/// A running recipe hash.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Recipe {
    state: qymcad_math::Fnv128,
}

impl Recipe {
    /// A recipe of nothing yet.
    pub(crate) fn start() -> Recipe {
        Recipe { state: qymcad_math::Fnv128::new() }
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.state.bytes(bytes);
    }

    fn tag(&mut self, part: Part) {
        self.bytes(&[part.tag()]);
    }

    /// Feeds a record by the digest of its serialization ([`qymcad_doc::record_digest`]), no text made.
    pub(crate) fn record<T: Serialize + ?Sized>(&mut self, record: &T) {
        self.record_digested(qymcad_doc::record_digest(record));
    }

    /// Feeds a record by its `digest`, known already ([`qymcad_doc::SketchDigests`]): as [`Recipe::record`] feeds it.
    pub(crate) fn record_digested(&mut self, digest: u128) {
        self.tag(Part::Record);
        self.bytes(&digest.to_le_bytes());
    }

    /// Feeds an evaluated number by its bits, so `-0` and `0` and every distinct number differ.
    pub(crate) fn number(&mut self, number: f64) {
        self.tag(Part::Number);
        self.bytes(&number.to_bits().to_le_bytes());
    }

    /// Feeds the key of an input.
    pub(crate) fn input(&mut self, key: RecipeKey) {
        self.tag(Part::Input);
        self.bytes(&key.bits.to_le_bytes());
    }

    /// Feeds the digest of embedded bytes ([`qymcad_doc::FileBytes::digest`]).
    pub(crate) fn digested(&mut self, digest: u128) {
        self.tag(Part::Digest);
        self.bytes(&digest.to_le_bytes());
    }

    /// Feeds a count.
    pub(crate) fn count(&mut self, count: usize) {
        self.tag(Part::Count);
        self.bytes(&u64::try_from(count).unwrap_or(u64::MAX).to_le_bytes());
    }

    /// The key so far.
    pub(crate) fn finish(self) -> RecipeKey {
        RecipeKey { bits: self.state.value() }
    }
}

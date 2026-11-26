//! The derived data as the cache section of a saved file holds it: written by [`Derived::to_cache`], read back by
//! [`Derived::from_cache`], so a document opened from its bundle shows its bodies without rebuilding. The one job owned
//! here is "derived data to bytes and back".
//!
//! The bytes are versioned ([`CACHE_VERSION`]) and stamped with the authored key of the document they were derived
//! from; bytes of another version or of another document are refused, the cache dropped, and a rebuild follows. What a
//! cache cannot hold (the reason of a refused node, a note that carries a kernel refusal, the faults of the
//! assembly solve) is not guessed: the node is written as not reached, the solve as owed, and the first run after
//! opening derives them again, every body only in a blob loaded rather than built. A body brought in and kept as it
//! came is held as built with its warning, the reason the door gave left out, so it is not laid anew at every open.

mod form;
mod packed;
mod solve;

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::DocKey;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

use crate::derived::{DerivedParts, Settle, Witnesses};
use crate::{Derived, DerivedRev, RebuildEnd, RebuildReport};
use form::{
    Bits, CacheFile, CachedBody, CachedDatum, CachedKey, CachedNode, CachedPartBody, CachedSketch, CachedWitness, Owed,
};
use solve::CachedAssembly;

/// The layout of the cache bytes, and of the recipe keys they are stamped with: 18 since a body made otherwise than its
/// file kept is noted by its slot, gone and added ones too, 17 since a blend keeps how it overflows its face, 16 since a sharp edge keeps which way
/// it goes (convex or concave), 15 since a rounding run out to nothing says so, 14 since the quality the meshes were
/// laid at is kept with them and is part of every recipe key, 13 since a joint reading is held in radians and a seat's
/// recipe holds the references it is let read by, 12 since a sweep along a path with corners is mitred there, 11 since
/// an edge keeps the kind of its curve as one value (a circle, a line, another), and since a datum plane is tilted
/// about its offset point and a mirror or a pattern that adds nothing builds. Bytes of another layout are refused and
/// the document is rebuilt.
pub const CACHE_VERSION: u32 = 18;

/// Why derived data was not written to a cache, or a cache was not read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheRefusal {
    /// The derived data is of no revision: nothing was derived to write.
    NothingDerived,
    /// The derived data could not be written.
    Unwritten,
    /// The bytes are not a cache.
    Unreadable,
    /// The cache is of another layout.
    Version {
        /// The layout of the bytes.
        got: u32,
    },
    /// The cache was derived from another document than the one opened.
    OtherDocument,
    /// A body of the cache does not make a body: its faces do not fit its mesh.
    BodyBroken,
}

impl Said for CacheRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            CacheRefusal::NothingDerived => Phrase::new(key!("rebuild-cache-nothing-derived")),
            CacheRefusal::Unwritten => Phrase::new(key!("rebuild-cache-unwritten")),
            CacheRefusal::Unreadable => Phrase::new(key!("rebuild-cache-unreadable")),
            CacheRefusal::Version { got } => Phrase::new(key!("rebuild-cache-version")).with("got", Arg::count(*got)),
            CacheRefusal::OtherDocument => Phrase::new(key!("rebuild-cache-other-document")),
            CacheRefusal::BodyBroken => Phrase::new(key!("rebuild-cache-body-broken")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CacheRefusal::NothingDerived | CacheRefusal::Unwritten => Tone::Error,
            CacheRefusal::Unreadable
            | CacheRefusal::Version { .. }
            | CacheRefusal::OtherDocument
            | CacheRefusal::BodyBroken => Tone::Info,
        }
    }
}

/// The head of the cache bytes: read first, so bytes of another layout are told by their version and not by a field
/// they lack. It is a document of its own on the first line, ahead of the whole cache: read out of the whole, its two
/// fields cost a skip of every other value, and the reader of the text format looks for a range operator in all of the
/// text left at each number it skips - 400 s for the 1.9 MB cache of the shipped cooler, against 0.2 s for the head
/// alone and the whole read once.
#[derive(Serialize, Deserialize)]
struct Head {
    version: u32,
    stamp: Bits,
}

/// What stands between the head and the cache. The text format escapes a line break inside a string, so the first
/// one ends the head.
const HEAD_END: char = '\n';

impl Derived {
    /// The derived data as the bytes of a cache section, stamped with the authored key of the document it was derived
    /// from ([`Derived::for_key`]).
    ///
    /// # Errors
    ///
    /// [`CacheRefusal::NothingDerived`] for derived data of no revision ([`Derived::empty`]),
    /// [`CacheRefusal::Unwritten`] when it could not be written.
    pub fn to_cache(&self) -> Result<Vec<u8>, CacheRefusal> {
        let stamp = self.for_key().ok_or(CacheRefusal::NothingDerived)?;
        let mut owed = Owed::Nothing;
        let nodes = self.nodes().iter().map(|(id, n)| CachedNode::of(*id, n, &mut owed)).collect();
        // derived data with nodes held for a sketch open is owed a whole run: kept as it is, a file opened would show
        // the bodies from before the sketch and never build them
        if !self.assembly().faults.is_empty() || self.settle() == Settle::Held {
            owed = Owed::Run;
        }
        let file = CacheFile {
            version: CACHE_VERSION,
            stamp: Bits::of(stamp.bits()),
            rev: self.rev().number(),
            owed,
            nodes,
            bodies: self.bodies().iter().map(|(key, b)| CachedBody::of(*key, b)).collect(),
            sketches: self.sketches().iter().map(|(id, s)| CachedSketch::of(*id, s)).collect(),
            datums: self.datums().iter().map(|(id, place)| CachedDatum::of(*id, *place)).collect(),
            part_bodies: self
                .part_bodies()
                .iter()
                .map(|(part, body)| CachedPartBody { part: *part, body: CachedKey::of(*body) })
                .collect(),
            assembly: CachedAssembly::of(self.assembly()),
            names: self.names().clone(),
            witnesses: self.witnesses().all().map(CachedWitness::of).collect(),
            meshed_at: self.meshed_at(),
        };
        let head = Head { version: CACHE_VERSION, stamp: Bits::of(stamp.bits()) };
        let head = ron::to_string(&head).map_err(|_| CacheRefusal::Unwritten)?;
        let body = ron::to_string(&file).map_err(|_| CacheRefusal::Unwritten)?;
        Ok(format!("{head}{HEAD_END}{body}").into_bytes())
    }

    /// The derived data a cache section holds, as a document opened from its bundle holds it: every exact shape only
    /// in a blob ([`crate::ShapeHeld::BlobOnly`]), of no revision until the scheduler follows the first head of the
    /// document whose key it was derived from ([`crate::Rebuilder::follow`]). A node the cache could not hold whole
    /// stands as not reached, its last bodies standing, and the first run builds it again.
    ///
    /// # Errors
    ///
    /// [`CacheRefusal::Unreadable`] for bytes that are not a cache, [`CacheRefusal::Version`] for a cache of another
    /// layout, [`CacheRefusal::OtherDocument`] for a cache stamped with another key than `for_key`,
    /// [`CacheRefusal::BodyBroken`] for a body whose faces do not fit its mesh.
    pub fn from_cache(bytes: &[u8], for_key: &DocKey) -> Result<Derived, CacheRefusal> {
        let text = core::str::from_utf8(bytes).map_err(|_| CacheRefusal::Unreadable)?;
        let (head, body) = text.split_once(HEAD_END).ok_or(CacheRefusal::Unreadable)?;
        let head: Head = ron::from_str(head).map_err(|_| CacheRefusal::Unreadable)?;
        if head.version != CACHE_VERSION {
            return Err(CacheRefusal::Version { got: head.version });
        }
        if head.stamp.get() != for_key.bits() {
            return Err(CacheRefusal::OtherDocument);
        }
        let file: CacheFile = ron::from_str(body).map_err(|_| CacheRefusal::Unreadable)?;
        let mut bodies = BTreeMap::new();
        for body in file.bodies {
            let read = body.read().ok_or(CacheRefusal::BodyBroken)?;
            bodies.insert(read.key, read.derived);
        }
        let parts = DerivedParts {
            rev: DerivedRev::at(file.rev),
            for_doc: None,
            for_key: Some(*for_key),
            nodes: file.nodes.into_iter().map(CachedNode::read).map(|n| (n.id, n.derived)).collect(),
            bodies,
            sketches: file.sketches.into_iter().map(CachedSketch::read).map(|s| (s.id, s.derived)).collect(),
            datums: file.datums.into_iter().map(|d| (d.datum, d.place())).collect(),
            part_bodies: file.part_bodies.into_iter().map(|p| (p.part, p.body.key())).collect(),
            assembly: file.assembly.read(),
            names: Arc::new(file.names),
            meshed_at: file.meshed_at,
            sources: BTreeMap::new(),
            report: RebuildReport { ended: RebuildEnd::Done, ..RebuildReport::default() },
            settle: match file.owed {
                Owed::Nothing => Settle::Settled,
                Owed::Run => Settle::Again,
            },
            witnesses: Arc::new(
                Witnesses::default().with(file.witnesses.into_iter().map(CachedWitness::read).collect()),
            ),
        };
        Ok(Derived::from_parts(parts))
    }
}

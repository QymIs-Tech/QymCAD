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

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use qymcad_doc::{DocKey, NameId};
use qymcad_math::Bits128;
use qymcad_mesh::{Built, MeshShelf};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

use crate::derived::{DerivedParts, Settle, Witnesses};
use crate::{BodyDerived, Derived, DerivedRev, RebuildEnd, RebuildReport};
use form::{
    CacheFile, CachedBody, CachedDatum, CachedDrawn, CachedKey, CachedNode, CachedPartBody, CachedSketch,
    CachedWitness, Owed,
};
use packed::{ListsIn, ListsOut};
use solve::CachedAssembly;

/// The layout of the cache bytes, and of the recipe keys they are stamped with: raised by one whenever what the bytes
/// hold, what a recipe key covers or what the kernel builds of one key changes - a body saved cut through by an
/// extrusion along a face stands until it is built again. Bytes of another layout are refused and the document is
/// rebuilt.
pub const CACHE_VERSION: u32 = 30;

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
    stamp: Bits128,
    /// How many bytes the text of the cache takes behind the head; the lists of numbers follow it. A head of a layout
    /// without them reads as none, and is refused by its version.
    #[serde(default)]
    text: usize,
}

/// What stands between the head and the cache. The text format escapes a line break inside a string, so the first
/// one ends the head.
const HEAD_END: u8 = b'\n';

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
        let mut lists = ListsOut::default();
        let mut drawn: Vec<CachedDrawn> = Vec::new();
        // the bodies already written by what they share, a part standing a thousand times drawn once
        let mut written: Vec<&BodyDerived> = Vec::new();
        let mut at: HashMap<*const Built<NameId>, usize> = HashMap::new();
        let mut bodies = Vec::with_capacity(self.bodies().len());
        for (key, body) in self.bodies() {
            let place = Arc::as_ptr(&body.built);
            let before = at.get(&place).copied().filter(|k| written.get(*k).is_some_and(|w| w.is_drawn_as(body)));
            let record = before.unwrap_or_else(|| {
                drawn.push(CachedDrawn::of(body, &mut lists));
                written.push(body);
                at.insert(place, drawn.len() - 1);
                drawn.len() - 1
            });
            bodies.push(CachedBody::of(*key, body, record));
        }
        let file = CacheFile {
            version: CACHE_VERSION,
            stamp: Bits128::of(stamp.bits()),
            rev: self.rev().number(),
            owed,
            nodes,
            drawn,
            bodies,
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
        let text = ron::to_string(&file).map_err(|_| CacheRefusal::Unwritten)?;
        let head = Head { version: CACHE_VERSION, stamp: Bits128::of(stamp.bits()), text: text.len() };
        let head = ron::to_string(&head).map_err(|_| CacheRefusal::Unwritten)?;
        Ok([head.as_bytes(), &[HEAD_END], text.as_bytes(), lists.bytes()].concat())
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
        let unread = CacheRefusal::Unreadable;
        let end = bytes.iter().position(|b| *b == HEAD_END).ok_or(unread.clone())?;
        let (head, behind) = bytes.split_at(end);
        let head: Head = ron::de::from_bytes(head).map_err(|_| unread.clone())?;
        if head.version != CACHE_VERSION {
            return Err(CacheRefusal::Version { got: head.version });
        }
        if head.stamp.get() != for_key.bits() {
            return Err(CacheRefusal::OtherDocument);
        }
        let (text, lists) = behind.get(1..).and_then(|b| b.split_at_checked(head.text)).ok_or(unread.clone())?;
        let file: CacheFile = ron::de::from_bytes(text).map_err(|_| unread)?;
        let lists = ListsIn { bytes: lists };
        let mut bodies = BTreeMap::new();
        let mut meshes = MeshShelf::default();
        let drawn = file
            .drawn
            .into_iter()
            .map(|d| d.read(lists, &mut meshes))
            .collect::<Option<Vec<_>>>()
            .ok_or(CacheRefusal::BodyBroken)?;
        for body in file.bodies {
            let read = body.read(&drawn).ok_or(CacheRefusal::BodyBroken)?;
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

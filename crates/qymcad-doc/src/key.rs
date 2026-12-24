//! The dirty key: one number that changes exactly when what the person authored changes.
//!
//! [`Document::authored_key`] destructures the document field by field, so a field added to [`Document`] does not
//! compile until the key has decided it. Every field of a document is authored (derived data, the active component,
//! the selection and the view are not in [`Document`] at all), so every field is in the key, and nothing a rebuild, a
//! solver or a navigation does can move it: opening a document and touching nothing never asks to save.
//!
//! The records go in through their own serialization (`feed`), so a field added to a record is in the key without
//! anyone remembering it. The key is computed once per commit by [`crate::History`], never per frame. A commit reuses
//! the part of the key of every store the edit did not touch (the store is still the same shared value), so the cost
//! of a key is the cost of the stores that changed: the digest of an embedded original of hundreds of megabytes comes
//! with its bytes ([`crate::FileBytes`]), so the commit that adds it passes over none of them.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use crate::document::{DocFields, Timeline};
use crate::records::{
    AxisRec, Colours, CompPatternRec, ComponentRec, ConnectorRec, ExternalRefRec, FreeContourRec, JointRec, MateRec,
    ParamRec, PlaneRec, PointRec, RelationRec, SketchRec,
};
use crate::{BodyMarks, DocMeta, DocSettings, Document, Id, Names, Sections, Store, StoreKind};

mod digests;
mod feed;
mod sources;
mod sums;
#[cfg(test)]
mod tests;

pub use digests::{SketchDigests, StoreDigests};
use feed::{KeyHasher, feed};
use sums::{SketchSums, Summed};

/// The key of the authored content of a document. Two documents with equal keys hold the same authored data (up to
/// a 128-bit hash collision); the session compares the head's key with the key of the revision last saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocKey {
    bits: u128,
}

impl DocKey {
    /// The 128 bits, for the cache stamp of a saved file.
    #[must_use]
    pub fn bits(self) -> u128 {
        self.bits
    }

    /// A key read back from a cache stamp. It is compared with keys of documents, never used to make one.
    #[must_use]
    pub fn from_bits(bits: u128) -> DocKey {
        DocKey { bits }
    }
}

/// THE DIGEST OF A RECORD as the key of a document reads it: its serialization fed to the 128-bit FNV-1a hash (`feed`),
/// no text made. Equal records give equal digests on every run and every build, so a digest may be stamped into a
/// saved file. What the recipe of a node of the rebuild takes a record in by: made as text first, the contours of a
/// sketch of 973 curves were 2.4 MB of text and 50 ms of each full rebuild.
#[must_use]
pub fn record_digest<T: Serialize + ?Sized>(record: &T) -> u128 {
    let mut hasher = KeyHasher::start();
    feed(record, &mut hasher);
    hasher.finish()
}

/// The key a frame of a held gesture is shown under ([`crate::History::gesture_hold`]): no key of its content is
/// taken, so the frame is named by the key of the revision its gesture began on and its own revision number, hashed
/// apart from every key of a content (up to a 128-bit collision). Nothing derived for a frame is ever taken for a
/// revision of the same content: a saved cache is stamped with the key of the head, never with this one.
pub(crate) fn frame_key(began: DocKey, rev: u64) -> DocKey {
    let mut hasher = KeyHasher::start();
    hasher.bytes(b"frame of a held gesture");
    hasher.number(began.bits);
    hasher.number(u128::from(rev));
    DocKey { bits: hasher.finish() }
}

impl Document {
    /// The dirty key of this document: a hash over every authored field, nothing derived, nothing of navigation.
    #[must_use]
    pub fn authored_key(&self) -> DocKey {
        KeyParts::of(self, None).key()
    }
}

/// The key of a document split by store, so a commit recomputes only the stores its edit touched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KeyParts {
    parts: BTreeMap<StoreKind, u128>,
    /// The sums of the stores of every sketch, for the next commit.
    sketches: BTreeMap<Id<SketchRec>, SketchSums>,
    key: DocKey,
}

/// A document whose key parts are known, offered to [`KeyParts::of`] for reuse.
pub(crate) struct Reuse<'a> {
    /// The document the parts were computed for.
    pub(crate) doc: &'a Document,
    /// Its parts.
    pub(crate) parts: &'a KeyParts,
}

impl KeyParts {
    /// Whether the two documents hold the same in every part but the sketches and the properties.
    pub(crate) fn same_but_sketches(&self, other: &KeyParts) -> bool {
        StoreKind::ALL
            .into_iter()
            .filter(|kind| !matches!(kind, StoreKind::Sketches | StoreKind::Meta))
            .all(|kind| self.parts.get(&kind) == other.parts.get(&kind))
    }

    /// The parts of `doc`, taking from `reuse` every part whose store `doc` still shares with it.
    pub(crate) fn of(doc: &Document, reuse: Option<&Reuse<'_>>) -> KeyParts {
        let fields = doc.fields();
        let earlier = reuse.map(|r| Earlier { fields: r.doc.fields(), parts: r.parts });
        let sketches: BTreeMap<Id<SketchRec>, SketchSums> = fields
            .sketches
            .ids()
            .zip(fields.sketches.iter())
            .map(|(id, sketch)| {
                let before = earlier.as_ref().and_then(|e| {
                    Some(Summed { sketch: e.fields.sketches.get(id)?, sums: e.parts.sketches.get(&id)? })
                });
                (id, SketchSums::of(sketch, before))
            })
            .collect();
        let mut parts = BTreeMap::new();
        for kind in StoreKind::ALL {
            let kept = earlier
                .as_ref()
                .filter(|e| same_part(&Compared { now: &fields, before: &e.fields }, kind))
                .and_then(|e| e.parts.parts.get(&kind).copied());
            parts.insert(kind, kept.unwrap_or_else(|| part_key(&fields, kind, &sketches)));
        }
        let mut whole = KeyHasher::start();
        for part in parts.values() {
            whole.number(*part);
        }
        KeyParts { parts, sketches, key: DocKey { bits: whole.finish() } }
    }

    /// The whole key.
    pub(crate) fn key(&self) -> DocKey {
        self.key
    }
}

/// The fields and parts of the document a key is computed after.
struct Earlier<'a> {
    fields: DocFields<'a>,
    parts: &'a KeyParts,
}

/// The key of one part of a document. The destructuring names every field; each is in exactly one part.
fn part_key(fields: &DocFields<'_>, kind: StoreKind, sums: &BTreeMap<Id<SketchRec>, SketchSums>) -> u128 {
    let DocFields {
        meta,
        settings,
        params,
        names,
        sketches,
        timeline,
        planes,
        points,
        axes,
        components,
        connectors,
        joints,
        mates,
        relations,
        comp_patterns,
        external_refs,
        sources,
        free_contours,
        colours,
        body_marks,
        sections,
    } = fields;
    let mut h = KeyHasher::start();
    match kind {
        StoreKind::Meta => feed::<DocMeta>(meta, &mut h),
        StoreKind::Settings => feed::<DocSettings>(settings, &mut h),
        StoreKind::Params => store::<ParamRec>(params, &mut h),
        StoreKind::Names => feed::<Names>(names, &mut h),
        StoreKind::Sketches => {
            for (id, sketch) in sketches.ids().zip(sketches.iter()) {
                match sums.get(&id) {
                    Some(sums) => sums.feed(sketch, &mut h),
                    None => feed(sketch, &mut h),
                }
            }
            h.count(sketches.len());
        }
        StoreKind::Timeline => timeline_key(timeline, &mut h),
        StoreKind::Planes => store::<PlaneRec>(planes, &mut h),
        StoreKind::Points => store::<PointRec>(points, &mut h),
        StoreKind::Axes => store::<AxisRec>(axes, &mut h),
        StoreKind::Components => {
            feed::<Id<ComponentRec>>(&components.root, &mut h);
            store::<ComponentRec>(&components.store, &mut h);
        }
        StoreKind::Connectors => store::<ConnectorRec>(connectors, &mut h),
        StoreKind::Joints => store::<JointRec>(joints, &mut h),
        StoreKind::Mates => store::<MateRec>(mates, &mut h),
        StoreKind::Relations => store::<RelationRec>(relations, &mut h),
        StoreKind::CompPatterns => store::<CompPatternRec>(comp_patterns, &mut h),
        StoreKind::ExternalRefs => store::<ExternalRefRec>(external_refs, &mut h),
        StoreKind::Sources => {
            for source in sources.iter() {
                sources::feed_source(source, &mut h);
            }
            h.count(sources.len());
        }
        StoreKind::FreeContours => store::<FreeContourRec>(free_contours, &mut h),
        StoreKind::Colours => feed::<Colours>(colours, &mut h),
        StoreKind::BodyMarks => feed::<BodyMarks>(body_marks, &mut h),
        StoreKind::Sections => feed::<Sections>(sections, &mut h),
    }
    h.finish()
}

/// The fields of a draft and of the revision it was made from.
struct Compared<'a> {
    now: &'a DocFields<'a>,
    before: &'a DocFields<'a>,
}

/// Whether part `kind` of two documents is the same shared value, so its key part can be reused. The small parts
/// (properties, settings) are always recomputed.
fn same_part(compared: &Compared<'_>, kind: StoreKind) -> bool {
    let Compared { now, before } = compared;
    match kind {
        StoreKind::Meta | StoreKind::Settings => false,
        StoreKind::Params => now.params.shares(before.params),
        StoreKind::Names => Arc::ptr_eq(now.names, before.names),
        StoreKind::Sketches => now.sketches.shares(before.sketches),
        StoreKind::Timeline => {
            now.timeline.nodes.shares(&before.timeline.nodes)
                && Arc::ptr_eq(&now.timeline.order, &before.timeline.order)
                && now.timeline.bars == before.timeline.bars
        }
        StoreKind::Planes => now.planes.shares(before.planes),
        StoreKind::Points => now.points.shares(before.points),
        StoreKind::Axes => now.axes.shares(before.axes),
        StoreKind::Components => {
            now.components.store.shares(&before.components.store) && now.components.root == before.components.root
        }
        StoreKind::Connectors => now.connectors.shares(before.connectors),
        StoreKind::Joints => now.joints.shares(before.joints),
        StoreKind::Mates => now.mates.shares(before.mates),
        StoreKind::Relations => now.relations.shares(before.relations),
        StoreKind::CompPatterns => now.comp_patterns.shares(before.comp_patterns),
        StoreKind::ExternalRefs => now.external_refs.shares(before.external_refs),
        StoreKind::Sources => now.sources.shares(before.sources),
        StoreKind::FreeContours => now.free_contours.shares(before.free_contours),
        StoreKind::Colours => Arc::ptr_eq(now.colours, before.colours),
        StoreKind::BodyMarks => Arc::ptr_eq(now.body_marks, before.body_marks),
        StoreKind::Sections => Arc::ptr_eq(now.sections, before.sections),
    }
}

/// Feeds a store: its records in id order (the id is inside each record), then their count.
fn store<T: Serialize>(store: &Store<T>, h: &mut KeyHasher) {
    for record in store.iter() {
        feed(record, h);
    }
    h.count(store.len());
}

/// Feeds the timeline: the order, the nodes and where the bar of every part stands.
fn timeline_key(timeline: &Timeline, h: &mut KeyHasher) {
    let Timeline { order, nodes, bars } = timeline;
    feed(order.as_slice(), h);
    store(nodes, h);
    feed(bars, h);
}

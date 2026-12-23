//! Who reads whom in the timeline, and the recipe key of every node. The one job owned here is "know what a node's
//! build reads": the reads come from the one list of references of every record ([`qymcad_doc::Record::refs`], walked
//! by [`qymcad_doc::each_record`] as the index of dependents walks it), an item of a sketch read by the node of its
//! sketch, and from the part-body rule of [`Chain`].
//!
//! References are counted by id only ([`NameLinks::IdsOnly`]): every topological name a record holds lies on a body
//! it reads by id (or, for a datum, on the body of its part, which the chain gives), and the recipe of that body
//! carries the node that made the name. Counting names through the derived table as well would add no input and
//! would make a recipe depend on the table of the previous run, so a run from the memo and a run from nothing would
//! key the same node differently.
//!
//! A sketch on a face of another component is the one recipe that reads the memo: the carry between the two
//! components comes from the assembly solve, which runs after the waves, so the pass keys and places such a sketch by
//! the memo's solve, and the scheduler runs a revision once more when its own solve moved that carry.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Serialize;

use qymcad_doc::{
    AxisRec, BuildTurn, CompPatternRec, ComponentRec, DocState, DocView, FeatureKind, Id, Node, NodeReads, NodeState,
    PlaneRec, PointRec, Record, RecordNodes, RefSet, SketchRec, SourceRec, ValueKey, value_keys,
};

use qymcad_kernel_port::GeomQuality;
use qymcad_phrase::Said;

use crate::chain::{Chain, Stand};
use crate::derived::SourceDigest;
use crate::key::{Recipe, digest_of};
use crate::sketch::{ForeignSeat, foreign_seat};
use crate::{BodyKey, Derived, RecipeKey};

/// A node without its name, as its recipe reads it: a rename builds nothing, a body deleted from it builds it again.
#[derive(Serialize)]
struct NodeShape<'a> {
    kind: &'a FeatureKind,
    part: Id<ComponentRec>,
    state: NodeState,
    dropped: &'a [qymcad_doc::BodySlot],
}

/// The reads and recipes of a whole timeline.
#[derive(Debug)]
pub(crate) struct Graph {
    /// The nodes in the turn of building: after what each reads, by the timeline between nodes free at once, nodes
    /// reading round last ([`NodeReads::turn`]).
    pub(crate) order: Vec<Id<Node>>,
    /// The bodies of the timeline.
    pub(crate) chain: Chain,
    /// Every node's reads: the nodes whose result its build reads - by reference ([`NodeReads::of`]) and the bodies it
    /// works on.
    pub(crate) reads: NodeReads,
    /// The bodies each node reads, by name or by the part-body rule.
    pub(crate) bodies: BTreeMap<Id<Node>, Vec<BodyKey>>,
    /// The values each node owns (its own fields, the values of the record it holds).
    pub(crate) values: BTreeMap<Id<Node>, Vec<ValueKey>>,
    /// Every node's recipe key.
    pub(crate) recipes: BTreeMap<Id<Node>, RecipeKey>,
    /// The digest of every embedded file read by a node.
    pub(crate) digests: BTreeMap<Id<SourceRec>, SourceDigest>,
    /// Every node holding a sketch on a face of another component, with where that component stands in the sketch's
    /// own by the placements of the memo's solve: the one carry the recipe keys and the pass places the sketch by.
    pub(crate) seats: BTreeMap<Id<Node>, ForeignSeat>,
}

/// Feeds the record a node holds its place for, without its name.
fn feed_held(recipe: &mut Recipe, view: DocView<'_>, kind: &FeatureKind) {
    match kind {
        FeatureKind::Sketch(id) => match view.sketch(*id) {
            Some(sketch) => feed_sketch(recipe, sketch),
            None => recipe.count(0),
        },
        FeatureKind::Plane(id) => match view.plane(*id) {
            Some(PlaneRec { id: _, name: _, def, turn }) => {
                recipe.record(def);
                recipe.record(turn);
            }
            None => recipe.count(0),
        },
        FeatureKind::Point(id) => match view.point(*id) {
            Some(PointRec { id: _, name: _, def }) => recipe.record(def),
            None => recipe.count(0),
        },
        FeatureKind::Axis(id) => match view.axis(*id) {
            Some(AxisRec { id: _, name: _, def }) => recipe.record(def),
            None => recipe.count(0),
        },
        FeatureKind::CompPattern(id) => match view.comp_pattern(*id) {
            Some(CompPatternRec { id: _, name: _, parent, source, layout, copies, made }) => {
                recipe.record(parent);
                recipe.record(source);
                recipe.record(layout);
                recipe.record(copies);
                recipe.record(made);
            }
            None => recipe.count(0),
        },
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
}

/// Feeds a sketch without its name: its plane, frame, embedded file and every store of items.
fn feed_sketch(recipe: &mut Recipe, sketch: &SketchRec) {
    let SketchRec {
        id: _,
        name: _,
        plane,
        frame,
        source,
        points,
        entities,
        constraints,
        figures,
        patterns,
        texts,
        notes,
        projections,
        offsets,
        contours,
        remembered: _,
    } = sketch;
    recipe.record(plane);
    recipe.record(frame);
    recipe.record(source);
    recipe.record(points);
    recipe.record(entities);
    recipe.record(constraints);
    recipe.record(figures);
    recipe.record(patterns);
    recipe.record(texts);
    recipe.record(notes);
    recipe.record(projections);
    recipe.record(offsets);
    recipe.record(contours);
}

impl Graph {
    /// The graph of the revision `state`; `memo` lends the digests of embedded files it already took.
    pub(crate) fn of(state: &DocState, memo: &Derived, quality: GeomQuality) -> Graph {
        let view = state.view();
        let nodes = RecordNodes::of(view);
        let chain = Chain::of(view);
        let mut reads = NodeReads::of(view, &nodes);
        let mut bodies: BTreeMap<Id<Node>, Vec<BodyKey>> = BTreeMap::new();
        let order = view.timeline().build_order();
        for node in view.timeline().in_order() {
            let mut refs = RefSet::new();
            node.refs(&mut refs);
            let mut read: Vec<BodyKey> = refs.bodies().iter().copied().map(BodyKey::from).collect();
            if let Some(link) = chain.link_of(node.id) {
                read.extend(link.target);
                read.extend(link.other.iter().copied());
            }
            // a pattern of features reads the bodies each feature stands between, not only the nodes; a feature that
            // makes none is refused at the pattern in its own words
            for feature in crate::chain::repeated(&node.kind).iter().filter(|f| chain.repeatable(**f)) {
                let between = chain.feature_bodies(*feature);
                read.extend(between.before);
                read.push(between.after);
            }
            read.sort();
            read.dedup();
            for body in &read {
                reads.add(qymcad_doc::Read { reader: node.id, read: body.node });
            }
            // a piece of a body (`N/k`, k > 0) read is read where it stands now: the piece may have gone into the body
            // of a node that takes `N`'s own body, or the body of that node, further down the chain before the
            // reader - each of them built first ([`crate::pass::Pass::stands_in`]); a taker stands past what it
            // takes, so the walk ends
            let reader_at = order.at(node.id);
            for body in read.iter().filter(|body| body.slot.index > 0) {
                let mut held = BodyKey::own(body.node);
                while let Some(taker) = chain.consumed.get(&held).copied()
                    && order.at(taker) < reader_at
                {
                    reads.add(qymcad_doc::Read { reader: node.id, read: taker });
                    held = BodyKey::own(taker);
                }
            }
            bodies.insert(node.id, read);
        }
        let mut values: BTreeMap<Id<Node>, Vec<ValueKey>> = BTreeMap::new();
        for keyed in value_keys(&view) {
            // the node owning a value: the node of the record the value lives in ([`qymcad_doc::value_record`])
            if let Some(owner) = qymcad_doc::value_record(&keyed.key).and_then(|record| nodes.node_of(record)) {
                values.entry(owner).or_default().push(keyed.key);
            }
        }
        let seats = view
            .timeline()
            .in_order()
            .filter_map(|node| foreign_seat(view, node, memo.assembly()).map(|seat| (node.id, seat)))
            .collect();
        // the nodes reading round come last, each finding an input not built yet
        let BuildTurn { mut turn, round } = reads.turn(view.timeline().order());
        turn.extend(round);
        let order = turn;
        let mut graph =
            Graph { order, chain, reads, bodies, values, recipes: BTreeMap::new(), digests: BTreeMap::new(), seats };
        graph.recipes_of(state, memo, quality);
        graph
    }

    /// The recipe key of every node, in the order of building, each after the keys of what it reads, and the quality
    /// its meshes are laid at: a memo or a saved cache built at another density is built again.
    fn recipes_of(&mut self, state: &DocState, memo: &Derived, quality: GeomQuality) {
        let view = state.view();
        for id in self.order.clone() {
            let Some(node) = view.node(id) else { continue };
            let mut recipe = Recipe::start();
            recipe.record(&NodeShape { kind: &node.kind, part: node.part, state: node.state, dropped: &node.dropped });
            recipe.count(match self.chain.stand(id) {
                Stand::Active => 0,
                Stand::Suppressed => 1,
                Stand::PastBar => 2,
            });
            feed_held(&mut recipe, view, &node.kind);
            if let Some(seat) = self.seats.get(&id) {
                recipe.record(&seat.carry);
                // the references that let the node read another part: one removed, the node is refused unheld
                // (`ForeignFaceUnheld`, `ForeignEdgeUnheld`, `ForeignSketchUnheld`), so it is built again
                recipe.record(&crate::sketch::held_sources(view, seat));
            }
            self.feed_values(&mut recipe, state, id);
            self.feed_reads(&mut recipe, id);
            if let Some(source) = node.kind.source() {
                self.digest(view, memo, source);
                match self.digests.get(&source) {
                    Some(found) => recipe.digested(found.digest),
                    None => recipe.count(0),
                }
            }
            recipe.record(&quality);
            self.recipes.insert(id, recipe.finish());
        }
    }

    /// Feeds `recipe` the values the node `id` owns, each by its key and its number or the fault of its formula.
    fn feed_values(&self, recipe: &mut Recipe, state: &DocState, id: Id<Node>) {
        let owned = self.values.get(&id).cloned().unwrap_or_default();
        recipe.count(owned.len());
        for key in &owned {
            recipe.record(key);
            match state.evaluation.number(key) {
                Ok(number) => recipe.number(number),
                Err(fault) => recipe.record(&fault.phrase()),
            }
        }
    }

    /// Feeds `recipe` what the node `id` reads: the key of each node read that has one already, else its id.
    fn feed_reads(&self, recipe: &mut Recipe, id: Id<Node>) {
        let read: Vec<Id<Node>> = self.reads.of_node(id).collect();
        recipe.count(read.len());
        for input in read {
            match self.recipes.get(&input) {
                Some(key) => recipe.input(*key),
                None => recipe.record(&input),
            }
        }
    }

    /// Takes the digest of an embedded file once: reused from the memo while the bytes are the same shared value.
    fn digest(&mut self, view: DocView<'_>, memo: &Derived, source: Id<SourceRec>) {
        if self.digests.contains_key(&source) {
            return;
        }
        let Some(record) = view.source(source) else { return };
        let digest = match memo.sources().get(&source) {
            Some(kept) if Arc::ptr_eq(&kept.bytes, &record.bytes) => kept.digest,
            Some(_) | None => digest_of(&record.bytes),
        };
        self.digests.insert(source, SourceDigest { bytes: Arc::clone(&record.bytes), digest });
    }

    /// The nodes that need work against `memo`: a recipe that differs, an outcome that does not stand, an exact body
    /// whose shape is neither in the session nor in a blob, and, closing over these, the makers of every body such a
    /// node reads whose shape the kernel does not hold.
    pub(crate) fn work(&self, memo: &Derived) -> BTreeSet<Id<Node>> {
        self.work_with(memo, BlobRule::Rebuild)
    }

    /// The bodies only in a blob that a node needing work reads: what a pass loads from the bundle before it builds,
    /// instead of building their nodes again.
    pub(crate) fn blob_reads(&self, memo: &Derived) -> Vec<BodyKey> {
        let work = self.work_with(memo, BlobRule::Load);
        let mut out: Vec<BodyKey> = work
            .iter()
            .flat_map(|id| self.bodies.get(id).into_iter().flatten())
            .copied()
            .filter(|body| memo.body(*body).is_some_and(|b| b.shape == crate::ShapeHeld::BlobOnly))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The nodes that need work, the makers of a body only in a blob closed over or not as `blobs` says.
    pub(crate) fn work_with(&self, memo: &Derived, blobs: BlobRule) -> BTreeSet<Id<Node>> {
        let mut work: BTreeSet<Id<Node>> = self
            .order
            .iter()
            .copied()
            .filter(|id| match (memo.node(*id), self.recipes.get(id)) {
                (Some(done), Some(recipe)) => {
                    done.recipe != *recipe
                        || done.outcome.stands() == crate::derived::Stands::Redo
                        || done.outputs.iter().any(|b| shape_lost(memo, *b))
                }
                (None, _) | (Some(_), None) => true,
            })
            .collect();
        loop {
            let mut more = Vec::new();
            for id in &work {
                for body in self.bodies.get(id).into_iter().flatten() {
                    let held = memo.body(*body).is_none_or(|b| match (b.shape, blobs) {
                        (crate::ShapeHeld::InKernel, _) | (crate::ShapeHeld::BlobOnly, BlobRule::Load) => true,
                        (crate::ShapeHeld::BlobOnly, BlobRule::Rebuild) | (crate::ShapeHeld::None, _) => false,
                    });
                    if !held && !work.contains(&body.node) && self.recipes.contains_key(&body.node) {
                        more.push(body.node);
                    }
                }
            }
            if more.is_empty() {
                return work;
            }
            work.extend(more);
        }
    }

    /// The nodes of `work` in waves: every node in a wave after every node of `work` it reads, in the order of
    /// building inside each wave.
    pub(crate) fn waves(&self, work: &BTreeSet<Id<Node>>) -> Vec<Vec<Id<Node>>> {
        let mut level: BTreeMap<Id<Node>, usize> = BTreeMap::new();
        let mut waves: Vec<Vec<Id<Node>>> = Vec::new();
        for id in self.order.iter().filter(|id| work.contains(id)) {
            let after = self.reads.of_node(*id).filter_map(|input| level.get(&input).map(|l| l + 1)).max().unwrap_or(0);
            level.insert(*id, after);
            if waves.len() <= after {
                waves.resize_with(after + 1, Vec::new);
            }
            if let Some(wave) = waves.get_mut(after) {
                wave.push(*id);
            }
        }
        waves
    }
}

/// What the work does with a body read only in a blob.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlobRule {
    /// Its node is built again: the pass has no blob to load it from.
    Rebuild,
    /// It is loaded from its blob before the pass builds.
    Load,
}

/// Whether an exact body of `memo` has its shape nowhere: lost with a thread, or its blob would not load. A body of a
/// mesh has no exact shape by nature, and a body only in a blob is loaded when it is wanted, not rebuilt.
fn shape_lost(memo: &Derived, body: BodyKey) -> bool {
    memo.body(body).is_some_and(|b| b.shape == crate::ShapeHeld::None && b.sheet != crate::Sheetness::Mesh)
}

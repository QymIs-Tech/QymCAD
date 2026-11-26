//! THE PASS: the derived data of one revision from the revision, the previous derived data and the document's kernel
//! session. The one job owned here is "derive a revision"; the scheduler, the trial of a tool, a headless check and a
//! test all call this one function, and a runner decides only the thread.
//!
//! The stages, in order: the graph and the plan (what needs work against the memo); the waves of the plan, each
//! sketch and datum placed and each body built, failed or left unbuilt with its cause; the consumed rule and the body
//! each part leaves; the bodies of nodes gone or past the bar dropped from the session; the connectors placed and the
//! assembly solved, the revision marked to run once more when the solve moved a component a sketch on a face of
//! another component was placed by; the report. The pass never sees a writable document: what it derives is installed beside the
//! revision, never merged into it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use qymcad_doc::{AnyId, ComponentRec, DocState, Id, SketchRec, SourceItem, SourceRec};
use qymcad_jobs::{Advance, Progress};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey as KernelKey, ExactFormat, KernelSession, Stop};
use qymcad_mesh::Mesh;
use qymcad_threads::ThreadBudget;

use crate::anchors::{AnchorCtx, OnBodies, place_anchors};
use crate::assembly::{LaidOn, solve_assembly};
use crate::derived::{DerivedParts, Settle, ShapesNow};
use crate::graph::Graph;
use crate::imports::ImportReads;
use crate::pass::Pass;
use crate::plan::plan_of;
use crate::sketch::foreign_seat;
use crate::{BodyKey, Derived, Kept, KeptVerdicts, NodeDerived, NodeNote, NodeOutcome, RebuildEnd, RebuildRefusal};

/// THE FILES A DOCUMENT EMBEDS, read by the program's readers: the pieces of its mesh files and the exact format of
/// its model files. The rebuild reads no file format itself; the session hands it this door.
pub trait EmbeddedFiles: Sync {
    /// The piece `piece` of the embedded file `source`, as the reader gave it; `None` when the file cannot be read or
    /// holds no such piece.
    fn piece(&self, source: &SourceRec, piece: SourceItem) -> Option<Mesh>;

    /// The exact format the kernel reads the embedded file `source` in; `None` for a file of no exact format.
    fn exact_format(&self, source: &SourceRec) -> Option<ExactFormat>;
}

/// What a pass listens to and reports to, and what it runs on.
#[derive(Clone, Copy)]
pub struct RebuildWatch<'a> {
    /// Asked between the waves and inside the kernel's long operations.
    pub stop: &'a dyn Stop,
    /// Told after every wave how many nodes of the plan are done.
    pub progress: &'a dyn Progress,
    /// THE thread budget the waves map their parcels through.
    pub threads: &'a ThreadBudget,
    /// The files the document embeds.
    pub files: &'a dyn EmbeddedFiles,
    /// The reads of the document's embedded exact files kept from the passes before.
    pub imports: &'a ImportReads,
    /// The bodies a file kept, loaded into the session and not yet derived: their nodes take them as landed, the
    /// operation that made them not run again ([`crate::Rebuilder::take_from_file`]).
    pub from_file: &'a BTreeSet<BodyKey>,
    /// The verdicts the same file kept of its nodes: a node built as asked by the run that takes the file's bodies says
    /// the warning the file kept for it, and a node the released program refused stands refused on the body kept.
    pub kept: &'a KeptVerdicts,
}

/// THE DERIVED DATA of the revision `state`, reusing every node of `memo` whose recipe key still matches, building the
/// rest on `kernel`. Pure in what it returns: the same revision, memo and kernel state give the same derived data on
/// one thread or many; only [`crate::RebuildReport::spent`] differs.
#[must_use]
pub fn derive(state: &DocState, memo: &Derived, kernel: &mut dyn KernelSession, watch: &RebuildWatch<'_>) -> Derived {
    derive_from(state, memo, kernel, watch, &Given { blobs: &BTreeMap::new(), hold: None })
}

/// What a run is given besides the revision: the shapes the bundle holds, and the sketch open, whose change builds
/// only the nodes it stands on.
pub(crate) struct Given<'a> {
    /// The shapes the bundle holds.
    pub(crate) blobs: &'a BTreeMap<KernelKey, BodyBlob>,
    /// The sketch open for editing, when one is.
    pub(crate) hold: Option<Id<SketchRec>>,
}

/// The pass with the shapes the bundle holds: a body only in a blob that a node of the work reads is loaded from its
/// blob, not built again by its own node. A blob that does not load leaves its body without a shape, and its node is
/// built again in the same pass.
pub(crate) fn derive_from(
    state: &DocState,
    memo: &Derived,
    kernel: &mut dyn KernelSession,
    watch: &RebuildWatch<'_>,
    given: &Given<'_>,
) -> Derived {
    let blobs = given.blobs;
    let started = Instant::now();
    let graph = Graph::of(state, memo, kernel.quality());
    let wanted = if blobs.is_empty() { Vec::new() } else { graph.blob_reads(memo) };
    let loaded;
    let memo = if wanted.is_empty() {
        memo
    } else {
        loaded = memo.with_shapes(&load_blobs(kernel, &wanted, blobs));
        &loaded
    };
    let plan = plan_of(&graph, memo, state.view());
    let work: BTreeSet<_> = plan.nodes.iter().copied().collect();
    // a sketch open builds only what it stands on; the rest of the work waits for it to close at its memo
    let reach = given.hold.map(|sketch| reach_of(&graph, state, sketch));
    let mut held = Held::Nothing;
    let mut pass = Pass::start(state, memo, &graph, &work, watch.threads);
    let total = qymcad_value::count32(plan.nodes.len());
    let mut done = 0_u32;
    let mut stopped = false;
    for wave in &plan.waves {
        if watch.stop.asked() {
            stopped = true;
        }
        if stopped {
            for id in &wave.nodes {
                pass.stop(*id);
            }
            continue;
        }
        let built: Vec<_> = match &reach {
            Some(reach) => {
                for id in wave.nodes.iter().filter(|id| !reach.contains(id)) {
                    pass.stop(*id);
                    held = Held::Some;
                }
                wave.nodes.iter().copied().filter(|id| reach.contains(id)).collect()
            }
            None => wave.nodes.clone(),
        };
        pass.wave(&built, kernel, watch);
        // a stop asked while the wave ran: the kernel left its nodes as they were ([`Pass::stop`])
        stopped = stopped || watch.stop.asked();
        done = done.saturating_add(qymcad_value::count32(wave.nodes.len()));
        watch.progress.advanced(Advance { done, total });
    }
    finish(pass, kernel, watch, Ended { stopped, started, held })
}

/// The nodes a sketch open stands on: the node that holds it and every node its build reads, through the reads.
fn reach_of(graph: &Graph, state: &DocState, sketch: Id<SketchRec>) -> BTreeSet<Id<qymcad_doc::Node>> {
    let view = state.view();
    let holder = qymcad_doc::node_holding(view, AnyId::Sketch(sketch));
    let mut reach = BTreeSet::new();
    let mut next: Vec<_> = holder.map(|node| node.id).into_iter().collect();
    while let Some(node) = next.pop() {
        if reach.insert(node) {
            next.extend(graph.reads.get(&node).into_iter().flatten().copied());
        }
    }
    reach
}

/// The assembly a run leaves and whether the derived data agrees with itself.
struct Solved {
    assembly: crate::AssemblyDerived,
    settle: Settle,
}

/// Whether a run held nodes for a sketch open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// None held.
    Nothing,
    /// Some held.
    Some,
}

/// Loads the blob of every body of `wanted` into the session, each on its own so one damaged blob does not keep the
/// others out; a body with no blob, or whose blob does not load, holds no shape.
fn load_blobs(kernel: &mut dyn KernelSession, wanted: &[BodyKey], blobs: &BTreeMap<KernelKey, BodyBlob>) -> ShapesNow {
    let mut shapes = ShapesNow::default();
    for body in wanted {
        let blob = body.kernel().ok().and_then(|key| blobs.get(&key));
        let held = blob.is_some_and(|blob| kernel.load_bodies(&BodyBlobs { blobs: vec![blob.clone()] }).is_ok());
        if held {
            shapes.held.push(*body);
        } else {
            shapes.lost.push(*body);
        }
    }
    shapes
}

/// How a run ended.
#[derive(Clone, Copy)]
struct Ended {
    stopped: bool,
    started: Instant,
    held: Held,
}

/// Every body of the pass told the node that consumed it, where that node stands with a body of its own.
fn mark_consumed(pass: &mut Pass<'_>) {
    let consumed = &pass.graph.chain.consumed;
    for (key, body) in &mut pass.bodies {
        body.consumed_by = None;
        if let Some(consumer) = consumed.get(key) {
            let stands = pass.nodes.get(consumer).is_some_and(|n| n.outputs.contains(&BodyKey::own(*consumer)));
            if stands {
                body.consumed_by = Some(*consumer);
            }
        }
    }
}

/// The assembly solved on the bodies of the pass, and whether a seat moved; with the nodes held the solve waits - it
/// is the heavy part of a large assembly - and the assembly last solved stands.
fn solved(pass: &Pass<'_>, watch: &RebuildWatch<'_>, held: Held) -> Solved {
    if held == Held::Some {
        return Solved { assembly: pass.memo.assembly().clone(), settle: Settle::Held };
    }
    let view = pass.view();
    let anchors = place_anchors(&AnchorCtx {
        on: OnBodies { view, bodies: &pass.bodies, names: &pass.names, solved: pass.memo.assembly() },
        evaluation: &pass.state.evaluation,
    });
    let laid = LaidOn { datums: &pass.datums, bodies: &pass.bodies, names: &pass.names };
    let assembly = solve_assembly(view, &pass.state.evaluation, anchors, &laid, watch.threads);
    let moved = pass.graph.seats.iter().any(|(id, seat)| {
        let now = view.node(*id).and_then(|node| foreign_seat(view, node, &assembly));
        now.is_none_or(|now| !seat.same_seat(&now))
    });
    Solved { assembly, settle: if moved { Settle::Again } else { Settle::Settled } }
}

/// The verdicts a file kept said on the nodes built: its warning on a node built with none of its own; a node the
/// released program refused took its body from the file, as the next rebuild keeps it as its last good build, and
/// stands refused on it, as this build's rebuild leaves it.
fn say_kept(nodes: &mut BTreeMap<Id<qymcad_doc::Node>, NodeDerived>, kept: &KeptVerdicts) {
    for (node, note) in &kept.notes {
        if let Some(derived) = nodes.get_mut(node)
            && matches!(derived.outcome, NodeOutcome::Built)
            && derived.notes.is_empty()
        {
            derived.notes.push(NodeNote::Kept(*note));
        }
    }
    for node in &kept.refused {
        if let Some(derived) = nodes.get_mut(node)
            && matches!(derived.outcome, NodeOutcome::Built)
        {
            let refusal = RebuildRefusal::ReleasedRefused.of_node(*node);
            derived.outcome = NodeOutcome::Failed { refusal, kept: Kept::LastGood };
        }
    }
}

/// The stages after the waves: consumed bodies, the body each part leaves, the session cleaned, the assembly solved,
/// the report.
fn finish(mut pass: Pass<'_>, kernel: &mut dyn KernelSession, watch: &RebuildWatch<'_>, ended: Ended) -> Derived {
    mark_consumed(&mut pass);
    let position: BTreeMap<Id<qymcad_doc::Node>, usize> =
        pass.graph.order.iter().enumerate().map(|(at, id)| (*id, at)).collect();
    let mut part_bodies: BTreeMap<Id<ComponentRec>, BodyKey> = BTreeMap::new();
    for (key, body) in pass.bodies.iter().filter(|(_, b)| b.consumed_by.is_none()) {
        let later = part_bodies.get(&body.owner).is_none_or(|held| {
            let at = |k: &BodyKey| position.get(&k.node).copied().unwrap_or(0);
            at(key) > at(held) || (at(key) == at(held) && key.slot < held.slot)
        });
        if later {
            part_bodies.insert(body.owner, *key);
        }
    }
    for key in pass.memo.bodies().keys().filter(|k| !pass.bodies.contains_key(k)) {
        if let Ok(gone) = key.kernel() {
            kernel.drop_body(gone);
        }
    }
    let Solved { assembly, settle } = solved(&pass, watch, ended.held);
    say_kept(&mut pass.nodes, watch.kept);
    let mut report = pass.report;
    report.ended = if ended.stopped { RebuildEnd::Stopped } else { RebuildEnd::Done };
    report.spent = ended.started.elapsed();
    Derived::from_parts(DerivedParts {
        rev: pass.memo.rev().next(),
        for_doc: Some(pass.state.rev),
        for_key: Some(pass.state.key),
        nodes: pass.nodes,
        bodies: pass.bodies,
        sketches: pass.sketches,
        datums: pass.datums,
        part_bodies,
        assembly,
        names: pass.names,
        sources: pass.graph.digests.clone(),
        report,
        settle,
        witnesses: Arc::new(pass.memo.witnesses().with(pass.witnessed.into_inner())),
        meshed_at: kernel.quality(),
    })
}

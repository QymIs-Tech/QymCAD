//! One wave of a rebuild run on the threads of the one budget: the nodes of the wave read nothing of each other, so the
//! document's session is split into parcels holding the bodies each node reads, every parcel runs its nodes on a
//! thread of [`ThreadBudget::map`], and the parcels are joined back. The one job owned here is "run independent nodes
//! side by side"; the answer of every node depends only on the node, so the wave gives the same bodies on one thread
//! and on many.
//!
//! A parcel whose thread unwinds loses the bodies it held: its nodes come back failed with
//! [`RebuildRefusal::ParcelLost`] and the bodies it held are reported lost, so the next run builds them again instead
//! of reading shapes the session no longer has.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{Id, Node};
use qymcad_kernel_port::{BodyKey as KernelKey, KernelSession, Parcel, ParcelAsk, ParcelPlan, Stop, Work};
use qymcad_math::work::{WorkKind, did};
use qymcad_threads::ThreadBudget;

use crate::RebuildRefusal;
use crate::build::{NodeBuilt, NodeJob, build};

/// What a wave gave: every node's build, how many parcels it ran side by side (none on the document's session alone),
/// and the bodies lost with a thread.
pub(crate) struct WaveDone {
    pub(crate) built: Vec<NodeBuilt>,
    pub(crate) parcels: Option<u32>,
    pub(crate) lost: BTreeSet<KernelKey>,
    pub(crate) lost_nodes: BTreeSet<Id<Node>>,
}

/// The nodes one parcel runs.
struct ParcelWork {
    parcel: Parcel,
    jobs: Vec<NodeJob>,
}

/// What one parcel gave back.
struct ParcelDone {
    parcel: Parcel,
    built: Vec<NodeBuilt>,
}

/// The jobs of one parcel, kept beside it so a parcel lost with its thread can report them.
struct Assigned {
    held: Vec<KernelKey>,
    jobs: Vec<NodeJob>,
}

/// How much a job weighs beside the others of its wave: the bytes of the body it brings in from a file. The other jobs
/// tell nothing of what they cost before they run.
fn weight(job: &NodeJob) -> usize {
    if let Work::LandImport(ask) = &job.op.work { ask.shape.bytes().len() } else { 0 }
}

/// The least a body brought in weighs to be made alone, bytes: a lighter one is made in well under a second on one
/// thread, and a few such side by side end sooner than one after another.
const HEAVY_BODY: usize = 4 << 20;

/// The most bodies made alone may be of a wave: a body heavier than one part in so many of the whole. The kernel's pool
/// works on some steps of a body and the rest of it runs on one thread, every other thread idle, so a body is made
/// alone only where the others end long before it. Of an engine of 255 bodies on 20 threads the four heavier than one
/// part in 20, the heaviest one part in 5, took 2.9-4.5 s alone and the whole wave 9.8-15.2 s; beside the others the
/// wave took 8.0-9.3 s, and none of the four was the last to end.
const ALONE_MOST: usize = 3;

/// THE JOBS OF A WAVE PARTED INTO those heavier than [`HEAVY_BODY`] and than one part in [`ALONE_MOST`] of the whole,
/// which run one after another with the kernel's pool working on the faces of each, and the rest, the heaviest first:
/// each on one thread, a body most of the file is of was still being made long after every other thread had nothing
/// left to do. On few threads the bound is a thread's fair share.
fn parted_by_weight(jobs: Vec<NodeJob>, threads: usize) -> Parted {
    let whole: usize = jobs.iter().map(weight).sum();
    let parts = threads.min(ALONE_MOST);
    let mut heavy = Vec::new();
    let mut rest = Vec::new();
    for job in jobs {
        let own = weight(&job);
        let alone = own >= HEAVY_BODY && own.saturating_mul(parts) > whole;
        if alone { &mut heavy } else { &mut rest }.push(job);
    }
    rest.sort_by_key(|job| std::cmp::Reverse(weight(job)));
    Parted { heavy, rest }
}

/// The jobs of a wave parted by [`parted_by_weight`].
struct Parted {
    heavy: Vec<NodeJob>,
    rest: Vec<NodeJob>,
}

/// Runs the jobs of one wave, their answers in the order of the jobs: the heavy ones ([`parted_by_weight`]) alone
/// on the document's session, the rest side by side ([`side_by_side`]).
pub(crate) fn run_wave(
    kernel: &mut dyn KernelSession,
    jobs: Vec<NodeJob>,
    threads: &ThreadBudget,
    stop: &dyn Stop,
) -> WaveDone {
    let order: BTreeMap<Id<Node>, usize> = jobs.iter().enumerate().map(|(place, job)| (job.node, place)).collect();
    let Parted { heavy, rest } = parted_by_weight(jobs, threads.threads().get());
    let mut built: Vec<NodeBuilt> = heavy.iter().map(|job| build(kernel, job, stop)).collect();
    let mut done = side_by_side(kernel, rest, threads, stop);
    built.append(&mut done.built);
    built.sort_by_key(|b| order.get(&b.node).copied());
    WaveDone { built, ..done }
}

/// The place of the parcel holding every body `job` reads; `None` where no one parcel holds them all. A body stands in
/// one parcel, so the first body read tells it and the rest are held against it.
fn parcel_of(job: &NodeJob, at: &BTreeMap<KernelKey, usize>) -> Option<usize> {
    did(WorkKind::BodySought, job.reads.len());
    let mut places = job.reads.iter().map(|body| at.get(body).copied());
    let first = places.next()??;
    places.all(|place| place == Some(first)).then_some(first)
}

/// Runs jobs that read nothing of each other side by side. A wave of one node, and every wave on a budget of one
/// thread, runs on the document's session itself: split into parcels its nodes would only run one after another on
/// copies of the bodies they read.
fn side_by_side(
    kernel: &mut dyn KernelSession,
    jobs: Vec<NodeJob>,
    threads: &ThreadBudget,
    stop: &dyn Stop,
) -> WaveDone {
    if jobs.len() < 2 || threads.threads().get() < 2 {
        let built = jobs.iter().map(|job| build(kernel, job, stop)).collect();
        return WaveDone { built, parcels: None, lost: BTreeSet::new(), lost_nodes: BTreeSet::new() };
    }
    let plan = ParcelPlan { parcels: jobs.iter().map(|j| ParcelAsk { bodies: j.reads.clone() }).collect() };
    let parcels = kernel.split(&plan);
    if parcels.is_empty() {
        let built = jobs.iter().map(|job| build(kernel, job, stop)).collect();
        return WaveDone { built, parcels: None, lost: BTreeSet::new(), lost_nodes: BTreeSet::new() };
    }
    let parcels_run = u32::try_from(parcels.len()).unwrap_or(u32::MAX);
    let mut assigned: Vec<Assigned> =
        parcels.iter().map(|p| Assigned { held: p.bodies().to_vec(), jobs: Vec::new() }).collect();
    let mut at: BTreeMap<KernelKey, usize> = BTreeMap::new();
    for (place, parcel) in assigned.iter().enumerate() {
        at.extend(parcel.held.iter().map(|body| (*body, place)));
    }
    let mut on_main: Vec<NodeJob> = Vec::new();
    let mut empty_turn = 0_usize;
    for job in jobs {
        let home = if job.reads.is_empty() {
            let place = empty_turn % assigned.len();
            empty_turn += 1;
            Some(place)
        } else {
            parcel_of(&job, &at)
        };
        match home.and_then(|place| assigned.get_mut(place)) {
            Some(slot) => slot.jobs.push(job),
            None => on_main.push(job),
        }
    }
    let items: Vec<ParcelWork> = parcels
        .into_iter()
        .zip(assigned.iter())
        .map(|(parcel, a)| ParcelWork { parcel, jobs: a.jobs.clone() })
        .collect();
    let answers = threads.map(items, |mut item: ParcelWork| {
        let built = item.jobs.iter().map(|job| build(item.parcel.session(), job, stop)).collect();
        ParcelDone { parcel: item.parcel, built }
    });
    let mut back = Vec::new();
    let mut built = Vec::new();
    let mut lost = BTreeSet::new();
    let mut lost_nodes = BTreeSet::new();
    for (answer, a) in answers.into_iter().zip(assigned) {
        if let Ok(done) = answer {
            back.push(done.parcel);
            built.extend(done.built);
        } else {
            lost.extend(a.held);
            lost_nodes.extend(a.jobs.iter().map(|job| job.node));
            built
                .extend(a.jobs.iter().map(|job| NodeBuilt::refused(job, RebuildRefusal::ParcelLost.of_node(job.node))));
        }
    }
    kernel.join(back);
    built.extend(on_main.iter().map(|job| build(kernel, job, stop)));
    WaveDone { built, parcels: Some(parcels_run), lost, lost_nodes }
}

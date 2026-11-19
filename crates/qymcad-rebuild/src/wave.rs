//! One wave of a rebuild run on the threads of the one budget: the nodes of the wave read nothing of each other, so the
//! document's session is split into parcels holding the bodies each node reads, every parcel runs its nodes on a
//! thread of [`ThreadBudget::map`], and the parcels are joined back. The one job owned here is "run independent nodes
//! side by side"; the answer of every node depends only on the node, so the wave gives the same bodies on one thread
//! and on many.
//!
//! A parcel whose thread unwinds loses the bodies it held: its nodes come back failed with
//! [`RebuildRefusal::ParcelLost`] and the bodies it held are reported lost, so the next run builds them again instead
//! of reading shapes the session no longer has.

use qymcad_doc::{Id, Node};
use qymcad_kernel_port::{BodyKey as KernelKey, KernelSession, Parcel, ParcelAsk, ParcelPlan, Stop};
use qymcad_threads::ThreadBudget;

use crate::RebuildRefusal;
use crate::build::{NodeBuilt, NodeJob, build};

/// What a wave gave: every node's build, how many parcels it ran side by side (none on the document's session alone),
/// and the bodies lost with a thread.
pub(crate) struct WaveDone {
    pub(crate) built: Vec<NodeBuilt>,
    pub(crate) parcels: Option<u32>,
    pub(crate) lost: Vec<KernelKey>,
    pub(crate) lost_nodes: Vec<Id<Node>>,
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

/// Runs the jobs of one wave. A wave of one node, and every wave on a budget of one thread, runs on the document's
/// session itself: split into parcels its nodes would only run one after another on copies of the bodies they read.
pub(crate) fn run_wave(
    kernel: &mut dyn KernelSession,
    jobs: Vec<NodeJob>,
    threads: &ThreadBudget,
    stop: &dyn Stop,
) -> WaveDone {
    if jobs.len() < 2 || threads.threads().get() < 2 {
        let built = jobs.iter().map(|job| build(kernel, job, stop)).collect();
        return WaveDone { built, parcels: None, lost: Vec::new(), lost_nodes: Vec::new() };
    }
    let plan = ParcelPlan { parcels: jobs.iter().map(|j| ParcelAsk { bodies: j.reads.clone() }).collect() };
    let parcels = kernel.split(&plan);
    if parcels.is_empty() {
        let built = jobs.iter().map(|job| build(kernel, job, stop)).collect();
        return WaveDone { built, parcels: None, lost: Vec::new(), lost_nodes: Vec::new() };
    }
    let side_by_side = u32::try_from(parcels.len()).unwrap_or(u32::MAX);
    let mut assigned: Vec<Assigned> =
        parcels.iter().map(|p| Assigned { held: p.bodies().to_vec(), jobs: Vec::new() }).collect();
    let mut on_main: Vec<NodeJob> = Vec::new();
    let mut empty_turn = 0_usize;
    for job in jobs {
        let home = if job.reads.is_empty() {
            let at = empty_turn % assigned.len();
            empty_turn += 1;
            Some(at)
        } else {
            assigned.iter().position(|a| job.reads.iter().all(|r| a.held.contains(r)))
        };
        match home.and_then(|at| assigned.get_mut(at)) {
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
    let mut lost = Vec::new();
    let mut lost_nodes = Vec::new();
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
    WaveDone { built, parcels: Some(side_by_side), lost, lost_nodes }
}

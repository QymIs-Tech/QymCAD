//! EVERY EXAMPLE OPENS SETTLED AND CLEAN: each example the released program shipped opens through the files door, its
//! first rebuild changes nothing authored, a rebuild of everything after it moves no point of any sketch and gives
//! every body and every node its state again, and a second gives every body its names again; the document is clean all
//! along; every part of it holds the bodies of one node. Every released file opens rebuilt, an undo gives its names
//! back, and each body it kept stands as kept or is said rebuilt otherwise at its node.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use qymcad_doc::{ComponentRec, Id, Node, NodeState};
use qymcad_ops::{OpRequest, TimelineOp};
use qymcad_rebuild::Sheetness;

use qymcad_session::{Dirty, FileOutcome, FileRequest};

use crate::bench::Bench;

/// Every point of every sketch of the head, in the order of the sketches and their points.
fn sketch_points(bench: &Bench) -> Vec<qymcad_math::Point2> {
    let read = bench.session.read();
    read.doc().sketches().iter().flat_map(|sketch| sketch.points.iter().map(|p| p.at)).collect()
}

/// The parts of the head whose standing solids come from more than one node, with those nodes: a part is one body,
/// and the pieces of a split or of a cut right through are the bodies of the one node that made them. Sheets stand
/// beside the solid of a part (a face copied, a patch) and are not counted.
fn parts_of_many_bodies(bench: &Bench) -> BTreeMap<Id<ComponentRec>, BTreeSet<Id<Node>>> {
    let read = bench.session.read();
    let mut makers: BTreeMap<Id<ComponentRec>, BTreeSet<Id<Node>>> = BTreeMap::new();
    let standing = |body: &qymcad_rebuild::BodyDerived| body.consumed_by.is_none() && body.sheet == Sheetness::Solid;
    for (key, body) in read.derived().bodies().iter().filter(|(_, body)| standing(body)) {
        let _new = makers.entry(body.owner).or_default().insert(key.node);
    }
    makers.retain(|_, nodes| nodes.len() > 1);
    makers
}

/// EVERY EXAMPLE OPENS, SETTLED AND CLEAN: each opens, its first rebuild lands with the document clean and nothing to
/// undo, and a rebuild of everything after it - every sketch solved again - leaves the authored key and every point
/// of every sketch as they were (a solve run twice moves nothing); every part stands as one body. Failures of every
/// example are gathered.
#[test]
fn every_example_opens_settled_and_clean() {
    let all = crate::cache::examples();
    assert!(!all.is_empty(), "no example found");
    let mut faults = Vec::new();
    for example in all {
        let label = example.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("ported-example-{label}"));
        let copy = bench.folder().join(format!("{label}.qcad"));
        fs::copy(&example, &copy).expect("a copy of the example");
        if !matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)) {
            faults.push(format!("{label}: the open did not start"));
            continue;
        }
        bench.settle();
        if bench.session.read().file().path.is_none() {
            faults.push(format!("{label}: does not open: {:?}", bench.said()));
            continue;
        }
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("{label}: dirty after its first rebuild"));
        }
        if !bench.session.read().names().undo.is_empty() {
            faults.push(format!("{label}: steps to undo after the opening"));
        }
        let many = parts_of_many_bodies(&bench);
        if !many.is_empty() {
            faults.push(format!("{label}: parts standing as bodies of several nodes: {many:?}"));
        }
        let key = bench.session.read().head().key;
        let points = sketch_points(&bench);
        let opened = bench.shot();
        bench.built_anew();
        if bench.session.read().head().key != key {
            faults.push(format!("{label}: a rebuild of everything changed the document"));
        }
        // built again from nothing, every body stands and every node in the same state as opened
        let built = bench.shot();
        faults.extend(opened.standing_differences(&built).into_iter().map(|d| format!("{label}: rebuilt: {d}")));
        // and built once more, every body under the same names
        bench.built_anew();
        faults.extend(built.differences(&bench.shot()).into_iter().map(|d| format!("{label}: rebuilt again: {d}")));
        let moved = sketch_points(&bench).iter().zip(&points).map(|(now, was)| now.distance(*was)).fold(0.0, f64::max);
        if moved > 1e-9 {
            faults.push(format!("{label}: a sketch solved again moved a point by {moved:.6} mm"));
        }
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("{label}: dirty after a rebuild of everything"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The shot of `example` opened in a fresh bench computing on `threads` workers; `None` when it does not open.
fn opened_on(example: &std::path::Path, threads: qymcad_threads::ThreadCount) -> Option<crate::bench::shot::Shot> {
    let label = example.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut bench = Bench::on(&format!("ported-example-threads-{label}"), threads);
    let copy = bench.folder().join(format!("{label}.qcad"));
    fs::copy(example, &copy).expect("a copy of the example");
    if !matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)) {
        return None;
    }
    bench.settle();
    bench.session.read().file().path.is_some().then(|| bench.shot())
}

/// EVERY EXAMPLE BUILDS ON ONE WORKER AS ON FOUR: the bodies, their names and the states of the nodes of every
/// example opened on one worker are those of it opened on four.
#[test]
fn every_example_builds_on_one_worker_as_on_four() {
    let all = crate::cache::examples();
    assert!(!all.is_empty(), "no example found");
    let mut faults = Vec::new();
    for example in all {
        let label = example.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let one = opened_on(&example, qymcad_threads::ThreadCount::ONE);
        let four = opened_on(&example, qymcad_threads::ThreadCount::new(4));
        match (one, four) {
            (Some(one), Some(four)) => {
                faults.extend(one.differences(&four).into_iter().map(|d| format!("{label}: one against four: {d}")));
            }
            (one, four) => faults.push(format!("{label}: opened on one {}, on four {}", one.is_some(), four.is_some())),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// EVERY RELEASED FILE REBUILT TWICE IN A ROW GIVES THE SAME NAMES: each file the released program shipped and each
/// private sample of this tree opened, then rebuilt whole twice; the first rebuild stands as the opening stood - every
/// body and every node's outcome, its references found again - and the second gives the shot of the first: every body,
/// face, edge and name. The opening shows the bodies the released kernel kept, in its names.
#[test]
fn every_released_file_rebuilt_twice_in_a_row_gives_the_same_names() {
    let mut faults = Vec::new();
    for file in crate::opened::released_files() {
        let label = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("twice-{label}"));
        let copy = bench.folder().join(format!("{label}.qcad"));
        fs::copy(&file, &copy).expect("a copy of the file");
        if !matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)) {
            faults.push(format!("{label}: the open did not start"));
            continue;
        }
        bench.settle();
        let opened = bench.shot();
        bench.built_anew();
        let first = bench.shot();
        faults.extend(opened.standing_differences(&first).into_iter().map(|d| format!("{label}, rebuild 1: {d}")));
        bench.built_anew();
        faults.extend(first.differences(&bench.shot()).into_iter().map(|d| format!("{label}, rebuild 2: {d}")));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// EVERY RELEASED FILE OPENS REBUILT, AND AN UNDO GIVES ITS NAMES BACK: each file the released program shipped and each
/// private sample opened; its first node switched off and the step undone - every body, face, edge and name, and every
/// node's outcome, stand as the opening left them.
#[test]
fn every_released_file_opens_rebuilt_and_an_undo_gives_its_names_back() {
    let mut faults = Vec::new();
    for file in crate::opened::released_files() {
        let label = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("undo-names-{label}"));
        let copy = bench.folder().join(format!("{label}.qcad"));
        fs::copy(&file, &copy).expect("a copy of the file");
        if !matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)) {
            faults.push(format!("{label}: the open did not start"));
            continue;
        }
        bench.settle();
        let opened = bench.shot();
        let first =
            bench.session.read().doc().timeline().in_order().find(|n| n.state == NodeState::Active).map(|n| n.id);
        let Some(first) = first else {
            faults.push(format!("{label}: no node to switch off"));
            continue;
        };
        let off = qymcad_ops::NodeStateChange { node: first, state: NodeState::Suppressed };
        let _off = bench.run(&OpRequest::Timeline(TimelineOp::SetState(off)));
        bench.settle();
        bench.undo_steps(1);
        bench.settle();
        faults.extend(opened.differences(&bench.shot()).into_iter().map(|d| format!("{label}, undone: {d}")));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A RELEASED BODY THAT REBUILDS OTHERWISE IS SAID AT ITS NODE, over every file the released program shipped and every
/// private sample: each body the file kept stands as it was kept (its volume within
/// [`qymcad_math::tol::REBUILT_WITHIN`]) or its node says it is rebuilt otherwise at its slot - never both, never
/// neither.
#[test]
fn a_released_body_that_rebuilds_otherwise_is_said_at_its_node() {
    let mut faults = Vec::new();
    for file in crate::opened::released_files() {
        let label = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("otherwise-{label}"));
        let copy = bench.folder().join(format!("{label}.qcad"));
        fs::copy(&file, &copy).expect("a copy of the file");
        let kept = crate::taken::kept_volumes(&fs::read(&copy).expect("the copy"));
        if !matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)) {
            faults.push(format!("{label}: the open did not start"));
            continue;
        }
        bench.settle();
        let read = bench.session.read();
        let derived = read.derived();
        for body in &kept {
            let volume = derived.body(body.key).map(|b| b.built.mesh().volume());
            let said = derived.nodes().get(&body.key.node).is_some_and(|node| {
                node.notes.iter().any(|note| {
                    matches!(note, qymcad_rebuild::NodeNote::RebuiltOtherwise { slot, .. } if *slot == body.key.slot)
                })
            });
            let stands = volume
                .is_some_and(|v| (v - body.volume).abs() <= qymcad_math::tol::REBUILT_WITHIN.share * body.volume.abs());
            if stands == said {
                faults.push(format!(
                    "{label}: body {:?} is {volume:?} mm^3, the file kept {:.3}, said rebuilt otherwise: {said}",
                    body.key, body.volume
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

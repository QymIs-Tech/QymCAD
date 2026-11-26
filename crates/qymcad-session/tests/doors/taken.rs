//! A file of the released program opens rebuilt: its kept meshes are shown until the rebuild lands, and every body the
//! file kept stands as it did, or its node says it is rebuilt otherwise (`NodeNote::RebuiltOtherwise`); every name the
//! document refers to is held, and the first edit builds only what it changes.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use qymcad_compat::kept_body;
use qymcad_doc::{FeatureKind, Record, RefSet};
use qymcad_io::{ReadLimits, read_bundle};
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::{Bench, Jobs};

/// The nodes whose picks name edges the kept shapes give under other names, found where the picks saw them
/// (qymcad-compat `released::`).
const BY_PLACE: &[ByPlace] = &[ByPlace { file: "cooler.qcad", node: 263 }];

/// A node of a shipped example whose picks are found by place.
struct ByPlace {
    file: &'static str,
    node: u64,
}

/// What the file kept of a body: its key, the volume of its kept mesh.
struct KeptVolume {
    key: BodyKey,
    volume: f64,
}

/// The bodies `bytes` kept with a shape of the released kernel, and the volumes of their kept meshes.
fn kept_volumes(bytes: &[u8]) -> Vec<KeptVolume> {
    let kept = read_bundle(bytes, &ReadLimits::STANDARD).expect("the bundle").kept.expect("kept bodies");
    let mut volumes = Vec::new();
    for files in kept.bodies.iter().filter(|b| b.released.is_some()) {
        let Some(body) = kept_body(&kept.names, files.files()).expect("a kept body") else { continue };
        let key = BodyKey { node: body.body.node, slot: body.body.slot };
        volumes.push(KeptVolume { key, volume: body.mesh.volume() });
    }
    volumes
}

#[test]
fn a_released_file_opens_rebuilt_each_body_standing_or_said_at_its_slot_and_its_first_edit_builds_what_it_changes() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut faults = Vec::new();
    for name in ["cooler.qcad", "Filter-v2.qcad", "propeller.qcad"] {
        let mut bench = Bench::with_jobs(&format!("taken-{name}"), Jobs::OnWorkers);
        let copy = bench.folder().join(name);
        std::fs::copy(examples.join(name), &copy).expect("a copy of the example");
        let kept = kept_volumes(&std::fs::read(&copy).expect("the copy"));
        let began = Instant::now();
        assert!(matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)), "{name}");
        bench.settle();
        let opened = began.elapsed();
        let read = bench.session.read();
        let derived = read.derived();
        let at_open = derived.report().clone();
        let kept_nodes: BTreeSet<_> = kept.iter().map(|body| body.key.node).collect();
        if usize::try_from(at_open.built).is_ok_and(|built| built < kept_nodes.len()) {
            faults.push(format!(
                "{name}: the opening built {} nodes, fewer than the {} the file kept bodies of",
                at_open.built,
                kept_nodes.len()
            ));
        }
        for body in &kept {
            let Some(derived_body) = derived.body(body.key) else {
                faults.push(format!("{name}: body {:?} is not derived", body.key));
                continue;
            };
            let volume = derived_body.built.mesh().volume();
            let said = derived.nodes().get(&body.key.node).is_some_and(|node| {
                node.notes.iter().any(|note| {
                    matches!(note, qymcad_rebuild::NodeNote::RebuiltOtherwise { slot, .. } if *slot == body.key.slot)
                })
            });
            let stands = (volume - body.volume).abs() <= qymcad_math::tol::REBUILT_WITHIN.share * body.volume.abs();
            if stands == said {
                faults.push(format!(
                    "{name}: body {:?} is {volume:.3} mm^3, the file kept {:.3}, said rebuilt otherwise: {said}",
                    body.key, body.volume
                ));
            }
        }
        let mut held = BTreeSet::new();
        for body in derived.bodies().values() {
            held.extend(body.built.faces().iter().map(|face| face.name));
            held.extend(body.built.edges().iter().map(|edge| edge.name));
        }
        let mut losing = Vec::new();
        for node in read.doc().timeline().in_order() {
            let mut set = RefSet::new();
            node.refs(&mut set);
            if set.names().iter().any(|n| !held.contains(n)) {
                losing.push(node.id.raw());
            }
        }
        let by_place: Vec<u64> = BY_PLACE.iter().filter(|b| b.file == name).map(|b| b.node).collect();
        if losing != by_place {
            faults.push(format!("{name}: names referred to and not held by the nodes {losing:?}"));
        }
        let nodes = read.doc().timeline().in_order().count();
        let last_prism =
            read.doc().timeline().in_order().filter(|n| matches!(n.kind, FeatureKind::Prism(_))).map(|n| n.id).last();
        let Some(prism) = last_prism else { continue };
        let began = Instant::now();
        bench.height(prism, 7.0);
        bench.settle();
        let edited = began.elapsed();
        let at_edit = bench.session.read().derived().report().clone();
        println!(
            "{name}: opened in {opened:?} ({} of {nodes} nodes built), first edit in {edited:?} ({} built)",
            at_open.built, at_edit.built
        );
        if usize::try_from(at_edit.built).is_ok_and(|built| built >= nodes) {
            faults.push(format!("{name}: the first edit built {} of {nodes} nodes", at_edit.built));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

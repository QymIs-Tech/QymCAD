//! AN OPERATION OF THE EXAMPLES LEAVES THE BODIES IT WAS HANDED AS THEY WERE: a held body shares its edges and
//! vertices with the bodies before it, and the nodes of one wave build on threads of their own, so an operation of
//! OCCT that writes into the body it is given - its tolerances, the curves on its faces - writes into bodies another
//! thread may be reading. Measured in the release on its examples: a chamfer of 3 took the sum of the tolerances of
//! its body from 0.0720624 to 0.0744600, and a chamfer beside it came out broken in 3 of 40 rebuilds.
//!
//! Each shipped example opened through the session's door and rebuilt whole; then, kind by kind, the rollback bar
//! drawn up just above the first node of the kind and let down again, so that node and every one after it are built
//! once more on the bodies the rebuild keeps; every body of a node above the bar is to be, to the byte of the shape the
//! saved bundle keeps of it, the body it was before.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read as _};
use std::path::Path;

use qymcad_doc::{FeatureCode, Id, Node, RollbackBar};
use qymcad_ops::{OpRequest, TimelineOp};
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileOutcome, FileRequest, OpOutcome};
use zip::ZipArchive;

use crate::examples::{Bench, Jobs, folder};
use crate::old_bundle::{fixtures, name};

/// The shapes a saved bundle keeps, by the bits of their body.
fn kept_shapes(path: &Path) -> BTreeMap<u64, Vec<u8>> {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a bundle");
    let names: Vec<String> = zip.file_names().map(str::to_owned).collect();
    let mut kept = BTreeMap::new();
    for entry in names {
        let Some(bits) = entry.strip_prefix("cache/brep/").and_then(|n| n.strip_suffix(".brep")) else { continue };
        let Ok(bits) = bits.parse::<u64>() else { continue };
        let mut shape = Vec::new();
        zip.by_name(&entry).expect("an entry").read_to_end(&mut shape).expect("its bytes");
        kept.insert(bits, shape);
    }
    kept
}

/// The shapes the session keeps now, saved as `path`.
fn saved(bench: &mut Bench, path: &Path) -> BTreeMap<u64, Vec<u8>> {
    let _gone = fs::remove_file(path);
    let started = bench.session.file(FileRequest::SaveAs(path.to_path_buf()));
    assert!(matches!(started, FileOutcome::Started(_) | FileOutcome::Done), "the save: {started:?}");
    bench.settle();
    kept_shapes(path)
}

/// The rollback bar set to `bar`, the rebuild let settle.
fn bar_at(bench: &mut Bench, bar: RollbackBar) {
    let moved = bench.session.run(&OpRequest::Timeline(TimelineOp::SetBar(bar)));
    assert!(matches!(moved, OpOutcome::Done { .. } | OpOutcome::Unchanged), "the bar to {bar:?}: {moved:?}");
    bench.settle();
}

/// The kinds of the nodes of the document and the node just above the first node of each.
fn cuts(bench: &Bench) -> BTreeMap<FeatureCode, Id<Node>> {
    let read = bench.session.read();
    let nodes: Vec<&Node> = read.doc().timeline().in_order().collect();
    let mut cuts = BTreeMap::new();
    for pair in nodes.windows(2) {
        if let [above, node] = pair {
            cuts.entry(node.kind.code()).or_insert(above.id);
        }
    }
    cuts
}

/// The bits of every body the nodes down to `last` make, those included.
fn bodies_down_to(bench: &Bench, last: Id<Node>) -> BTreeSet<u64> {
    let read = bench.session.read();
    let mut above = BTreeSet::new();
    for node in read.doc().timeline().in_order() {
        above.insert(node.id);
        if node.id == last {
            break;
        }
    }
    read.derived()
        .bodies()
        .keys()
        .filter(|key: &&BodyKey| above.contains(&key.node))
        .filter_map(|key| key.kernel().ok())
        .map(qymcad_kernel_port::BodyKey::bits)
        .collect()
}

#[test]
fn every_operation_of_the_examples_leaves_the_bodies_it_was_handed_as_they_were() {
    let mut moved = Vec::new();
    for path in fixtures() {
        let label = name(&path);
        let home = folder(&format!("home-handed-{label}"));
        let copy = home.join(&label);
        fs::copy(&path, &copy).expect("a copy of the example");
        let mut bench = Bench::with_jobs(&home, Jobs::OnWorkers);
        let opened = bench.session.file(FileRequest::Open(copy));
        assert!(matches!(opened, FileOutcome::Started(_)), "{label} does not open: {opened:?}");
        bench.settle();
        bench.session.rebuild_everything();
        bench.settle();
        let saving = home.join("saved.qcad");
        let mut compared = 0;
        for (kind, above) in cuts(&bench) {
            let held = bodies_down_to(&bench, above);
            let before = saved(&mut bench, &saving);
            bar_at(&mut bench, RollbackBar::After(above));
            bar_at(&mut bench, RollbackBar::AtEnd);
            let after = saved(&mut bench, &saving);
            for bits in &held {
                let Some(was) = before.get(bits) else { continue };
                compared += 1;
                match after.get(bits) {
                    Some(now) if now == was => {}
                    Some(_) => {
                        moved.push(format!(
                            "{label}: {kind:?} and what follows it changed the body {bits:#x} above them"
                        ));
                    }
                    None => {
                        moved.push(format!("{label}: {kind:?} and what follows it lost the body {bits:#x} above them"));
                    }
                }
            }
        }
        assert!(compared > 0, "GUARD: {label}: no body above a kind was kept in both bundles");
    }
    assert!(moved.is_empty(), "an operation wrote into the bodies it was handed:\n  {}", moved.join("\n  "));
}

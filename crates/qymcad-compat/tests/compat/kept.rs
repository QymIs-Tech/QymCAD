//! A file of schema 2 shows the bodies its bundle kept the moment it opens, as the released program did, and its
//! rebuild runs on the workers meanwhile: opened through the session's own door with the jobs on the pool, the derived
//! data the document lands with holds every kept body - its mesh the one the bundle kept, its faces named, its edges
//! drawn - none of them in the kernel yet; once the jobs settle every body is held by the kernel, taken from the shape
//! the released kernel kept (where the bundle kept one) or built, and stands where the bundle's mesh stood. That the
//! rebuild from nothing makes the bodies the bundle kept is `examples::`'s check.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use qymcad_compat::stored_mesh;
use qymcad_doc::{Id, Node};
use qymcad_rebuild::{BodyKey, ShapeHeld};
use qymcad_session::{FileOutcome, FileRequest};

use crate::examples::{Bench, Jobs, PATIENCE, folder, measured};
use crate::old_bundle::{OldBundle, fixtures, name, open};
use crate::private_samples::every_sample;

/// How far a body once the jobs settled may stand off the mesh the bundle kept: a body taken from its kept shape is
/// that shape tessellated again, a body built is this kernel's, which the step holds to the released volumes within
/// 0.5 % (the largest seen 0.278 %).
const DRIFT: f64 = 0.005;

/// The file `path` opened with its jobs on the workers: what is wrong with what it shows when the document lands, and
/// with what it shows when the jobs settle.
fn shown(path: &Path, old: &OldBundle) -> Vec<String> {
    let label = name(path);
    let home = folder(&format!("kept-{label}"));
    let copy = home.join(&label);
    fs::copy(path, &copy).expect("a copy of the file");
    let mut bench = Bench::with_jobs(&home, Jobs::OnWorkers);
    let before = bench.session.read().head().key;
    let opened = bench.session.file(FileRequest::Open(copy));
    if !matches!(opened, FileOutcome::Started(_)) {
        return vec![format!("{label}: it does not open: {opened:?}")];
    }
    let until = Instant::now() + PATIENCE;
    while bench.session.read().head().key == before {
        assert!(Instant::now() < until, "{label}: the document did not land");
        let _tick = bench.session.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(1));
    }
    let mut wrong = Vec::new();
    let read = bench.session.read();
    let derived = read.derived();
    for (body, bytes) in &old.meshes {
        let kept = stored_mesh(bytes).expect("a kept mesh");
        let node: Id<Node> = crate::table::id(*body);
        let Some(now) = derived.body(BodyKey::own(node)) else {
            // a body whose faces the bundle did not keep is left to the rebuild: nothing of it can be named
            if old.faces.contains(body) {
                wrong.push(format!("{label}: body {body} is not shown when the document lands"));
            }
            continue;
        };
        if now.shape != ShapeHeld::None {
            wrong.push(format!("{label}: body {body} is in the kernel before the rebuild landed"));
        }
        let kept_volume = kept.volume();
        let now_volume = now.built.mesh().volume();
        if (kept_volume - now_volume).abs() > 1e-9 * kept_volume.abs().max(1.0) {
            wrong.push(format!("{label}: body {body} shows {now_volume:.3} mm^3, its bundle kept {kept_volume:.3}"));
        }
        if now.built.faces().is_empty() || now.lines.is_empty() {
            wrong.push(format!("{label}: body {body} shows no faces or no edges to point at"));
        }
        let unnamed = now.built.faces().iter().filter(|f| derived.names().face_name(f.name).is_none()).count();
        if unnamed > 0 {
            wrong.push(format!("{label}: {unnamed} faces of body {body} carry a name the table does not hold"));
        }
    }
    bench.settle_until(&label, until);
    let after_open = derived_now(&bench);
    for body in &after_open.kept {
        wrong.push(format!("{label}: body {body:?} is the one the bundle kept after the jobs settled"));
    }
    for (body, bytes) in &old.meshes {
        let kept = stored_mesh(bytes).expect("a kept mesh").volume();
        let key = BodyKey::own(crate::table::id(*body));
        let Some(now) = after_open.bodies.iter().find(|b| b.body == key) else { continue };
        // A KEPT MESH THAT MISSED PART OF ITS OWN SHAPE is no measure: the released kernel meshed half of a flat face of
        // QymBoxPc-Case (292 of its 584 mm^2) and kept 21670.813 mm^3 for a shape of 21087.300, which this kernel
        // meshes whole. The body stands where its bundle kept it, or at the exact volume of its shape.
        let near = |to: f64| (now.volume - to).abs() <= DRIFT * to.abs().max(1.0);
        let exact = bench.exact_volume(key);
        if !near(kept) && !exact.is_some_and(near) {
            wrong.push(format!(
                "{label}: body {body} is {:.3} mm^3 once settled, its bundle kept {kept:.3}, its shape {exact:?}",
                now.volume
            ));
        }
    }
    wrong
}

/// What the derived data holds once the jobs settled.
struct Settled {
    /// Every body, with the volume of its mesh.
    bodies: Vec<BodyVolume>,
    /// The bodies still the ones a bundle kept.
    kept: Vec<BodyKey>,
}

/// A body and the volume of its mesh.
#[derive(Debug)]
struct BodyVolume {
    body: BodyKey,
    volume: f64,
}

/// The derived data of `bench` now.
fn derived_now(bench: &Bench) -> Settled {
    let read = bench.session.read();
    let derived = read.derived();
    let bodies = derived
        .bodies()
        .iter()
        .map(|(key, b)| BodyVolume { body: *key, volume: measured(b.built.mesh()).volume })
        .collect();
    let kept = derived.bodies().iter().filter(|(_, b)| b.shape == ShapeHeld::None).map(|(key, _)| *key).collect();
    Settled { bodies, kept }
}

/// Every file of `files` opened: what is wrong with what it shows.
fn shown_all(files: &[PathBuf]) -> Vec<String> {
    files.iter().flat_map(|path| shown(path, &open(path))).collect()
}

#[test]
fn every_shipped_example_of_schema_two_shows_the_bodies_its_bundle_kept_while_it_rebuilds() {
    let wrong = shown_all(&fixtures());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_private_sample_of_schema_two_shows_the_bodies_its_bundle_kept_while_it_rebuilds() {
    let Some(files) = every_sample() else { return };
    let wrong = shown_all(&files);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

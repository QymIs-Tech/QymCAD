//! The bodies a released file kept are held at once in the kernel of this build, read through the names
//! [`qymcad_compat::KeptNames::released`] gives, and every face, edge and vertex the document refers to is held by them under the name
//! the step of the document gave the reference.
//!
//! Not the names of the faces the file showed: the shipped Filter-v2 kept its faces (`faces/<id>.ron`) from an earlier
//! landing than the shapes (`brep/<id>.brep`) - in 9 of its bodies the shapes carry descriptors issued later (a cap
//! named by the cut that split it where the faces name it by its piece), and four of its faces' files name 16 triangles
//! more than the meshes hold. The timeline refers to none of those faces: what a reference names is what this check
//! holds the loaded shapes to. Measured: Filter-v2 refers to 40 names and propeller to 126, all held by name; cooler
//! to 29, 26 held by name and 3 edges of its chamfer found where the picks saw them (see [`BY_PLACE`]).

use std::collections::BTreeSet;
use std::io::Read;
use std::path::PathBuf;

use qymcad_compat::upgrade;
use qymcad_doc::{BodyRef, FeatureKind, Record, RefSet, TopoRef, from_file};
use qymcad_io::{ReadLimits, read_bundle};
use qymcad_kernel_port::{
    BodyBlob, BodyKey, DiagnosticSink, GeomQuality, KernelFactory, KernelSettings, NameId, ReleasedBodies, ShapeBytes,
};
use qymcad_math::Point3;
use qymcad_occt::OcctFactory;
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};

/// The nodes whose picks name edges the shapes give under other names, found where the pick saw them: the chamfer of
/// the shipped cooler, three of whose edges the shapes name by other faces. Each such pick must find exactly one edge
/// of the body the node works on standing within [`PLACE_SLACK`] of where it was seen; measured, the three stand
/// 2.6e-16 to 7.3e-15 mm off.
const BY_PLACE: &[ByPlace] = &[ByPlace { file: "cooler.qcad", node: 263 }];

/// A node of a shipped example whose picks are found by place.
struct ByPlace {
    file: &'static str,
    node: u64,
}

/// How far an edge of the loaded shapes may stand from where a pick saw it.
const PLACE_SLACK: f64 = 1e-6;

/// An edge of a loaded shape: the body it is of, and the middle of its curve.
struct Standing {
    body: Option<BodyRef>,
    middle: Point3,
}

/// The edges a rounding or a chamfer picks, and the body it works on.
struct Rounded<'k> {
    edges: &'k TopoRef,
    source: BodyRef,
}

/// The edges `kind` picks, when it rounds or chamfers edges.
fn rounded(kind: &FeatureKind) -> Option<Rounded<'_>> {
    if let FeatureKind::Fillet(fillet) = kind {
        return Some(Rounded { edges: &fillet.edges, source: fillet.source });
    }
    if let FeatureKind::Chamfer(chamfer) = kind {
        return Some(Rounded { edges: &chamfer.edges, source: chamfer.source });
    }
    None
}

/// The text of `document.ron` of the bundle `bytes`.
fn document_of(bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let mut file = zip.by_name("document.ron").expect("a document");
    let mut text = Vec::new();
    file.read_to_end(&mut text).expect("the document reads");
    text
}

/// The names `records` refer to, added to `out`.
fn refer<'r, R: Record + 'r>(records: impl Iterator<Item = &'r R>, out: &mut BTreeSet<NameId>) {
    for record in records {
        let mut set = RefSet::new();
        record.refs(&mut set);
        out.extend(set.names().iter().copied());
    }
}

#[test]
fn every_name_a_released_file_refers_to_is_held_by_the_bodies_it_kept() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let settle = OpsSettle::new(pool.budget());
    let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut faults = Vec::new();
    for name in ["cooler.qcad", "Filter-v2.qcad", "propeller.qcad"] {
        let bytes = std::fs::read(examples.join(name)).expect("the example");
        let document = document_of(&bytes);
        let upgraded = upgrade(&document, 2).expect("the document is brought up");
        let old = upgraded.kept.clone().expect("the names of the released document");
        let doc = from_file(upgraded.file, &settle).expect("the document reads").document;
        let view = doc.view();
        let mut referred = BTreeSet::new();
        refer(view.timeline().nodes().iter(), &mut referred);
        refer(view.sketches().iter(), &mut referred);
        refer(view.planes().iter(), &mut referred);
        refer(view.points().iter(), &mut referred);
        refer(view.axes().iter(), &mut referred);
        refer(view.connectors().iter(), &mut referred);
        refer(view.joints().iter(), &mut referred);
        let kept = read_bundle(&bytes, &ReadLimits::STANDARD).expect("the bundle").kept.expect("kept bodies");
        let mut session = kernels.session(KernelSettings {
            quality: GeomQuality::Normal,
            threads: pool.budget(),
            diagnostics: DiagnosticSink::silent(),
            scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")),
        });
        let mut held = BTreeSet::new();
        let mut middles: Vec<Standing> = Vec::new();
        for kept_bytes in &kept.bodies {
            let key = BodyKey::from_bits(kept_bytes.id);
            let shape = kept_bytes.released.clone().expect("the released shape of the body");
            let blobs = vec![BodyBlob { body: key, shape: ShapeBytes::new(shape) }];
            if session.load_released(&ReleasedBodies { blobs, names: old.released().to_vec() }).is_err() {
                faults.push(format!("{name}: body {} not held", kept_bytes.id));
                continue;
            }
            let Ok(built) = session.mesh(key) else {
                faults.push(format!("{name}: body {} not meshed", kept_bytes.id));
                continue;
            };
            held.extend(built.faces().iter().map(|face| face.name));
            held.extend(built.edges().iter().map(|edge| edge.name));
            let body = kept.names.body(kept_bytes.id);
            middles.extend(built.edges().iter().map(|edge| Standing { body, middle: edge.middle }));
        }
        let lost: Vec<&NameId> = referred.difference(&held).collect();
        println!("{name}: {} names referred to, {} held", referred.len(), referred.len() - lost.len());
        let mut losing = Vec::new();
        for node in view.timeline().nodes().iter() {
            let mut set = RefSet::new();
            node.refs(&mut set);
            if !set.names().iter().any(|n| lost.contains(&n)) {
                continue;
            }
            losing.push(node.id.raw());
            // a pick whose name the shapes do not give is found where the pick saw it: one edge standing there
            let Some(Rounded { edges, source }) = rounded(&node.kind) else {
                faults.push(format!("{name}: node {} loses a name and rounds no edge", node.id.raw()));
                continue;
            };
            for pick in edges.query.picked().iter().filter(|p| lost.contains(&&p.name)) {
                let Some(seen) = pick.seen else {
                    faults.push(format!("{name}: node {}: a lost pick has no place", node.id.raw()));
                    continue;
                };
                let on_source = middles.iter().filter(|m| m.body == Some(source));
                let near = on_source.filter(|m| m.middle.distance(seen.at) <= PLACE_SLACK).count();
                if near != 1 {
                    faults.push(format!("{name}: node {}: {near} edges stand where a lost pick was", node.id.raw()));
                }
            }
        }
        let by_place: Vec<u64> = BY_PLACE.iter().filter(|b| b.file == name).map(|b| b.node).collect();
        if losing != by_place {
            faults.push(format!(
                "{name}: {} of {} names referred to are not held, by the nodes {losing:?} (found by place: {by_place:?})",
                lost.len(),
                referred.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

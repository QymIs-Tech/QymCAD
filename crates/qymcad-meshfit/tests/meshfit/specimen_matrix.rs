//! Every generated specimen at every deflection and noise is recognised as the faces it was cut from: a box as six
//! planes, a cylinder as two planes and a cylinder, a cone as a plane and a cone, a ball as one sphere, a torus as one
//! torus - no region left as mesh, no stray kind. Failures accumulate and are reported together.

use qymcad_kernel_port::KindCounts;
use qymcad_meshfit::{EdgeSide, RecogniseSettings, RecognisedFace, SurfaceKind, recognise};

use crate::specimens::{Counting, Exact, matrix};

/// The regions of each kind a recognition's faces come to.
pub(crate) fn counted(faces: &[RecognisedFace]) -> KindCounts {
    let mut counts = KindCounts::default();
    for face in faces {
        let slot = match face.kind() {
            Some(SurfaceKind::Plane) => &mut counts.plane,
            Some(SurfaceKind::Cylinder) => &mut counts.cylinder,
            Some(SurfaceKind::Cone) => &mut counts.cone,
            Some(SurfaceKind::Sphere) => &mut counts.sphere,
            Some(SurfaceKind::Torus) => &mut counts.torus,
            Some(SurfaceKind::Free) => &mut counts.free,
            Some(SurfaceKind::Helix) => &mut counts.helix,
            Some(SurfaceKind::Coil) => &mut counts.coil,
            None => &mut counts.mesh,
        };
        *slot += 1;
    }
    counts
}

#[test]
fn every_specimen_is_recognised_as_the_faces_it_was_cut_from() {
    let mut failures = Vec::new();
    for specimen in matrix() {
        let mesh = specimen.soup.mesh().expect("a generated mesh");
        match recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()) {
            Ok(found) => {
                let got = counted(&found.faces);
                if got != specimen.expected {
                    failures.push(format!("{}: found {got:?}, expected {:?}", specimen.name, specimen.expected));
                }
                if found.broken_walks != 0 {
                    failures.push(format!("{}: {} border walks cut short", specimen.name, found.broken_walks));
                }
            }
            Err(refusal) => failures.push(format!("{}: refused {refusal:?}", specimen.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every edge between two faces is walked by both: each edge is used by the loops of its faces once per side, and a
/// closed specimen has no open side.
#[test]
fn every_edge_of_a_closed_specimen_is_used_once_from_each_side() {
    let mut failures = Vec::new();
    for specimen in matrix() {
        let mesh = specimen.soup.mesh().expect("a generated mesh");
        let found =
            recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()).expect("a recognition");
        let mut uses = vec![0_u32; found.edges.len()];
        for face in &found.faces {
            if let RecognisedFace::Surface(face) = face {
                for used in face.loops.iter().flat_map(|l| l.uses.iter()) {
                    uses[used.edge] += 1;
                }
            }
        }
        for (edge, count) in found.edges.iter().zip(&uses) {
            if edge.right == EdgeSide::Open {
                failures.push(format!("{}: an edge with nothing on its right", specimen.name));
            }
            if *count != 2 {
                failures.push(format!("{}: an edge used {count} times", specimen.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

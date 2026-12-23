//! The preview and the build agree: `classify` counts the same kinds `recognise` makes faces of, triangle by
//! triangle, because both read one tolerance and one split. Reported behaviour: the preview set its sharp edge
//! unconditionally and the build only when it was above zero, so the two could show different faces.

use qymcad_math::{Angle, Relative};
use qymcad_meshfit::{RecogniseSettings, SurfaceKind, TriangleKind, classify, recognise};

use crate::specimens::{Counting, Exact, matrix};

/// The settings the preview and the build are compared at: the default, a looser tolerance, and a sharp edge of no
/// angle - which counts as the default in both.
fn settings() -> [RecogniseSettings; 3] {
    [
        RecogniseSettings::default(),
        RecogniseSettings {
            tolerance_factor: Relative::of(3.0),
            sharp: Angle::degrees(20.0),
            ..RecogniseSettings::default()
        },
        RecogniseSettings { tolerance_factor: Relative::of(0.0), sharp: Angle::ZERO, ..RecogniseSettings::default() },
    ]
}

#[test]
fn the_preview_counts_the_kinds_the_build_makes_faces_of() {
    let mut failures = Vec::new();
    for specimen in matrix() {
        let mesh = specimen.soup.mesh().expect("a generated mesh");
        for (index, setting) in settings().iter().enumerate() {
            let shown = classify(&mesh, setting, &Counting::never()).expect("a classification");
            let built = recognise(&mesh, setting, &Exact, None, &Counting::never()).expect("a recognition");
            let kinds = [
                SurfaceKind::Plane,
                SurfaceKind::Cylinder,
                SurfaceKind::Cone,
                SurfaceKind::Sphere,
                SurfaceKind::Torus,
                SurfaceKind::Free,
                SurfaceKind::Helix,
                SurfaceKind::Coil,
            ];
            for kind in kinds {
                let faces = built.faces.iter().filter(|f| f.kind() == Some(kind)).count();
                if u32::try_from(faces).ok() != Some(qymcad_meshfit::regions_of(&shown.counts, kind)) {
                    failures.push(format!(
                        "{} with settings {index}: {kind:?} shown {} times, built {faces}",
                        specimen.name,
                        qymcad_meshfit::regions_of(&shown.counts, kind)
                    ));
                }
            }
            let meshes = built.faces.iter().filter(|f| f.kind().is_none()).count();
            if u32::try_from(meshes).ok() != Some(shown.counts.mesh) {
                failures.push(format!("{} with settings {index}: regions left as mesh differ", specimen.name));
            }
            if shown.kinds.len() != mesh.triangles().len() {
                failures.push(format!(
                    "{}: {} kinds for {} triangles",
                    specimen.name,
                    shown.kinds.len(),
                    mesh.triangles().len()
                ));
            }
            let unplaced = shown.kinds.iter().filter(|k| **k == TriangleKind::Dropped).count();
            if u32::try_from(unplaced).ok() != Some(built.prepared.dropped) {
                failures.push(format!(
                    "{}: {unplaced} triangles shown dropped, the build dropped {}",
                    specimen.name, built.prepared.dropped
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

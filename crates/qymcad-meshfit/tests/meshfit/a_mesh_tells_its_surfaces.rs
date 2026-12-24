//! A MESH TELLS THE SURFACES IT IS MADE OF IN THE NUMBERS OF ITS OWN TRIANGLES: the faces of a block with a pocket and
//! a hole come back triangle for triangle in whatever order the file holds them, a flat triangle that closes a seam
//! lies in the face round it, and over every specimen a triangle lies in one surface, as many of a kind as `classify`
//! counts.

use qymcad_mesh::{Mesh, Triangle};
use qymcad_meshfit::{
    MeshSurface, RecogniseRefusal, RecogniseSettings, SurfaceKind, TriangleKind, classify, regions_of, surfaces_of,
};

use crate::pocketed::{HEIGHT, Laid, PLAIN_SIDE, Wall, block, laid};
use crate::specimens::{Counting, matrix};

/// The kinds of surface a region may lie on.
const KINDS: [SurfaceKind; 8] = [
    SurfaceKind::Plane,
    SurfaceKind::Cylinder,
    SurfaceKind::Cone,
    SurfaceKind::Sphere,
    SurfaceKind::Torus,
    SurfaceKind::Free,
    SurfaceKind::Helix,
    SurfaceKind::Coil,
];

/// The surfaces of `mesh`, which is a part.
fn surfaces(mesh: &Mesh) -> Vec<MeshSurface> {
    surfaces_of(mesh, &RecogniseSettings::default(), None, &Counting::never()).expect("a part made of surfaces")
}

/// The places of the triangles of `surface`.
fn places(surface: &MeshSurface) -> Vec<usize> {
    surface.triangles.iter().map(|t| usize::try_from(t.get()).expect("a small number")).collect()
}

#[test]
fn a_block_with_a_pocket_and_a_hole_gives_its_faces_whatever_the_order_of_its_triangles() {
    let cut = block();
    for step in [1, 101] {
        let Laid { mesh, face_of } = laid(step);
        let found = surfaces(&mesh);
        let mut seen = Vec::new();
        for surface in &found {
            let held = places(surface);
            let face = face_of[held[0]];
            let whole: Vec<usize> = (0..face_of.len()).filter(|t| face_of[*t] == face).collect();
            assert_eq!(held, whole, "step {step}: the surface of face {face} holds other triangles");
            match cut[face].wall {
                Wall::Flat => {
                    assert_eq!(surface.kind, Some(SurfaceKind::Plane), "step {step}: face {face}");
                    assert!(surface.axis.is_none(), "step {step}: a plane with an axis");
                }
                Wall::Round(true_axis) => {
                    assert_eq!(surface.kind, Some(SurfaceKind::Cylinder), "step {step}: face {face}");
                    let axis = surface.axis.expect("the axis of the hole");
                    let along = axis.direction.get().dot(true_axis.direction.get()).abs();
                    assert!((along - 1.0).abs() < 1e-6, "step {step}: the axis leans: {axis:?}");
                    assert!(true_axis.distance(axis.origin) < 1e-5, "step {step}: {axis:?}");
                    let end = axis.origin.z.abs().min((axis.origin.z - HEIGHT).abs());
                    assert!(end < 1e-5, "step {step}: the axis does not stand at an end of the wall: {axis:?}");
                }
            }
            seen.push(face);
        }
        seen.sort_unstable();
        assert_eq!(seen, (0..cut.len()).collect::<Vec<_>>(), "step {step}: a face is found twice or not at all");
    }
}

/// The block with a triangle of its plain side cut in two at the middle of its long side, the seam left there closed by
/// a flat triangle: the first half in the place of the whole, the other half and the flat triangle at the end.
fn seamed() -> Laid {
    let Laid { mesh, mut face_of } = laid(1);
    let place = face_of.iter().position(|face| *face == PLAIN_SIDE).expect("the plain side");
    let mut points = mesh.vertices().to_vec();
    let mut triangles = mesh.triangles().to_vec();
    let corners = triangles[place].corners.map(qymcad_mesh::VertexIndex::get);
    let at = |index: u32| points[usize::try_from(index).expect("a small number")];
    let long = |k: &usize| at(corners[*k]).distance(at(corners[(*k + 1) % 3]));
    let first = (0..3).max_by(|one, other| long(one).total_cmp(&long(other))).expect("three sides");
    let [a, b, c] = [corners[first], corners[(first + 1) % 3], corners[(first + 2) % 3]];
    let middle = at(a).lerp(at(b), 0.5);
    let half = u32::try_from(points.len()).expect("a small count");
    points.push(middle);
    triangles[place] = Triangle::from([a, half, c]);
    triangles.push(Triangle::from([half, b, c]));
    triangles.push(Triangle::from([a, b, half]));
    face_of.extend([PLAIN_SIDE, PLAIN_SIDE]);
    Laid { mesh: Mesh::new(points, triangles).expect("the mesh with a seam"), face_of }
}

#[test]
fn a_flat_triangle_closing_a_seam_lies_in_the_face_round_it() {
    let Laid { mesh, face_of } = seamed();
    let found = surfaces(&mesh);
    let side = found.iter().map(places).find(|held| face_of[held[0]] == PLAIN_SIDE).expect("the plain side");
    let whole: Vec<usize> = (0..face_of.len()).filter(|t| face_of[*t] == PLAIN_SIDE).collect();
    assert_eq!(side, whole, "the plain side with a seam in it");
    assert_eq!(found.len(), block().len(), "the seam made a face of its own");
}

#[test]
fn every_triangle_of_a_specimen_lies_in_one_surface_and_the_kinds_are_those_classified() {
    let settings = RecogniseSettings::default();
    let mut failures = Vec::new();
    for specimen in matrix() {
        let mesh = specimen.soup.mesh().expect("a generated mesh");
        let told = classify(&mesh, &settings, &Counting::never()).expect("a classification");
        let found = surfaces(&mesh);
        let mut times = vec![0_u32; mesh.triangles().len()];
        for place in found.iter().flat_map(places) {
            times[place] += 1;
        }
        let kept = |kind: &TriangleKind| *kind != TriangleKind::Dropped;
        let missed = told.kinds.iter().zip(&times).filter(|(kind, times)| kept(kind) && **times != 1).count();
        let twice = times.iter().filter(|times| **times > 1).count();
        if missed + twice > 0 {
            failures.push(format!("{}: {missed} triangles in no one surface, {twice} in several", specimen.name));
        }
        for kind in KINDS {
            let count = found.iter().filter(|surface| surface.kind == Some(kind)).count();
            let wanted = regions_of(&told.counts, kind);
            if u32::try_from(count) != Ok(wanted) {
                failures.push(format!("{}: {count} surfaces of {kind:?}, classified {wanted}", specimen.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_split_into_surfaces_told_to_stop_at_any_question_stops_there() {
    let Laid { mesh, .. } = laid(1);
    let whole = Counting::never();
    surfaces_of(&mesh, &RecogniseSettings::default(), None, &whole).expect("a part");
    assert!(whole.asks() > block().len(), "GUARD: {} questions", whole.asks());
    for at in 1..=whole.asks() {
        let stop = Counting::at(at);
        let told = surfaces_of(&mesh, &RecogniseSettings::default(), None, &stop);
        assert_eq!(told, Err(RecogniseRefusal::Stopped), "told to stop at question {at}");
        assert_eq!(stop.asks(), at, "asked on after it was told to stop");
    }
}

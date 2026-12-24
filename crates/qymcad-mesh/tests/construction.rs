//! A mesh is made only from indices in range and coordinates that are finite and within the largest coordinate; a
//! bad input comes back as a typed refusal, never as a mesh that panics later.

use qymcad_math::work::{self, WorkKind};
use qymcad_math::{Affine3, Matrix3, PackedDirection, Point3, Unit3, Vec3, pack_direction, tol};
use qymcad_mesh::cylinders::CylinderRefusal;
use qymcad_mesh::subdiv::CageRefusal;
use qymcad_mesh::{Mesh, MeshRefusal, Triangle, TriangleIndex};
use qymcad_phrase::{Arg, MessageKey, Phrase, Said, Tone};

/// One row of the construction table.
struct Row {
    name: &'static str,
    verts: Vec<Point3>,
    tris: Vec<Triangle>,
    normals: Vec<PackedDirection>,
    expected: Result<(), MeshRefusal>,
}

fn three() -> Vec<Point3> {
    vec![Point3::ORIGIN, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 1.0, z: 0.0 }]
}

/// The three points with the one at `place` replaced by `bad`.
fn three_with(place: usize, bad: Point3) -> Vec<Point3> {
    let mut points = three();
    points[place] = bad;
    points
}

fn up() -> PackedDirection {
    pack_direction(Some(Unit3::Z))
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            name: "one triangle",
            verts: three(),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: Vec::new(),
            expected: Ok(()),
        },
        Row { name: "nothing", verts: Vec::new(), tris: Vec::new(), normals: Vec::new(), expected: Ok(()) },
        Row {
            name: "a sliver repeating a corner",
            verts: three(),
            tris: vec![Triangle::from([0, 0, 2])],
            normals: Vec::new(),
            expected: Ok(()),
        },
        Row {
            name: "normals one per vertex",
            verts: three(),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: vec![up(), up(), pack_direction(None)],
            expected: Ok(()),
        },
        Row {
            name: "corner past the last vertex",
            verts: three(),
            tris: vec![Triangle::from([0, 1, 2]), Triangle::from([0, 3, 2])],
            normals: Vec::new(),
            expected: Err(MeshRefusal::CornerOutOfRange { triangle: 1, corner: 3, vertices: 3 }),
        },
        Row {
            name: "corner at u32::MAX",
            verts: three(),
            tris: vec![Triangle::from([u32::MAX, 1, 2])],
            normals: Vec::new(),
            expected: Err(MeshRefusal::CornerOutOfRange { triangle: 0, corner: u32::MAX, vertices: 3 }),
        },
        Row {
            name: "NaN vertex",
            verts: three_with(1, Point3 { x: f64::NAN, y: 0.0, z: 0.0 }),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: Vec::new(),
            expected: Err(MeshRefusal::VertexNotFinite { vertex: 1 }),
        },
        Row {
            name: "infinite vertex",
            verts: three_with(2, Point3 { x: 0.0, y: f64::NEG_INFINITY, z: 0.0 }),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: Vec::new(),
            expected: Err(MeshRefusal::VertexNotFinite { vertex: 2 }),
        },
        Row {
            name: "vertex past the largest coordinate",
            verts: three_with(1, Point3 { x: tol::MAX_COORD.mm * 2.0, y: 0.0, z: 0.0 }),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: Vec::new(),
            expected: Err(MeshRefusal::VertexTooFar { vertex: 1 }),
        },
        Row {
            name: "normals for fewer vertices",
            verts: three(),
            tris: vec![Triangle::from([0, 1, 2])],
            normals: vec![up(), up()],
            expected: Err(MeshRefusal::NormalsMismatched { normals: 2, vertices: 3 }),
        },
    ]
}

#[test]
fn every_construction_row_gives_its_mesh_or_its_refusal() {
    let mut failures = Vec::new();
    for row in rows() {
        let count = row.verts.len();
        let triangles = row.tris.len();
        let made = Mesh::new(row.verts, row.tris).and_then(|m| m.with_normals(row.normals));
        let got = made.as_ref().map(|_| ()).map_err(|e| *e);
        if got != row.expected {
            failures.push(format!("{}: expected {:?}, got {:?}", row.name, row.expected, got));
        }
        let lost = made.is_ok_and(|mesh| mesh.vertices().len() != count || mesh.triangles().len() != triangles);
        if lost {
            failures.push(format!("{}: the mesh lost vertices or triangles", row.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_face_naming_a_triangle_the_mesh_lacks_is_refused() {
    let mesh = Mesh::new(three(), vec![Triangle::from([0, 1, 2])]).unwrap();
    assert_eq!(mesh.face_of(Vec::new()), Err(MeshRefusal::EmptyFace));
    assert_eq!(
        mesh.face_of(vec![TriangleIndex::new(0), TriangleIndex::new(5)]),
        Err(MeshRefusal::TriangleOutOfRange { triangle: 5, triangles: 1 })
    );
    let face = mesh.face_of(vec![TriangleIndex::new(0)]).unwrap();
    assert!((face.area() - 0.5).abs() < 1e-12, "the face of the one triangle has its area: {}", face.area());
    assert!(mesh.placed(TriangleIndex::new(1)).is_none(), "a place past the triangles has no triangle");
}

#[test]
fn a_map_that_flattens_space_is_refused() {
    let mesh = Mesh::new(three(), vec![Triangle::from([0, 1, 2])]).unwrap();
    let flat = Affine3 {
        linear: Matrix3 { x: Vec3 { x: 1.0, y: 0.0, z: 0.0 }, y: Vec3 { x: 0.0, y: 1.0, z: 0.0 }, z: Vec3::ZERO },
        shift: Vec3::ZERO,
    };
    assert_eq!(mesh.transformed(flat), Err(MeshRefusal::MapSingular));
    let far = Affine3 { linear: Matrix3::IDENTITY, shift: Vec3 { x: tol::MAX_COORD.mm * 2.0, y: 0.0, z: 0.0 } };
    assert_eq!(mesh.transformed(far), Err(MeshRefusal::VertexTooFar { vertex: 0 }));
}

#[test]
fn every_mesh_refusal_has_its_own_key_and_tone() {
    let all = [
        MeshRefusal::TooManyVertices { count: 1 },
        MeshRefusal::TooManyTriangles { count: 1 },
        MeshRefusal::VertexNotFinite { vertex: 1 },
        MeshRefusal::VertexTooFar { vertex: 1 },
        MeshRefusal::CornerOutOfRange { triangle: 1, corner: 1, vertices: 1 },
        MeshRefusal::NormalsMismatched { normals: 1, vertices: 1 },
        MeshRefusal::TriangleOutOfRange { triangle: 1, triangles: 1 },
        MeshRefusal::EmptyFace,
        MeshRefusal::MapSingular,
    ];
    let mut keys = Vec::new();
    for refusal in all {
        let phrase = refusal.phrase();
        let MessageKey::Builtin(key) = phrase.key else { panic!("{refusal:?} speaks with a plugin's key") };
        assert!(key.as_str().starts_with("mesh-"), "{refusal:?} has key {}", key.as_str());
        assert_eq!(refusal.tone(), Tone::Error, "{refusal:?}");
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), all.len(), "two refusals share a key: {keys:?}");
}

/// The count a phrase passes under a placeholder.
fn count_of(phrase: &Phrase, name: &str) -> Option<i64> {
    phrase.args.iter().find(|a| a.name == name).and_then(|a| match a.value {
        Arg::Count(n) => Some(n),
        Arg::Length(_)
        | Arg::Angle(_)
        | Arg::Number(_)
        | Arg::Clock(_)
        | Arg::Text(_)
        | Arg::Phrase(_)
        | Arg::List(_) => None,
    })
}

/// A refusal holding places counted from 0, and the placeholders that say them.
struct Told {
    phrase: Phrase,
    places: &'static [&'static str],
    /// The placeholders that say counts, which stay as they are.
    counts: &'static [&'static str],
}

#[test]
fn every_place_a_mesh_refusal_names_is_said_counted_from_one_and_every_count_as_it_is() {
    let mut failures = Vec::new();
    for at in [0_u32, 1, 7, u32::MAX] {
        let index = usize::try_from(at).expect("a u32 fits a usize here");
        let rows = [
            Told { phrase: MeshRefusal::VertexNotFinite { vertex: index }.phrase(), places: &["vertex"], counts: &[] },
            Told { phrase: MeshRefusal::VertexTooFar { vertex: index }.phrase(), places: &["vertex"], counts: &[] },
            Told {
                phrase: MeshRefusal::CornerOutOfRange { triangle: index, corner: at, vertices: index }.phrase(),
                places: &["triangle", "corner"],
                counts: &["vertices"],
            },
            Told {
                phrase: MeshRefusal::TriangleOutOfRange { triangle: at, triangles: index }.phrase(),
                places: &["triangle"],
                counts: &["triangles"],
            },
            Told {
                phrase: CylinderRefusal::TriangleOutOfRange { triangle: at, triangles: index }.phrase(),
                places: &["triangle"],
                counts: &["triangles"],
            },
            Told { phrase: CageRefusal::PointNotFinite { point: index }.phrase(), places: &["point"], counts: &[] },
            Told {
                phrase: CageRefusal::TooFewCorners { face: index, corners: index }.phrase(),
                places: &["face"],
                counts: &["corners"],
            },
            Told {
                phrase: CageRefusal::CornerOutOfRange { face: index, corner: at, points: index }.phrase(),
                places: &["face", "corner"],
                counts: &["points"],
            },
        ];
        let place = i64::from(at) + 1;
        let count = i64::from(at);
        for row in &rows {
            for name in row.places {
                if count_of(&row.phrase, name) != Some(place) {
                    failures.push(format!("{name} of {:?} at {at}: wanted {place}", row.phrase.key));
                }
            }
            for name in row.counts {
                if count_of(&row.phrase, name) != Some(count) {
                    failures.push(format!("{name} of {:?} at {at}: wanted {count}", row.phrase.key));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_developer_form_of_every_mesh_refusal_is_not_its_catalogue_key() {
    let all = [
        MeshRefusal::TooManyVertices { count: 1 },
        MeshRefusal::VertexNotFinite { vertex: 1 },
        MeshRefusal::CornerOutOfRange { triangle: 1, corner: 1, vertices: 1 },
        MeshRefusal::NormalsMismatched { normals: 1, vertices: 1 },
        MeshRefusal::TriangleOutOfRange { triangle: 1, triangles: 1 },
        MeshRefusal::EmptyFace,
        MeshRefusal::MapSingular,
    ];
    for refusal in all {
        let MessageKey::Builtin(key) = refusal.phrase().key else { panic!("{refusal:?} speaks with a plugin's key") };
        let shown = refusal.to_string();
        assert_ne!(shown, key.as_str(), "the developer form of {refusal:?} is its bare key");
        assert!(shown.contains(&format!("{refusal:?}")), "the developer form of {refusal:?} hides it: {shown}");
    }
}

/// A BODY IS LIFTED ONLY THROUGH A MAP THAT MOVES IT: the identity leaves a mesh bit for bit as it was - a vertex at
/// -0 keeps its sign, an oblique normal is not packed again - and a body of that mesh, its face and its name, as it
/// was; a shift of 10 along X moves every vertex by 10 along X.
#[test]
fn a_mesh_is_moved_only_by_a_map_that_moves_it() {
    let verts =
        vec![Point3 { x: -0.0, y: 2.0, z: 3.0 }, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 1.0, z: 0.0 }];
    let oblique = pack_direction(Vec3 { x: 1.0, y: 2.0, z: 3.0 }.unit());
    let mesh = Mesh::new(verts, vec![Triangle::from([0, 1, 2])])
        .and_then(|m| m.with_normals(vec![oblique; 3]))
        .expect("a triangle with its normals");
    let kept = mesh.transformed(Affine3::IDENTITY).expect("the identity");
    let bits = |m: &Mesh| -> Vec<u64> {
        m.vertices().iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).collect()
    };
    assert_eq!(bits(&kept), bits(&mesh), "the identity moved the bits of the mesh");
    assert_eq!(kept.normals(), mesh.normals(), "the identity packed the normals again");
    let face = qymcad_mesh::FaceTriangles { name: 7_u32, triangles: vec![TriangleIndex::new(0)] };
    let body = qymcad_mesh::Built::new(mesh.clone(), vec![face], Vec::new()).expect("a body of one face");
    let still = body.transformed(Affine3::IDENTITY).expect("the identity");
    assert_eq!(still, body, "the identity changed the body");
    let shift = Affine3 { linear: Matrix3::IDENTITY, shift: Vec3 { x: 10.0, y: 0.0, z: 0.0 } };
    let moved = mesh.transformed(shift).expect("a shift");
    let first = moved.vertices().first().copied();
    assert_eq!(first, Some(Point3 { x: 10.0, y: 2.0, z: 3.0 }), "a shift of 10 along X did not move the vertex by 10");
}

/// THE BORDERS OF THE FACES OF A BODY ARE THEIR LOOPS: a square of two triangles is one loop through its four corners
/// back to the first, the side the two triangles share inside no loop; a face of two triangles apart is two loops of
/// three corners each.
#[test]
fn the_borders_of_the_faces_of_a_body_are_their_loops() {
    let p = |x: f64, y: f64| Point3 { x, y, z: 0.0 };
    let square = Mesh::new(
        vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0), p(5.0, 0.0), p(6.0, 0.0), p(5.0, 1.0)],
        vec![Triangle::from([0, 1, 2]), Triangle::from([0, 2, 3]), Triangle::from([4, 5, 6])],
    )
    .expect("two faces");
    let faces = vec![
        qymcad_mesh::FaceTriangles { name: 1_u32, triangles: vec![TriangleIndex::new(0), TriangleIndex::new(1)] },
        qymcad_mesh::FaceTriangles { name: 2_u32, triangles: vec![TriangleIndex::new(2)] },
    ];
    let body = qymcad_mesh::Built::new(square, faces, Vec::new()).expect("a body of two faces");
    let runs = body.face_borders();
    let sizes: Vec<usize> = runs.iter().map(|run| run.points.len()).collect();
    assert_eq!(sizes, vec![5, 4], "the loops of a square and of a triangle, each back to its start");
    let closed = runs.iter().all(|run| run.points.first() == run.points.last());
    assert!(closed, "a loop that does not end where it starts: {runs:?}");
    let inside = runs.iter().flat_map(|run| run.points.windows(2)).any(|pair| {
        matches!(pair, [a, b] if (*a == p(0.0, 0.0) && *b == p(1.0, 1.0)) || (*a == p(1.0, 1.0) && *b == p(0.0, 0.0)))
    });
    assert!(!inside, "the side two triangles of a face share is in its border");
}

/// The nodes set out for the borders of a strip of `faces` triangles, each a face of its own.
fn nodes_set_out(faces: u32) -> u64 {
    let corners =
        (0..faces + 2).map(|k| Point3 { x: f64::from(k), y: if k % 2 == 0 { 0.0 } else { 1.0 }, z: 0.0 }).collect();
    let mesh = Mesh::new(corners, (0..faces).map(|k| Triangle::from([k, k + 1, k + 2])).collect()).expect("a strip");
    let each =
        (0..faces).map(|k| qymcad_mesh::FaceTriangles { name: k, triangles: vec![TriangleIndex::new(k)] }).collect();
    let body = qymcad_mesh::Built::new(mesh, each, Vec::new()).expect("a body of the strip");
    let laid = work::counted(|| body.face_borders());
    assert_eq!(laid.answer.len(), usize::try_from(faces).expect("a count"), "a loop a face of the strip");
    laid.work.of(WorkKind::NodeSetOut)
}

/// THE BORDERS OF A BODY COST ITS FACES, not its faces times its corners: a strip of ten times the faces sets out ten
/// times the nodes. Reported behaviour: a mesh of a handle taken as it is was previewed 3.7 s later than it was built.
#[test]
fn the_borders_of_ten_times_the_faces_set_out_ten_times_the_nodes() {
    let few = nodes_set_out(20);
    let many = nodes_set_out(200);
    assert!(few > 0, "GUARD: no node counted");
    assert_eq!(many, 10 * few, "20 faces set out {few} nodes, 200 faces {many}");
}

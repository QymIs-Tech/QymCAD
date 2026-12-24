//! A PART OF A MESH IS CUT OFF AND RECOGNISED, by the path of the person: the mesh brought in, Split body by a plane, the
//! cut seen before Enter, Recognise on the piece below - one exact body beside one mesh.

use qymcad_doc::{AnyId, BodySlot, FeatureCode};
use qymcad_harness::{Driver, NewDoc, ToolUse, Typed};
use qymcad_kernel_port::LandingNote;
use qymcad_math::{Point3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_phrase::{MessageKey, key};
use qymcad_rebuild::{BodyKey, NodeNote, Sheetness};
use qymcad_tool::{Aim, code};

use crate::mesh_files::{cube_stl, walls_stl};
use crate::part_import::brought_in;
use crate::start;

/// A mesh file to be cut across its middle, and how many faces its lower piece is recognised into at the most: a cube
/// gives a box; half of the handle came to 39.
struct Halved {
    name: &'static str,
    bytes: Vec<u8>,
    most_faces: usize,
}

/// A side of the cut as the document holds it.
#[derive(Debug, PartialEq)]
pub(crate) struct Side {
    pub(crate) sheet: Sheetness,
    pub(crate) faces: usize,
    pub(crate) volume: f64,
}

/// The way the eye of a new view stands from the model.
const TO_THE_EYE: Vec3 = Vec3 { x: 0.577, y: -0.577, z: 0.577 };

/// The least a triangle clicked faces the eye.
const FACING: f64 = 0.4;

/// A cube, and the reported handle of 178 032 triangles: cut by a plane over XY through the middle. Before Enter the
/// preview fills the cut alone, on both pieces; after it the two pieces are closed meshes of the volume of the whole;
/// the lower one recognised is an exact body of that volume, and the upper one stays a mesh.
#[test]
fn a_part_of_a_mesh_is_cut_off_by_a_plane_and_recognised() {
    let mut files = vec![Halved { name: "cube.stl", bytes: cube_stl(20.0).into_bytes(), most_faces: 6 }];
    match crate::private_samples::sample("grip.stl") {
        Some(path) => {
            files.push(Halved {
                name: "grip.stl",
                bytes: std::fs::read(path).expect("the sample reads"),
                most_faces: 70,
            });
        }
        None => eprintln!("PASSED OVER: grip.stl is not among the private samples"),
    }
    let faults: Vec<String> = files.into_iter().filter_map(|file| cut_and_recognised(file).err()).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A MESH OPEN WHERE IT IS CUT IS CUT ALL THE SAME, and its row warns that the cut is left open: a cube without one
/// upright wall, whose cut closes nowhere, cut across the middle.
#[test]
fn a_mesh_open_at_the_cut_is_cut_and_the_split_warns_of_it() {
    let mut driver = start("mesh-split-open");
    brought_in(&mut driver, NewDoc::Part, "open.stl", walls_stl(20.0, 5).as_bytes());
    let AnyId::Node(mesh) = driver.last_node(Some(FeatureCode::MeshPiece)).expect("the mesh brought in") else {
        panic!("no node of the mesh")
    };
    let on_mesh = seen_on(&driver, BodyKey { node: mesh, slot: BodySlot::OWN });
    let split = driver.tool("part", code!("split-body")).expect("the split");
    let picks = vec![Aim::Row(MessageKey::Builtin(key!("plane-xy"))), on_mesh];
    let cut = ToolUse::of(split, picks, vec![Typed::number(code!("offset"), 10.0)]);
    driver.use_tool(&cut).expect("the mesh cut");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(FeatureCode::SplitBody));
    let stands = driver
        .harness()
        .read(|read| {
            let AnyId::Node(node) = made.ok()? else { return None };
            read.derived().node(node).map(|done| Cut { pieces: done.outputs.len(), notes: done.notes.clone() })
        })
        .flatten();
    driver.quit();
    let want = Cut { pieces: 2, notes: vec![NodeNote::Landing(LandingNote::CutLeftOpen { ends: 1 })] };
    assert_eq!(stands, Some(want));
}

/// What a split came to: how many bodies, and the notes of its row.
#[derive(Debug, PartialEq)]
struct Cut {
    pieces: usize,
    notes: Vec<NodeNote>,
}

/// The mesh of `file` cut and its lower piece recognised; what is wrong where something is.
fn cut_and_recognised(file: Halved) -> Result<(), String> {
    let Halved { name, bytes, most_faces } = file;
    let mut driver = start(&format!("mesh-split-{name}"));
    brought_in(&mut driver, NewDoc::Part, name, &bytes);
    let AnyId::Node(mesh) = driver.last_node(Some(FeatureCode::MeshPiece)).expect("the mesh brought in") else {
        return Err(format!("{name}: no node of the mesh"));
    };
    let whole = side(&driver, BodyKey { node: mesh, slot: BodySlot::OWN }).expect("the mesh stands").volume;
    let on_mesh = seen_on(&driver, BodyKey { node: mesh, slot: BodySlot::OWN });
    let middle = driver
        .harness()
        .read(|read| read.derived().bodies().values().find_map(|body| body.built.mesh().bounds().centre()))
        .expect("the session answers")
        .expect("the mesh stands");
    let split = driver.tool("part", code!("split-body")).expect("the split");
    let picks = vec![Aim::Row(MessageKey::Builtin(key!("plane-xy"))), on_mesh];
    let cutting = ToolUse {
        end: qymcad_harness::End::InHand,
        ..ToolUse::of(split, picks, vec![Typed::number(code!("offset"), middle.z)])
    };
    driver.use_tool(&cutting).expect("the plane, the mesh and the offset given");
    driver.settle().expect("the cut tried");
    let shown = cut_shown(&driver);
    let strays = shown.iter().flat_map(|t| t.corners).any(|corner| (corner.z - middle.z).abs() > 1e-6);
    let _picture = driver.save_picture(&format!("mesh-split-{name}"));
    driver.enter().expect("Enter");
    driver.settle().expect("the mesh cut");
    let AnyId::Node(cut) = driver.last_node(Some(FeatureCode::SplitBody)).expect("the split made") else {
        return Err(format!("{name}: no node of the split"));
    };
    let below = BodyKey { node: cut, slot: BodySlot::OWN };
    let above = BodyKey { node: cut, slot: BodySlot { index: 1 } };
    let halves = [side(&driver, below), side(&driver, above)].map(|side| side.expect("a side of the cut"));
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    let on_lower = seen_on(&driver, below);
    driver.use_tool(&ToolUse::of(recognise, vec![on_lower], Vec::new())).expect("the lower piece recognised");
    driver.settle().expect("settled");
    let AnyId::Node(made) = driver.last_node(Some(FeatureCode::MeshRecognised)).expect("the recognition made") else {
        return Err(format!("{name}: no node of the recognition"));
    };
    let exact = side(&driver, BodyKey { node: made, slot: BodySlot::OWN }).expect("the lower piece stands");
    let other = side(&driver, above).expect("the upper piece stands");
    driver.quit();
    let near = |one: f64, other: f64| (one - other).abs() <= 0.005 * whole;
    let [low, high] = &halves;
    let right = !shown.is_empty()
        && !strays
        && halves.iter().all(|half| half.sheet == Sheetness::Mesh)
        && (low.volume + high.volume - whole).abs() < 1e-4 * whole
        && exact.sheet == Sheetness::Solid
        && exact.faces <= most_faces
        && near(exact.volume, low.volume)
        && other == *high;
    let filled = shown.len();
    right.then_some(()).ok_or_else(|| {
        format!(
            "{name}: {filled} triangles of the cut shown (off its plane: {strays}), the pieces {halves:?} of {whole}, \
             recognised {exact:?}, the other {other:?}"
        )
    })
}

/// The body `key` as the document holds it.
pub(crate) fn side(driver: &Driver, key: BodyKey) -> Option<Side> {
    driver
        .harness()
        .read(|read| {
            read.derived().body(key).map(|body| Side {
                sheet: body.sheet,
                faces: body.built.faces().len(),
                volume: body.built.mesh().volume(),
            })
        })
        .flatten()
}

/// The triangles the preview of the tool in hand fills.
fn cut_shown(driver: &Driver) -> Vec<Triangle3> {
    let fresh = driver.harness().held(|tool| match tool.preview {
        Some(qymcad_ops::Preview::Body(body)) => body.fresh.to_vec(),
        _ => Vec::new(),
    });
    fresh.unwrap_or_default()
}

/// A place on the body `key` the view shows: the middle of the triangle nearest the eye of those turned to it.
pub(crate) fn seen_on(driver: &Driver, key: BodyKey) -> Aim {
    let towards = |at: Point3| (at - Point3::ORIGIN).dot(TO_THE_EYE);
    let nearest = driver.harness().read(|read| {
        let body = read.derived().body(key)?;
        let facing = body.built.mesh().placed_triangles().filter(|t| {
            let across = t.area_vector();
            across.length() > 0.0 && across.dot(TO_THE_EYE) > FACING * across.length()
        });
        facing.map(Triangle3::centroid).max_by(|one, other| towards(*one).total_cmp(&towards(*other)))
    });
    Aim::Face(nearest.flatten().expect("the body turns a side to the eye"))
}

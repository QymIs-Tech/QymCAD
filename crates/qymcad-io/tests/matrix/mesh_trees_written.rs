//! A TREE GOES OUT AS ITS FORMAT HOLDS ONE, read off the bytes written and read back: glTF in metres with +Y up, a
//! node per group and per piece under its name, each placed in its parent in glTF's frame, a repeated piece carrying
//! the mesh the file holds once, every piece in the material of its colour - linear light in the file - and a face of
//! a colour of its own a primitive of its own; 3MF an object per piece and an object of components per group, the
//! colours in its materials, a name escaped, a face of its own colour naming it on its triangle alone.
//!
//! A round trip alone does not catch a turn made the wrong way out and the same wrong way back: the file is looked at.
//!
//! The trees of `released_bytes.rs` hold the bytes; these hold what the bytes say, on the trees of the released probes.

use std::io::Read;

use qymcad_io::{
    FileUnit, FileUnitSeen, FormatId, GroupedPiece, MeshNode, MeshPiece, MeshTree, NoSideFiles, NodeContent,
    ReadLimits, TreeIndex, read_mesh, write_mesh,
};
use qymcad_math::{Affine3, Placement, Point3, Rgb, Vec3};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};
use serde_json::Value;

const RED: Rgb = Rgb { r: 204, g: 26, b: 26 };
const GREEN: Rgb = Rgb { r: 26, g: 204, b: 26 };
const BLUE: Rgb = Rgb { r: 26, g: 51, b: 230 };

/// A tetrahedron of 10 mm along X, Y and Z from the origin.
fn tetra() -> Mesh {
    let verts = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]]
        .iter()
        .map(|&[x, y, z]| Point3 { x, y, z })
        .collect();
    let tris = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    Mesh::new(verts, tris.iter().map(|t| Triangle { corners: t.map(VertexIndex::new) }).collect()).expect("a mesh")
}

/// A node of a tree.
fn node(name: &str, parent: Option<usize>, place: Placement, content: NodeContent) -> MeshNode {
    MeshNode { name: Some(name.to_owned()), parent: parent.map(|place| TreeIndex { place }), place, content }
}

/// A piece of the tetrahedron in `colour`, its triangles in `faces` where they are coloured one by one.
fn piece(colour: Option<Rgb>, faces: Vec<Option<Rgb>>) -> NodeContent {
    NodeContent::Piece(MeshPiece { mesh: tetra(), colour, triangle_colours: faces })
}

fn tree(nodes: Vec<MeshNode>) -> MeshTree {
    MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).expect("a tree")
}

/// The head, a red plate and the same plate again 30 along, and a unit 50 up holding a blue piece 5 along.
fn assembly(pin: &str) -> MeshTree {
    tree(vec![
        node("head", None, Placement::IDENTITY, NodeContent::Group),
        node("plate", Some(0), Placement::IDENTITY, piece(Some(RED), Vec::new())),
        node(
            "plate",
            Some(0),
            Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 0.0 }),
            NodeContent::Repeat { of: TreeIndex { place: 1 } },
        ),
        node("unit", Some(0), Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 50.0 }), NodeContent::Group),
        node(pin, Some(3), Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 }), piece(Some(BLUE), Vec::new())),
    ])
}

/// The head and a red plate whose last triangle is green.
fn green_face() -> MeshTree {
    tree(vec![
        node("head", None, Placement::IDENTITY, NodeContent::Group),
        node(
            "plate",
            Some(0),
            Placement::IDENTITY,
            piece(Some(RED), vec![Some(RED), Some(RED), Some(RED), Some(GREEN)]),
        ),
    ])
}

/// The JSON chunk of a `.glb`.
fn json_of(glb: &[u8]) -> Value {
    assert_eq!(&glb[0..4], b"glTF", "not a binary glTF");
    let len = usize::try_from(u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]])).expect("a length");
    serde_json::from_slice(&glb[20..20 + len]).expect("the JSON chunk parses")
}

/// The model part of a 3MF package.
fn model_of(package: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(package)).expect("a zip");
    let mut xml = String::new();
    zip.by_name("3D/3dmodel.model").expect("the model").read_to_string(&mut xml).expect("read");
    xml
}

fn back(format: FormatId, bytes: &[u8]) -> Vec<GroupedPiece> {
    read_mesh(bytes, format, &ReadLimits::STANDARD, &NoSideFiles).expect("reads back").pieces_in_groups()
}

fn names(pieces: &[GroupedPiece]) -> Vec<String> {
    pieces.iter().map(|p| p.name.clone().unwrap_or_default()).collect()
}

fn colours(pieces: &[GroupedPiece]) -> Vec<Option<Rgb>> {
    pieces.iter().map(|p| p.piece.colour).collect()
}

/// The colour of every triangle, the piece's own standing for a triangle that names none.
fn face_colours(p: &GroupedPiece) -> Vec<Option<Rgb>> {
    p.piece.triangle_colours.iter().map(|c| c.or(p.piece.colour)).collect()
}

/// The lowest corner of a piece where it stands in the world.
fn lowest(p: &GroupedPiece) -> Point3 {
    let mut map = Affine3::from(p.place);
    for g in p.within.iter().rev() {
        map = map.then(Affine3::from(g.place));
    }
    let placed: Vec<Point3> = p.piece.mesh.vertices().iter().map(|v| map.point(*v)).collect();
    let low = |f: fn(&Point3) -> f64| placed.iter().map(f).fold(f64::INFINITY, f64::min);
    Point3 { x: low(|q| q.x), y: low(|q| q.y), z: low(|q| q.z) }
}

/// A number read back and the one written.
struct Back {
    got: f64,
    want: f64,
}

/// glTF keeps positions as 32-bit floats: a millimetre model comes back to about 1e-7 of its size.
fn close(back: &Back) -> bool {
    (back.got - back.want).abs() <= 1e-4 * (1.0 + back.want.abs())
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

/// A body 10 mm tall along our Z is 0.010 tall along glTF's Y; our +Y is glTF's -Z.
#[test]
fn the_gltf_file_is_in_metres_with_y_up() {
    let one = tree(vec![node("body_1", None, Placement::IDENTITY, piece(None, Vec::new()))]);
    let j = json_of(&write_mesh(&one, FormatId::Glb).expect("written"));
    let position = &j["meshes"][0]["primitives"][0]["attributes"]["POSITION"];
    let accessor = &j["accessors"][usize::try_from(position.as_u64().expect("a position accessor")).expect("a place")];
    let (max, min) = (numbers(&accessor["max"]), numbers(&accessor["min"]));
    assert!(max.len() == 3 && min.len() == 3, "the position accessor carries no bounds: {accessor}");
    assert!((max[1] - 0.010).abs() < 1e-7, "the height is not along +Y in metres: max {max:?}");
    assert!((max[0] - 0.010).abs() < 1e-7 && (min[2] + 0.010).abs() < 1e-7, "our +Y is not glTF's -Z: {min:?} {max:?}");
}

#[test]
fn a_tree_goes_out_to_gltf_as_nodes_with_names_places_and_colours() {
    let bytes = write_mesh(&assembly("pin"), FormatId::Glb).expect("the tree is written");
    let j = json_of(&bytes);
    let mut failures = Vec::new();
    let node_names: Vec<&str> =
        j["nodes"].as_array().map(|a| a.iter().filter_map(|n| n["name"].as_str()).collect()).unwrap_or_default();
    if node_names != ["head", "plate", "plate", "unit", "pin"] {
        failures.push(format!("the nodes are {node_names:?}"));
    }
    if j["scenes"][0]["nodes"] != serde_json::json!([0]) {
        failures.push(format!("the scene stands on {}", j["scenes"][0]["nodes"]));
    }
    let (top, unit) = (&j["nodes"][0]["children"], &j["nodes"][3]["children"]);
    if *top != serde_json::json!([1, 2, 3]) || *unit != serde_json::json!([4]) {
        failures.push(format!("the children are {top} and {unit}"));
    }
    if j["meshes"].as_array().map(Vec::len) != Some(2) || j["nodes"][1]["mesh"] != j["nodes"][2]["mesh"] {
        failures.push("the repeated plate does not carry the one mesh the file holds".to_owned());
    }
    // 50 mm up our Z is 0.05 up glTF's Y
    let m = numbers(&j["nodes"][3]["matrix"]);
    if m.len() != 16 || !close(&Back { got: m[13], want: 0.05 }) || m[12].abs() > 1e-12 || m[14].abs() > 1e-12 {
        failures.push(format!("the unit stands at {m:?}"));
    }
    // 204 of sRGB is 0.6038 of linear light
    let material = j["meshes"][0]["primitives"][0]["material"].as_u64().and_then(|k| usize::try_from(k).ok());
    let red = material.and_then(|k| j["materials"][k]["pbrMetallicRoughness"]["baseColorFactor"][0].as_f64());
    if !red.is_some_and(|r| (r - 0.6038).abs() < 1e-3) {
        failures.push(format!("the plate's red is written as {red:?}, not in linear light"));
    }
    let came_back = back(FormatId::Glb, &bytes);
    if names(&came_back) != ["plate", "plate", "pin"] || colours(&came_back) != [Some(RED), Some(RED), Some(BLUE)] {
        failures.push(format!("read back {:?} in {:?}", names(&came_back), colours(&came_back)));
    } else {
        let (plate, pin) = (lowest(&came_back[1]), lowest(&came_back[2]));
        if !close(&Back { got: plate.x, want: 30.0 })
            || !close(&Back { got: pin.x, want: 5.0 })
            || !close(&Back { got: pin.z, want: 50.0 })
        {
            failures.push(format!("the parts come back at {plate:?} and {pin:?}"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_face_of_its_own_colour_goes_out_to_gltf_as_a_primitive_of_its_own() {
    let bytes = write_mesh(&green_face(), FormatId::Glb).expect("the tree is written");
    let j = json_of(&bytes);
    let prims = j["meshes"][0]["primitives"].as_array().cloned().unwrap_or_default();
    assert_eq!(prims.len(), 2, "the green triangle does not go out as a primitive of its own");
    assert_ne!(prims[0]["material"], prims[1]["material"], "the two primitives share a material");
    let read = back(FormatId::Glb, &bytes);
    assert_eq!(read[0].piece.colour, Some(RED), "the plate does not come back in its own colour");
    assert_eq!(face_colours(&read[0]), [Some(RED), Some(RED), Some(RED), Some(GREEN)], "the triangles' colours");
}

#[test]
fn a_tree_goes_out_to_3mf_as_an_object_per_part() {
    let bytes = write_mesh(&assembly("pin & nut"), FormatId::ThreeMf).expect("the tree is written");
    let xml = model_of(&bytes);
    let mut failures = Vec::new();
    // the plate held once, the pin, the unit and the head objects of components
    if xml.matches("<object ").count() != 4 {
        failures.push(format!("not an object per part and one of components per group: {xml}"));
    }
    if !xml.contains(r##"displaycolor="#CC1A1A""##) || !xml.contains(r##"displaycolor="#1A33E6""##) {
        failures.push("the colours are not in the model".to_owned());
    }
    if !xml.contains(r#"name="pin &amp; nut""#) {
        failures.push("a name is not escaped".to_owned());
    }
    let placed_in = |shift: &str| xml.contains(&format!(r#"transform="1 0 0 0 1 0 0 0 1 {shift}""#));
    if !placed_in("5 0 0") || !placed_in("0 0 50") {
        failures.push("the pin is not placed in its unit, or the unit in the head".to_owned());
    }
    let read = back(FormatId::ThreeMf, &bytes);
    if names(&read) != ["plate", "plate", "pin & nut"] || colours(&read) != [Some(RED), Some(RED), Some(BLUE)] {
        failures.push(format!("read back {:?} in {:?}", names(&read), colours(&read)));
    } else {
        let row = |p: Placement| p.rows().values;
        let unit = read[2].within.first().map_or(0.0, |g| row(g.place)[11]);
        let places = [row(read[1].place)[3], row(read[2].place)[3], unit];
        if places.iter().zip([30.0, 5.0, 50.0]).any(|(got, want)| !close(&Back { got: *got, want })) {
            failures.push(format!("the parts stand at {places:?}, not [30, 5, 50]"));
        }
        if read[2].piece.mesh.vertices() != tetra().vertices() {
            failures.push("the pin is not at its own zero, to the last bit".to_owned());
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_face_of_its_own_colour_goes_out_to_3mf_on_its_triangle() {
    let bytes = write_mesh(&green_face(), FormatId::ThreeMf).expect("the tree is written");
    let xml = model_of(&bytes);
    assert!(xml.contains(r##"displaycolor="#1ACC1A""##), "the green is not among the materials: {xml}");
    assert_eq!(xml.matches(" p1=").count(), 1, "not exactly the green triangle names a colour of its own: {xml}");
    let read = back(FormatId::ThreeMf, &bytes);
    assert_eq!(read[0].piece.colour, Some(RED), "the plate does not come back in its own colour");
    assert_eq!(face_colours(&read[0]), [Some(RED), Some(RED), Some(RED), Some(GREEN)], "the triangles' colours");
}

/// The released probe placed the second unit as a repeat of the first, written as one object placed twice. A repeat
/// here repeats a piece only (`TreeFault::RepeatNotAPiece`), so the second unit is a group of its own holding a repeat
/// of the first pin; what the file reads back is the same.
#[test]
fn a_tree_goes_out_to_3mf_with_its_subassemblies() {
    let two_units = tree(vec![
        node("head", None, Placement::IDENTITY, NodeContent::Group),
        node("plate", Some(0), Placement::IDENTITY, piece(None, Vec::new())),
        node("unit", Some(0), Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 50.0 }), NodeContent::Group),
        node("pin", Some(2), Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 }), piece(None, Vec::new())),
        node("unit", Some(0), Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 80.0 }), NodeContent::Group),
        node(
            "pin",
            Some(4),
            Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 }),
            NodeContent::Repeat { of: TreeIndex { place: 3 } },
        ),
    ]);
    let bytes = write_mesh(&two_units, FormatId::ThreeMf).expect("the tree is written");
    let xml = model_of(&bytes);
    assert!(xml.contains(r#"name="unit" type="model">"#), "the unit is not an object of components: {xml}");
    let read = back(FormatId::ThreeMf, &bytes);
    assert_eq!(names(&read), ["plate", "pin", "pin"]);
    let chain = |k: usize| read[k].within.iter().map(|g| g.name.clone().unwrap_or_default()).collect::<Vec<_>>();
    let unit = vec!["unit".to_owned()];
    assert_eq!((chain(0), chain(1), chain(2)), (Vec::new(), unit.clone(), unit), "the pins are not within their units");
    assert_ne!(read[1].within[0].group, read[2].within[0].group, "the two units came in as one group");
    let row = |p: Placement| p.rows().values;
    assert_eq!(
        [row(read[1].within[0].place)[11], row(read[2].within[0].place)[11], row(read[1].place)[3]],
        [50.0, 80.0, 5.0],
        "the units or the pin do not stand where they were"
    );
}

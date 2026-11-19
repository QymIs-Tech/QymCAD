//! glTF: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_math::Point3;
use qymcad_phrase::key;
use serde_json::{Value, json};

use super::{
    Number, at, base64, bodies, colour, corners, floats, folder, name, placed, read, read_beside, rows, said, tetra,
};

/// A data URI of `bytes`.
fn data(bytes: &[u8]) -> String {
    format!("data:application/octet-stream;base64,{}", base64(bytes))
}

/// THREE BODIES GO OUT AND THREE COME BACK, each where it stood, each triangle on its own numbers.
#[test]
fn three_bodies_come_back_in_their_places() {
    let out = [
        tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
        tetra(Point3 { x: 30.0, y: 0.0, z: 50.0 }),
        tetra(Point3 { x: -20.0, y: 0.0, z: 5.0 }),
    ];
    let back = read(FormatId::Glb, &bodies(FormatId::Glb, &out)).expect("the GLB reads back");
    assert_eq!(back.len(), 3, "three bodies went out, {} came back", back.len());
    for (a, b) in out.iter().zip(&back) {
        assert_eq!(corners(a), corners(&b.piece.mesh), "the triangles came back renumbered");
        for (p, q) in a.vertices().iter().zip(placed(b)) {
            assert!(p.x.near(q.x) && p.y.near(q.y) && p.z.near(q.z), "a vertex came back moved: {p:?} -> {q:?}");
        }
    }
    assert_eq!(name(&back[1]), "body_2");
}

/// A SCENE AS OTHER PROGRAMS WRITE IT: a parent that moves, a child that turns, a buffer inside the file, a triangle
/// with no indices and a strip.
#[test]
fn a_scene_tree_places_its_meshes() {
    let tri = floats(&[0.0, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.001, 0.0]);
    let strip = floats(&[0.0, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.0, -0.001, 0.001, 0.0, -0.001]);
    let mut buf = tri.clone();
    buf.extend(&strip);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let gltf = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "carrier", "translation": [0.1, 0.0, 0.0], "children": [1, 2]},
            {"name": "turned", "mesh": 0, "rotation": [0.0, s, 0.0, s]},
            {"name": "strip", "mesh": 1}
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}, {"primitives": [{"attributes": {"POSITION": 1}, "mode": 5}]}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"}
        ],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 48}],
        "buffers": [{"byteLength": buf.len(), "uri": data(&buf)}]
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("the scene reads");
    assert_eq!(back.len(), 2, "two nodes carry meshes");
    let chain: Vec<Option<&str>> = back[0].within.iter().map(|g| g.name.as_deref()).collect();
    assert_eq!(chain, [Some("carrier")], "the carrier does not come as the group its children stand in");
    // the turned triangle: a quarter turn about glTF's Y takes +X to -Z, which is our +Y; then 0.1 m along X
    let t = placed(&back[0]);
    assert!(
        t[1].x.near(100.0) && t[1].y.near(1.0) && t[1].z.near(0.0),
        "the child's turn or the parent's move was lost: {:?}",
        t[1]
    );
    assert!(t[2].z.near(1.0), "glTF's +Y did not come in as our +Z: {:?}", t[2]);
    assert_eq!(back[1].piece.mesh.triangles().len(), 2, "a strip of four points is two triangles");
}

/// One triangle read through a buffer whose `uri` is `uri`.
fn beside(uri: &str) -> String {
    json!({
        "asset": {"version": "2.0"}, "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}], "buffers": [{"byteLength": 36, "uri": uri}]
    })
    .to_string()
}

/// A BUFFER BESIDE THE FILE is read from beside the file; a missing one is named.
#[test]
fn a_buffer_beside_the_file_is_read_and_a_missing_one_named() {
    let dir = folder("gltf");
    std::fs::write(dir.join("beside.bin"), floats(&[0.0, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.001, 0.0]))
        .expect("written");
    let back = read_beside(FormatId::Glb, beside("beside.bin").as_bytes(), dir.clone()).expect("reads");
    assert_eq!(back[0].piece.mesh.triangles().len(), 1);
    let err = read_beside(FormatId::Glb, beside("nowhere.bin").as_bytes(), dir).err();
    assert_eq!(err, Some(said(key!("io-gltf-missing-buffer"), &["nowhere.bin"])));
}

/// A BROKEN FILE IS REFUSED IN THE RELEASED WORDS.
#[test]
fn a_broken_file_is_refused_in_the_released_words() {
    assert_eq!(read(FormatId::Glb, b"this is not json").err(), Some(said(key!("io-gltf-not-gltf"), &[])));
    let no_mesh = json!({"asset": {"version": "2.0"}, "nodes": [{"name": "empty"}]}).to_string();
    assert_eq!(read(FormatId::Glb, no_mesh.as_bytes()).err(), Some(said(key!("io-gltf-no-meshes"), &[])));
    let bin = floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    let bad = json!({
        "asset": {"version": "2.0"}, "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}, {"bufferView": 1, "componentType": 5121, "count": 3, "type": "SCALAR"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 3}],
        "buffers": [{"byteLength": 39, "uri": data(&[bin, vec![0, 1, 9]].concat())}]
    })
    .to_string();
    assert_eq!(read(FormatId::Glb, bad.as_bytes()).err(), Some(said(key!("io-gltf-bad-index"), &[])));
    let no_positions =
        json!({"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "meshes": [{"primitives": [{"attributes": {}}]}]});
    assert_eq!(
        read(FormatId::Glb, no_positions.to_string().as_bytes()).err(),
        Some(said(key!("io-gltf-no-positions"), &[]))
    );
    let no_chunk = json!({"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "buffers": [{"byteLength": 36}]});
    assert_eq!(read(FormatId::Glb, no_chunk.to_string().as_bytes()).err(), Some(said(key!("io-gltf-no-buffer"), &[])));
    let bad_data = json!({"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "buffers": [{"byteLength": 36, "uri": "data:,@@@@"}]});
    assert_eq!(read(FormatId::Glb, bad_data.to_string().as_bytes()).err(), Some(said(key!("io-gltf-bad-buffer"), &[])));
}

/// A NODE TAKES THE COLOUR OF ITS MATERIAL, turned from linear light into sRGB bytes: 0.6038 is 204, 0.0100 is 25.
#[test]
fn a_node_takes_the_colour_of_its_material() {
    let gltf = one_triangle(&Scene {
        nodes: &json!([{"name": "plate", "mesh": 0}]),
        primitives: &json!([{"attributes": {"POSITION": 0}, "material": 0}]),
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("reads");
    assert_eq!(colour(&back[0]), Some([204, 25, 25]), "the material's colour was dropped, or not turned into sRGB");
}

/// A PIECE OF SEVERAL PRIMITIVES takes the material of the first that names one, as the released reader took it - not
/// the colour most of its triangles have: one triangle red, then two blue, is a red piece.
#[test]
fn a_piece_of_several_primitives_takes_the_material_of_the_first() {
    let gltf = one_triangle(&Scene {
        nodes: &json!([{"name": "plate", "mesh": 0}]),
        primitives: &json!([
            {"attributes": {"POSITION": 0}, "material": 0},
            {"attributes": {"POSITION": 0}, "material": 1},
            {"attributes": {"POSITION": 0}, "material": 1}
        ]),
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("reads");
    assert_eq!(colour(&back[0]), Some([204, 25, 25]), "the piece took the colour most of its triangles have");
}

/// A WRITER'S PLACEHOLDER IS NO NAME: a node called `empty_7` comes in unnamed.
#[test]
fn a_placeholder_name_is_no_name() {
    let gltf = one_triangle(&Scene {
        nodes: &json!([{"name": "empty_7", "mesh": 0}]),
        primitives: &json!([{"attributes": {"POSITION": 0}}]),
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("reads");
    assert_eq!(name(&back[0]), "", "a placeholder came in as a name");
}

/// The nodes of a scene and the primitives of its one mesh.
struct Scene<'v> {
    nodes: &'v Value,
    primitives: &'v Value,
}

/// One triangle in glTF's own frame (metres, +Y up), a millimetre along X and a millimetre up, in a scene of its
/// nodes whose node with the mesh holds mesh 0 of its primitives; material 0 is red, material 1 blue.
fn one_triangle(scene: &Scene<'_>) -> Value {
    let tri = floats(&[0.0, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.001, 0.0]);
    json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": scene.nodes,
        "meshes": [{"primitives": scene.primitives}],
        "materials": [
            {"pbrMetallicRoughness": {"baseColorFactor": [0.6038, 0.0100, 0.0100, 1.0]}},
            {"pbrMetallicRoughness": {"baseColorFactor": [0.0100, 0.0100, 0.6038, 1.0]}}
        ],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}],
        "buffers": [{"byteLength": tri.len(), "uri": data(&tri)}]
    })
}

/// A TREE COMES BACK AS ITS GROUPS: a node that holds others comes back as a group the pieces under it stand in, with
/// its name and its place, and every piece in its own node's frame.
#[test]
fn a_tree_comes_back_as_its_groups() {
    use qymcad_io::{FileUnit, FileUnitSeen, MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex};
    use qymcad_math::{Placement, PlacementRows};
    let at = |x: f64, z: f64| {
        Placement::from_rows(PlacementRows { values: [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z] })
    };
    let piece = || {
        NodeContent::Piece(MeshPiece {
            mesh: tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
            colour: None,
            triangle_colours: Vec::new(),
        })
    };
    let node = |name: &str, parent: Option<usize>, place, content| MeshNode {
        name: Some(name.to_owned()),
        parent: parent.map(|place| TreeIndex { place }),
        place,
        content,
    };
    let nodes = vec![
        node("head", None, at(0.0, 0.0), NodeContent::Group),
        node("plate", Some(0), at(30.0, 0.0), piece()),
        node("unit", Some(0), at(0.0, 50.0), NodeContent::Group),
        node("pin", Some(2), at(5.0, 0.0), piece()),
    ];
    let tree = MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).expect("a tree");
    let back = read(FormatId::Glb, &qymcad_io::write_mesh(&tree, FormatId::Glb).expect("written"))
        .expect("the tree reads back");
    let chain = |k: usize| back[k].within.iter().map(|g| g.name.clone().unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(
        (chain(0), chain(1)),
        (vec!["head".to_owned()], vec!["head".to_owned(), "unit".to_owned()]),
        "the pieces do not come back in their groups"
    );
    assert_eq!(back[0].within[0].group, back[1].within[0].group, "the head is not one group for both pieces");
    let unit = rows(back[1].within[1].place);
    assert!(unit[11].near(50.0) && unit[3].abs() < 1e-9 && unit[7].abs() < 1e-9, "the unit stands at {unit:?}");
    assert!(
        rows(back[0].place)[3].near(30.0) && rows(back[1].place)[3].near(5.0),
        "the pieces stand at {:?} and {:?}",
        back[0].place,
        back[1].place
    );
    let lo = back[1].piece.mesh.vertices().iter().fold(f64::MAX, |m, v| m.min(v.x.abs() + v.z.abs()));
    assert!(lo < 1e-4, "the pin's mesh is baked where it stands, not in its own frame");
}

/// A NODE THAT SCALES KEEPS THE TREE: its scale is carried into the meshes and places under it, and the carrier still
/// comes as the group its child stands in. 0.1 m and twice 2 mm, 104 mm, is where the triangle's far corner stands.
#[test]
fn a_node_that_scales_keeps_the_tree() {
    let gltf = one_triangle(&Scene {
        nodes: &json!([
            {"name": "carrier", "translation": [0.1, 0.0, 0.0], "scale": [2.0, 2.0, 2.0], "children": [1]},
            {"name": "leaf", "mesh": 0, "translation": [0.001, 0.0, 0.0]}
        ]),
        primitives: &json!([{"attributes": {"POSITION": 0}}]),
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("the scene reads");
    let chain: Vec<Option<&str>> = back[0].within.iter().map(|g| g.name.as_deref()).collect();
    assert_eq!(chain, [Some("carrier")], "a node that scales flattened the tree");
    for place in [rows(back[0].place), rows(back[0].within[0].place)] {
        let columns: Vec<f64> = (0..3).map(|c| (0..3).map(|r| place[r * 4 + c].powi(2)).sum::<f64>()).collect();
        assert!(columns.iter().all(|l| l.near(1.0)), "a place carries a scale: {place:?}");
    }
    let t = placed(&back[0]);
    assert!(
        t[1].x.near(104.0) && t[2].z.near(2.0),
        "the scaled triangle does not stand where the scene puts it: {t:?}"
    );
}

/// A MIRRORING NODE TURNS ITS TRIANGLES OVER, so a mesh taken through a mirror keeps its front facing out.
#[test]
fn a_mirroring_node_turns_its_triangles_over() {
    let gltf = one_triangle(&Scene {
        nodes: &json!([{"name": "mirror", "mesh": 0, "scale": [-1.0, 1.0, 1.0]}]),
        primitives: &json!([{"attributes": {"POSITION": 0}}]),
    });
    let back = read(FormatId::Glb, gltf.to_string().as_bytes()).expect("the scene reads");
    let v = placed(&back[0]);
    let [a, b, c] = corners(&back[0].piece.mesh)[0].map(|k| v[at(k)]);
    let facing = (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z);
    assert!(v.iter().any(|p| p.x < 0.0), "the mirror was lost");
    assert!(facing < 0.0, "the mirrored triangle came in facing away: {facing}");
}

/// The accessor and the buffer view the positions of a triangle are read through.
struct Through<'v> {
    accessor: &'v Value,
    view: &'v Value,
}

/// One triangle whose positions are read through an accessor and a view; its 36 bytes are the whole buffer.
fn triangle_with(through: &Through<'_>) -> Vec<u8> {
    let bin = floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    json!({
        "asset": {"version": "2.0"}, "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [through.accessor],
        "bufferViews": [through.view],
        "buffers": [{"byteLength": bin.len(), "uri": data(&bin)}]
    })
    .to_string()
    .into_bytes()
}

/// AN ACCESSOR IS READ ONLY WHERE ITS DATA IS: a count far past the data, a stride of 0 with such a count, a stride
/// far past the data or narrower than one item, a view shorter than its accessor, offsets that overflow - each refused
/// as a bad accessor before anything is reserved; an honest one, with and without its stride written, still reads.
#[test]
fn an_accessor_is_read_only_where_its_data_is() {
    let vec3 = |extra: Value| -> Value {
        let mut a = json!({"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"});
        if let (Some(a), Some(extra)) = (a.as_object_mut(), extra.as_object()) {
            a.extend(extra.clone());
        }
        a
    };
    let cases = [
        (vec3(json!({"count": 4_000_000_000u64})), json!({"buffer": 0, "byteLength": 36})),
        (vec3(json!({"count": 4_000_000_000u64})), json!({"buffer": 0, "byteLength": 36, "byteStride": 0})),
        (vec3(json!({})), json!({"buffer": 0, "byteLength": 36, "byteStride": 4_000_000_000u64})),
        (vec3(json!({})), json!({"buffer": 0, "byteLength": 36, "byteStride": 4})),
        (vec3(json!({})), json!({"buffer": 0, "byteLength": 24})),
        (vec3(json!({"byteOffset": u64::MAX})), json!({"buffer": 0, "byteLength": 36})),
    ];
    for (accessor, view) in cases {
        let what = format!("{accessor} through {view}");
        assert_eq!(
            read(FormatId::Glb, &triangle_with(&Through { accessor: &accessor, view: &view })).err(),
            Some(said(key!("io-gltf-bad-accessor"), &[])),
            "{what}"
        );
    }
    for view in [json!({"buffer": 0, "byteLength": 36}), json!({"buffer": 0, "byteLength": 36, "byteStride": 12})] {
        let back = read(FormatId::Glb, &triangle_with(&Through { accessor: &vec3(json!({})), view: &view }))
            .unwrap_or_else(|e| panic!("{view} refused: {e:?}"));
        assert_eq!(
            back.iter().map(|m| m.piece.mesh.triangles().len()).sum::<usize>(),
            1,
            "{view} did not come in as one triangle"
        );
    }
}

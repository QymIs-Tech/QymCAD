//! The mesh rows: a fixture tree written and read back compared by what the format keeps ([`Keeps`]), and the
//! damaged files of every mesh reader.

use std::io::{Cursor, Write};

use qymcad_io::{
    ColourHold, CountWhat, ElementKind, FileRefusal, FileSpot, Format, FormatId, Holds, Keeps, MeshNode, MeshPiece,
    MeshTree, NoSideFiles, NodeContent, PieceLimit, ReadLimits, SideWhy, TreeIndex, read_mesh, write_mesh,
};
use qymcad_math::{Angle, Placement, Point3, Rgb, Rotation3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle, Triangle3};
use qymcad_value::Limits;
use serde_json::json;

use crate::{Damage, Damaged, Expect};

const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };
const GREEN: Rgb = Rgb { r: 0, g: 255, b: 0 };
const BLUE: Rgb = Rgb { r: 0, g: 0, b: 255 };

/// A tetrahedron of edge `size` with its corner at `at`, wound outwards.
fn tetra(at: Vec3, size: f64) -> Mesh {
    let corner = |x: f64, y: f64, z: f64| Point3::from_vec(Vec3 { x, y, z } + at);
    let verts = vec![corner(0.0, 0.0, 0.0), corner(size, 0.0, 0.0), corner(0.0, size, 0.0), corner(0.0, 0.0, size)];
    let tris = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]].into_iter().map(Triangle::from).collect();
    Mesh::new(verts, tris).expect("a tetrahedron")
}

fn piece(mesh: Mesh, colour: Rgb, triangle_colours: Vec<Rgb>) -> NodeContent {
    NodeContent::Piece(MeshPiece {
        mesh,
        colour: Some(colour),
        triangle_colours: triangle_colours.into_iter().map(Some).collect(),
    })
}

/// A group turned a quarter about Z holding two pieces, one coloured triangle by triangle, and a piece at the top.
pub(crate) fn fixture_tree() -> MeshTree {
    let quarter = Rotation3::about(Unit3::Z, Angle::degrees(90.0));
    let nodes = vec![
        MeshNode {
            name: Some("Frame".to_owned()),
            parent: None,
            place: Placement { rotation: quarter, shift: Vec3 { x: 10.0, y: 0.0, z: 0.0 } },
            content: NodeContent::Group,
        },
        MeshNode {
            name: Some("Left".to_owned()),
            parent: Some(TreeIndex { place: 0 }),
            place: Placement::shift(Vec3 { x: 0.0, y: 5.0, z: 0.0 }),
            content: piece(tetra(Vec3::ZERO, 4.0), RED, Vec::new()),
        },
        MeshNode {
            name: Some("Right".to_owned()),
            parent: Some(TreeIndex { place: 0 }),
            place: Placement::IDENTITY,
            content: piece(tetra(Vec3 { x: 6.0, y: 0.0, z: 0.0 }, 3.0), GREEN, vec![GREEN, RED, BLUE, GREEN]),
        },
        MeshNode {
            name: Some("Loose".to_owned()),
            parent: None,
            place: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 20.0 }),
            content: piece(tetra(Vec3::ZERO, 2.0), BLUE, Vec::new()),
        },
    ];
    MeshTree::new(nodes, qymcad_io::FileUnitSeen::NotStated).expect("the fixture tree")
}

/// A triangle in the world with the colour it shows.
#[derive(Debug)]
struct SeenTriangle {
    corners: Triangle3,
    colour: Option<Rgb>,
}

/// A piece as a format keeps it.
#[derive(Debug)]
struct Seen {
    name: Option<String>,
    triangles: Vec<SeenTriangle>,
}

/// The pieces of a tree as `keeps` holds them: names, colours and pieces apart only where the format keeps them.
fn seen(tree: &MeshTree, keeps: Keeps) -> Vec<Seen> {
    let mut out: Vec<Seen> = Vec::new();
    for world in tree.flattened().expect("the tree in the world") {
        let piece = &world.piece;
        let triangles = piece
            .mesh
            .placed_triangles()
            .enumerate()
            .map(|(k, corners)| {
                let colour = match keeps.colours {
                    ColourHold::PerTriangle => piece.triangle_colours.get(k).copied().flatten().or(piece.colour),
                    ColourHold::PerPiece => piece.colour,
                    ColourHold::Dropped => None,
                };
                SeenTriangle { corners, colour }
            })
            .collect();
        let name = if keeps.names == Holds::Kept { world.name.clone() } else { None };
        out.push(Seen { name, triangles });
    }
    if keeps.pieces == Holds::Dropped {
        let triangles = out.into_iter().flat_map(|s| s.triangles).collect();
        return vec![Seen { name: None, triangles }];
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The names of the groups of a tree, sorted.
fn groups(tree: &MeshTree) -> Vec<Option<String>> {
    let mut names: Vec<Option<String>> =
        tree.nodes().iter().filter(|n| n.content == NodeContent::Group).map(|n| n.name.clone()).collect();
    names.sort();
    names
}

/// The names of the groups of a tree written that a file of `format` gives back, sorted. A 3MF holds a group at the
/// top as a build item of an object of parts and reads such an item back as its parts at the top, as the released
/// reader did: the groups below the top come back, the top ones do not.
fn groups_held(tree: &MeshTree, format: FormatId) -> Vec<Option<String>> {
    let held = |n: &MeshNode| format != FormatId::ThreeMf || n.parent.is_some();
    let mut names: Vec<Option<String>> =
        tree.nodes().iter().filter(|n| n.content == NodeContent::Group && held(n)).map(|n| n.name.clone()).collect();
    names.sort();
    names
}

impl SeenTriangle {
    /// Whether two triangles are one within `tolerance`, corner by corner in winding order.
    fn same_as(&self, other: &SeenTriangle, tolerance: f64) -> bool {
        self.colour == other.colour
            && self.corners.corners.iter().zip(other.corners.corners.iter()).all(|(p, q)| p.distance(*q) <= tolerance)
    }
}

/// What was written and what was read.
#[derive(Clone, Copy)]
struct Pair<'a> {
    wanted: &'a [Seen],
    got: &'a [Seen],
}

/// Every difference between what was written and what was read.
fn differences(pair: Pair<'_>, tolerance: f64) -> Vec<String> {
    let Pair { wanted, got } = pair;
    if wanted.len() != got.len() {
        return vec![format!("{} pieces written, {} read", wanted.len(), got.len())];
    }
    let mut out = Vec::new();
    for (w, g) in wanted.iter().zip(got) {
        if w.name != g.name {
            out.push(format!("piece {:?} came back as {:?}", w.name, g.name));
            continue;
        }
        if w.triangles.len() != g.triangles.len() {
            out.push(format!("piece {:?}: {} triangles, {} read", w.name, w.triangles.len(), g.triangles.len()));
            continue;
        }
        let mut free: Vec<&SeenTriangle> = g.triangles.iter().collect();
        for t in &w.triangles {
            match free.iter().position(|f| t.same_as(f, tolerance)) {
                Some(k) => {
                    free.swap_remove(k);
                }
                None => out.push(format!("piece {:?}: triangle {t:?} not read back", w.name)),
            }
        }
    }
    out
}

/// The round trip of the fixture through a mesh format, compared by what it keeps.
pub(crate) fn round_trip(format: &Format) -> Vec<String> {
    let id = format.id;
    let tree = fixture_tree();
    let bytes = match write_mesh(&tree, id) {
        Ok(bytes) => bytes,
        Err(refusal) => return vec![format!("{id:?}: the writer refused the fixture: {refusal:?}")],
    };
    let read = match read_mesh(&bytes, id, &ReadLimits::STANDARD, &NoSideFiles) {
        Ok(read) => read,
        Err(refusal) => return vec![format!("{id:?}: the reader refused what the writer wrote: {refusal:?}")],
    };
    // single precision (STL, glTF) holds a coordinate of tens of millimetres to about 1e-6 mm
    let tolerance = if matches!(id, FormatId::Stl | FormatId::Glb) { 1e-4 } else { 1e-9 };
    let mut out: Vec<String> =
        differences(Pair { wanted: &seen(&tree, format.keeps), got: &seen(&read, format.keeps) }, tolerance)
            .into_iter()
            .map(|d| format!("{id:?}: {d}"))
            .collect();
    if format.keeps.tree == Holds::Kept && groups_held(&tree, id) != groups(&read) {
        out.push(format!("{id:?}: groups {:?} came back as {:?}", groups_held(&tree, id), groups(&read)));
    }
    if write_mesh(&MeshTree::new(Vec::new(), qymcad_io::FileUnitSeen::NotStated).expect("a tree"), id).err()
        != Some(FileRefusal::Empty { format: id })
    {
        out.push(format!("{id:?}: an empty tree was written"));
    }
    out
}

/// A row of the table.
fn row(format: FormatId, damaged: Damaged, bytes: Vec<u8>, expect: FileRefusal) -> Damage {
    Damage { format, damaged, bytes, limits: ReadLimits::STANDARD, expect: Expect::Refused(expect) }
}

/// A 3MF package holding `model`.
fn package(model: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).expect("an entry");
    zip.write_all(model.as_bytes()).expect("the model");
    zip.finish().expect("the package").into_inner()
}

/// What a fixture of one triangle is spoiled by: the x of its second vertex, and its third index.
#[derive(Clone, Copy)]
struct Spoil<'a> {
    x: &'a str,
    v3: &'a str,
}

/// A model of one object of three vertices and one triangle, spoiled, and a build.
fn model(spoil: Spoil<'_>) -> String {
    let Spoil { x, v3 } = spoil;
    format!(
        "<model unit=\"millimeter\"><resources><object id=\"1\"><mesh><vertices><vertex x=\"0\" y=\"0\" z=\"0\"/>\
         <vertex x=\"{x}\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles>\
         <triangle v1=\"0\" v2=\"1\" v3=\"{v3}\"/></triangles></mesh></object></resources><build>\
         <item objectid=\"1\"/></build></model>"
    )
}

/// An AMF of one object of one triangle, spoiled.
fn amf(spoil: Spoil<'_>) -> Vec<u8> {
    let Spoil { x, v3 } = spoil;
    let vertex = |x: &str, y: &str| format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>");
    format!(
        "<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices>{}{}{}</vertices><volume><triangle><v1>0</v1>\
         <v2>1</v2><v3>{v3}</v3></triangle></volume></mesh></object></amf>",
        vertex("0", "0"),
        vertex(x, "0"),
        vertex("0", "1")
    )
    .into_bytes()
}

/// Base64 for a data URI.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut n = 0u32;
        for (k, b) in chunk.iter().enumerate() {
            n |= u32::from(*b) << (16 - 8 * k);
        }
        for k in 0..=chunk.len() {
            let six = usize::try_from((n >> (18 - 6 * k)) & 63).expect("six bits");
            out.push(char::from(ALPHABET[six]));
        }
        for _ in chunk.len()..3 {
            out.push('=');
        }
    }
    out
}

/// A glTF of one triangle: three positions, the second's x given, indices given; `nodes` and `uri` as given.
fn gltf(second_x: f32, indices: [u32; 3], nodes: &serde_json::Value, uri: Option<&str>) -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [0.0f32, 0.0, 0.0, second_x, 0.0, 0.0, 0.0, 1.0, 0.0] {
        bin.extend_from_slice(&v.to_le_bytes());
    }
    for i in indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let uri = uri.map_or_else(|| format!("data:application/octet-stream;base64,{}", base64(&bin)), str::to_owned);
    let doc = json!({
        "asset": {"version": "2.0"},
        "nodes": nodes,
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
            {"bufferView": 1, "componentType": 5125, "count": 3, "type": "SCALAR"}
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 12}
        ],
        "buffers": [{"byteLength": bin.len(), "uri": uri}]
    });
    serde_json::to_vec(&doc).expect("json")
}

/// The damaged files of every mesh reader.
pub(crate) fn damages() -> Vec<Damage> {
    let line = |line: usize| FileSpot::Line { line };
    let ply_text = |vertex: &str, face: &str, item: &str| {
        format!(
            "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n\
             element face 1\nproperty list uchar {item} vertex_indices\nend_header\n0 0 0\n{vertex}\n0 1 0\n{face}\n"
        )
        .into_bytes()
    };
    let stl_nan = b"solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex nan 0 0\nvertex 0 1 0\nendloop\n\
                    endfacet\nendsolid a\n";
    let few_pieces = ReadLimits { pieces: PieceLimit { most: 1000 }, ..ReadLimits::STANDARD };
    let mut rows = vec![
        row(
            FormatId::Stl,
            Damaged::NotANumber,
            stl_nan.to_vec(),
            FileRefusal::NotFinite { format: FormatId::Stl, at: line(5), read: "nan".to_owned() },
        ),
        row(FormatId::Stl, Damaged::Empty, Vec::new(), FileRefusal::Truncated { format: FormatId::Stl }),
        row(
            FormatId::Obj,
            Damaged::NotANumber,
            b"v 0 0 0\nv nan 0 0\nv 0 1 0\nf 1 2 3\n".to_vec(),
            FileRefusal::NotFinite { format: FormatId::Obj, at: line(2), read: "nan".to_owned() },
        ),
        row(
            FormatId::Obj,
            Damaged::IndexOutOfRange,
            b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4\n".to_vec(),
            FileRefusal::IndexOutOfRange { format: FormatId::Obj, at: line(4) },
        ),
        row(FormatId::Obj, Damaged::Empty, Vec::new(), FileRefusal::Empty { format: FormatId::Obj }),
        row(
            FormatId::Ply,
            Damaged::NotANumber,
            ply_text("nan 0 0", "3 0 1 2", "int"),
            FileRefusal::NotFinite { format: FormatId::Ply, at: line(11), read: "nan".to_owned() },
        ),
        row(
            FormatId::Ply,
            Damaged::IndexOutOfRange,
            ply_text("1 0 0", "3 0 1 7", "int"),
            FileRefusal::IndexOutOfRange {
                format: FormatId::Ply,
                at: FileSpot::Element { kind: ElementKind::Triangle, number: 1 },
            },
        ),
        row(
            FormatId::Ply,
            Damaged::IndexOutOfRange,
            ply_text("1 0 0", "3 0 1.5 2", "float"),
            FileRefusal::IndexOutOfRange {
                format: FormatId::Ply,
                at: FileSpot::Element { kind: ElementKind::Triangle, number: 1 },
            },
        ),
        row(FormatId::Ply, Damaged::Empty, Vec::new(), FileRefusal::NotThisFormat { format: FormatId::Ply }),
    ];
    rows.extend(gltf_damages(few_pieces));
    rows.extend(xml_damages());
    rows
}

/// The damaged files of the glTF reader.
fn gltf_damages(few_pieces: ReadLimits) -> Vec<Damage> {
    let one_node = json!([{"mesh": 0}]);
    let chain: Vec<serde_json::Value> =
        (0..70).map(|i| if i < 69 { json!({"children": [i + 1]}) } else { json!({"mesh": 0}) }).collect();
    let doubling: Vec<serde_json::Value> =
        (0..21).map(|i| if i < 20 { json!({"children": [i + 1, i + 1]}) } else { json!({"mesh": 0}) }).collect();
    vec![
        row(
            FormatId::Glb,
            Damaged::NotANumber,
            gltf(f32::NAN, [0, 1, 2], &one_node, None),
            FileRefusal::NotFinite {
                format: FormatId::Glb,
                at: FileSpot::ItemAt { kind: ElementKind::Accessor, number: 1, item: 2, offset: 12 },
                read: "NaN".to_owned(),
            },
        ),
        row(
            FormatId::Glb,
            Damaged::IndexOutOfRange,
            gltf(1.0, [0, 1, 5], &one_node, None),
            FileRefusal::IndexOutOfRange {
                format: FormatId::Glb,
                at: FileSpot::Element { kind: ElementKind::Accessor, number: 2 },
            },
        ),
        row(
            FormatId::Glb,
            Damaged::DeepNesting,
            gltf(1.0, [0, 1, 2], &json!(chain), None),
            FileRefusal::TooDeep { format: FormatId::Glb, limit: Limits::MAX_DEPTH_GLTF_NODES },
        ),
        Damage {
            format: FormatId::Glb,
            damaged: Damaged::FanOut,
            bytes: gltf(1.0, [0, 1, 2], &json!(doubling), None),
            limits: few_pieces,
            expect: Expect::Refused(FileRefusal::TooMany { what: CountWhat::Pieces, limit: 1000 }),
        },
        row(
            FormatId::Glb,
            Damaged::SideFileOutside,
            gltf(1.0, [0, 1, 2], &one_node, Some("../secret.bin")),
            FileRefusal::SideFile { name: "../secret.bin".to_owned(), why: SideWhy::Outside },
        ),
        row(FormatId::Glb, Damaged::Empty, Vec::new(), FileRefusal::NotThisFormat { format: FormatId::Glb }),
    ]
}

/// The damaged files of the readers of XML formats: 3MF and AMF.
fn xml_damages() -> Vec<Damage> {
    let line = |line: usize| FileSpot::Line { line };
    let deep_xml = |root: &str| format!("<{root}>{}{}</{root}>", "<a>".repeat(2000), "</a>".repeat(2000));
    let self_component = "<model><resources><object id=\"1\"><components><component objectid=\"1\"/></components>\
                          </object></resources><build><item objectid=\"1\"/></build></model>";
    let object = String::from_utf8(amf(Spoil { x: "1", v3: "2" })).expect("text");
    let object = object.trim_start_matches("<amf unit=\"millimeter\">").trim_end_matches("</amf>").to_owned();
    vec![
        row(
            FormatId::ThreeMf,
            Damaged::NotANumber,
            package(&model(Spoil { x: "nan", v3: "2" })),
            FileRefusal::NotFinite { format: FormatId::ThreeMf, at: line(1), read: "nan".to_owned() },
        ),
        row(
            FormatId::ThreeMf,
            Damaged::IndexOutOfRange,
            package(&model(Spoil { x: "1", v3: "-1" })),
            FileRefusal::IndexOutOfRange { format: FormatId::ThreeMf, at: line(1) },
        ),
        row(
            FormatId::ThreeMf,
            Damaged::IndexOutOfRange,
            package(&model(Spoil { x: "1", v3: "1.5" })),
            FileRefusal::IndexOutOfRange { format: FormatId::ThreeMf, at: line(1) },
        ),
        row(
            FormatId::ThreeMf,
            Damaged::DeepNesting,
            package(&deep_xml("model")),
            FileRefusal::TooDeep { format: FormatId::ThreeMf, limit: Limits::MAX_DEPTH_XML },
        ),
        row(
            FormatId::ThreeMf,
            Damaged::DeepNesting,
            package(self_component),
            FileRefusal::TooDeep { format: FormatId::ThreeMf, limit: Limits::MAX_DEPTH_3MF_COMPONENTS },
        ),
        row(
            FormatId::ThreeMf,
            Damaged::Empty,
            package("<model unit=\"millimeter\"><resources/></model>"),
            FileRefusal::Empty { format: FormatId::ThreeMf },
        ),
        row(
            FormatId::Amf,
            Damaged::NotANumber,
            amf(Spoil { x: "nan", v3: "2" }),
            FileRefusal::NotFinite { format: FormatId::Amf, at: line(1), read: "nan".to_owned() },
        ),
        row(
            FormatId::Amf,
            Damaged::IndexOutOfRange,
            amf(Spoil { x: "1", v3: "5" }),
            FileRefusal::IndexOutOfRange { format: FormatId::Amf, at: line(1) },
        ),
        row(
            FormatId::Amf,
            Damaged::DeepNesting,
            deep_xml("amf").into_bytes(),
            FileRefusal::TooDeep { format: FormatId::Amf, limit: Limits::MAX_DEPTH_XML },
        ),
        row(
            FormatId::Amf,
            Damaged::DeepNesting,
            format!(
                "<amf>{object}<constellation id=\"1\"><instance objectid=\"2\"/></constellation>\
                 <constellation id=\"2\"><instance objectid=\"2\"/></constellation></amf>"
            )
            .into_bytes(),
            FileRefusal::TooDeep { format: FormatId::Amf, limit: Limits::MAX_DEPTH_AMF_CONSTELLATIONS },
        ),
        row(FormatId::Amf, Damaged::Empty, b"<amf/>".to_vec(), FileRefusal::Empty { format: FormatId::Amf }),
    ]
}

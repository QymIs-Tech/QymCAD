//! A COORDINATE THAT IS NOT A FINITE NUMBER IS REFUSED, in every mesh format, with where it stands and what it is, in
//! the released words: the line and the word of a text file, the item, the byte and the value of a binary one.

use qymcad_io::FormatId;
use qymcad_phrase::key;
use serde_json::json;

use super::{Entry, base64, floats, package, read, said};

#[test]
fn stl_text_names_the_line_and_the_word() {
    for word in ["NaN", "nan", "inf", "-inf", "1e39"] {
        let text = format!(
            "solid s\nfacet normal 0 0 1\n outer loop\n  vertex 0 0 2\n  vertex 10 {word} 2\n  vertex 10 10 2\n endloop\nendfacet\nendsolid s\n"
        );
        assert_eq!(
            read(FormatId::Stl, text.as_bytes()).err(),
            Some(said(key!("io-stl-not-finite-line"), &["5", word])),
            "an ASCII corner written {word}"
        );
    }
}

#[test]
fn stl_binary_names_the_triangle_the_byte_and_the_value() {
    for (bad, written) in [(f32::NAN, "NaN"), (f32::INFINITY, "inf")] {
        let mut b = vec![b' '; 80];
        b.extend(2u32.to_le_bytes());
        for t in 0..2 {
            b.extend([0u8; 12]);
            let y = if t == 1 { bad } else { 0.0 };
            b.extend(floats(&[0.0, 0.0, 0.0, 1.0, y, 0.0, 0.0, 1.0, 0.0]));
            b.extend(0u16.to_le_bytes());
        }
        // the second triangle, counted from 1; its second corner's y at 84 + 50 + 12 (the normal) + 12 + 4
        assert_eq!(
            read(FormatId::Stl, &b).err(),
            Some(said(key!("io-stl-not-finite-triangle"), &["2", "162", written])),
            "a binary corner {written}"
        );
    }
}

#[test]
fn obj_names_the_line_and_the_word() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 inf 0\nf 1 2 3\n";
    assert_eq!(read(FormatId::Obj, text.as_bytes()).err(), Some(said(key!("io-obj-not-finite-line"), &["3", "inf"])));
}

const PLY_HEAD: &str = "element vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n";

#[test]
fn ply_text_names_the_line_and_the_word() {
    // the header is nine lines, the vertices are lines 10 to 12
    let text = format!("ply\nformat ascii 1.0\n{PLY_HEAD}0 0 0\n1 nan 0\n0 1 0\n3 0 1 2\n");
    assert_eq!(read(FormatId::Ply, text.as_bytes()).err(), Some(said(key!("io-ply-not-finite-line"), &["11", "nan"])));
}

#[test]
fn ply_binary_names_the_vertex_the_byte_and_the_value() {
    let head = format!("ply\nformat binary_little_endian 1.0\n{PLY_HEAD}");
    let mut b = head.clone().into_bytes();
    b.extend(floats(&[0.0, 0.0, 0.0, f32::NAN, 0.0, 0.0, 0.0, 1.0, 0.0]));
    b.push(3);
    for i in [0i32, 1, 2] {
        b.extend(i.to_le_bytes());
    }
    // vertex 1, counted from 0 as the released words counted it, begins 12 bytes after the header
    let at = (head.len() + 12).to_string();
    assert_eq!(read(FormatId::Ply, &b).err(), Some(said(key!("io-ply-not-finite-vertex"), &["1", &at, "NaN"])));
}

/// glTF's JSON cannot hold a NaN; its binary data can.
#[test]
fn gltf_names_the_accessor_the_item_the_byte_and_the_value() {
    let bytes = floats(&[0.0, 0.0, 0.0, 1.0, f32::NAN, 0.0, 0.0, 1.0, 0.0]);
    let gltf = json!({
        "asset": {"version": "2.0"}, "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"byteLength": 36, "uri": format!("data:application/octet-stream;base64,{}", base64(&bytes))}]
    });
    // accessor 0, item 1 (the second corner), counted from 0 as the released words counted them; its y at byte 16
    assert_eq!(
        read(FormatId::Glb, gltf.to_string().as_bytes()).err(),
        Some(said(key!("io-gltf-not-finite"), &["0", "1", "16", "NaN"]))
    );
}

#[test]
fn threemf_names_the_line_and_the_word() {
    // the corner on line 3, the item's placement on line 6, a component's placement on line 5
    let model = |x: &str, item: &str, component: &str| {
        format!(
            "<?xml version=\"1.0\"?><model unit=\"millimeter\"><resources>\n<object id=\"1\" type=\"model\"><mesh><vertices>\n<vertex x=\"{x}\" y=\"0\" z=\"0\"/><vertex x=\"1\" y=\"0\" z=\"0\"/><vertex x=\"0\" y=\"1\" z=\"0\"/></vertices><triangles><triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles></mesh></object>\n<object id=\"2\" type=\"model\"><components>\n<component objectid=\"1\"{component}/></components></object>\n</resources><build><item objectid=\"2\"{item}/></build></model>\n"
        )
    };
    let read_model =
        |m: String| read(FormatId::ThreeMf, &package(&[Entry { name: "3D/3dmodel.model", text: &m }])).err();
    assert_eq!(read_model(model("NaN", "", "")), Some(said(key!("io-3mf-not-finite-line"), &["3", "NaN"])), "a corner");
    let placement = r#" transform="1 0 0 0 1 0 0 0 1 inf 0 0""#;
    assert_eq!(
        read_model(model("0", placement, "")),
        Some(said(key!("io-3mf-not-finite-line"), &["6", "inf"])),
        "a build item's placement"
    );
    assert_eq!(
        read_model(model("0", "", placement)),
        Some(said(key!("io-3mf-not-finite-line"), &["5", "inf"])),
        "a component's placement"
    );
}

#[test]
fn amf_names_the_line_and_the_word() {
    let v = |x: &str, y: &str| format!("<vertex><coordinates>\n<x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>");
    // each vertex's x opens a line of its own: lines 3, 4 and 5, the object starting on line 2
    let object = |x: &str| {
        format!(
            "<object id=\"1\"><mesh><vertices>{}{}{}</vertices><volume><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object>",
            v("0", "0"),
            v(x, "0"),
            v("0", "1")
        )
    };
    let text = format!("<amf>\n{}</amf>", object("NaN"));
    assert_eq!(
        read(FormatId::Amf, text.as_bytes()).err(),
        Some(said(key!("io-amf-not-finite-line"), &["4", "NaN"])),
        "a corner"
    );
    // an instance's offsets open line 7, after the object's lines 2 to 5 and the constellation's line 6
    let cons = "<constellation id=\"9\"><instance objectid=\"1\">\n<deltax>NaN</deltax><deltay>0</deltay><deltaz>0</deltaz><rx>0</rx><ry>0</ry><rz>0</rz></instance></constellation>";
    let text = format!("<amf>\n{}\n{cons}</amf>", object("1"));
    assert_eq!(
        read(FormatId::Amf, text.as_bytes()).err(),
        Some(said(key!("io-amf-not-finite-line"), &["7", "NaN"])),
        "an instance's placement"
    );
}

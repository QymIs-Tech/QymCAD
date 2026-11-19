//! The names a file gives its pieces, as the readers take them: a name a writer stamps where it has none (`empty_7`,
//! the solid line of a lone STL solid, a blank) is no name, so the landing names the piece after its file; a name that
//! tells pieces apart is kept, its markup escapes read back to the characters they stand for, and the names a slicer's
//! project gives the parts of a 3MF are taken.

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use qymcad_io::{FormatId, NoSideFiles, NodeContent, ReadLimits, read_mesh};
use serde_json::json;

/// A tetrahedron as STL facets.
const FACETS: &str = "facet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\n\
                      facet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 0 1\nvertex 1 0 0\nendloop\nendfacet\n";

/// An STL of solids under these lines.
fn stl(solids: &[&str]) -> Vec<u8> {
    let mut out = String::new();
    for line in solids {
        let _ = write!(out, "solid {line}\n{FACETS}endsolid {line}\n");
    }
    out.into_bytes()
}

/// An OBJ of one triangle per object line.
fn obj(objects: &[&str]) -> Vec<u8> {
    let mut out = String::new();
    for (k, line) in objects.iter().enumerate() {
        let base = 3 * k;
        let _ = write!(out, "{line}\nv 0 0 {k}\nv 1 0 {k}\nv 0 1 {k}\nf {} {} {}\n", base + 1, base + 2, base + 3);
    }
    out.into_bytes()
}

/// A glTF of one triangle placed by nodes of these names (`None`: no name), its mesh named `mesh`.
fn gltf(nodes: &[Option<&str>], mesh: Option<&str>) -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [0.0f32, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0, 0.001, 0.0] {
        bin.extend_from_slice(&v.to_le_bytes());
    }
    let nodes: Vec<serde_json::Value> = nodes
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let shift = 0.01 * f64::from(u32::try_from(k).expect("few"));
            let mut node = json!({"mesh": 0, "translation": [shift, 0.0, 0.0]});
            if let Some(name) = name {
                node["name"] = json!(name);
            }
            node
        })
        .collect();
    let mut primitive_mesh = json!({"primitives": [{"attributes": {"POSITION": 0}}]});
    if let Some(name) = mesh {
        primitive_mesh["name"] = json!(name);
    }
    let doc = json!({
        "asset": {"version": "2.0"},
        "nodes": nodes,
        "meshes": [primitive_mesh],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"byteLength": 36, "uri": format!("data:application/octet-stream;base64,{}", base64(&bin))}]
    });
    serde_json::to_vec(&doc).expect("json")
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

/// A 3MF package of these entries.
fn package(entries: &[Entry<'_>]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for entry in entries {
        zip.start_file(entry.name, zip::write::SimpleFileOptions::default()).expect("an entry");
        zip.write_all(entry.text.as_bytes()).expect("its text");
    }
    zip.finish().expect("the package").into_inner()
}

/// An entry of a package.
struct Entry<'a> {
    name: &'a str,
    text: &'a str,
}

/// A 3MF model of objects of one triangle each, by their `name` attributes as written (`""`: none), each placed by an
/// item.
fn threemf(names: &[&str], config: Option<&str>) -> Vec<u8> {
    let mut resources = String::new();
    let mut build = String::new();
    for (k, name) in names.iter().enumerate() {
        let id = k + 1;
        let attr = if name.is_empty() { String::new() } else { format!(" name=\"{name}\"") };
        let _ = write!(
            resources,
            "<object id=\"{id}\"{attr} type=\"model\"><mesh><vertices><vertex x=\"0\" y=\"0\" z=\"{k}\"/>\
             <vertex x=\"1\" y=\"0\" z=\"{k}\"/><vertex x=\"0\" y=\"1\" z=\"{k}\"/></vertices><triangles>\
             <triangle v1=\"0\" v2=\"1\" v3=\"2\"/></triangles></mesh></object>"
        );
        let _ = write!(build, "<item objectid=\"{id}\"/>");
    }
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>{resources}</resources>\
         <build>{build}</build></model>"
    );
    let mut entries = vec![Entry { name: "3D/3dmodel.model", text: &model }];
    if let Some(config) = config {
        entries.push(Entry { name: "Metadata/model_settings.config", text: config });
    }
    package(&entries)
}

/// An AMF of objects of one triangle each, named by these metadata texts as written.
fn amf(names: &[&str]) -> Vec<u8> {
    let mut objects = String::new();
    for (k, name) in names.iter().enumerate() {
        let vertex =
            |x: u32, y: u32| format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>{k}</z></coordinates></vertex>");
        let _ = write!(
            objects,
            "<object id=\"{k}\"><metadata type=\"name\">{name}</metadata><mesh><vertices>{}{}{}</vertices><volume>\
             <triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object>",
            vertex(0, 0),
            vertex(1, 0),
            vertex(0, 1)
        );
    }
    format!("<?xml version=\"1.0\"?><amf unit=\"millimeter\">{objects}</amf>").into_bytes()
}

/// One row: what the file is, and the names its pieces must come in under.
struct NameRow {
    why: &'static str,
    format: FormatId,
    bytes: Vec<u8>,
    names: Vec<Option<&'static str>>,
}

fn rows() -> Vec<NameRow> {
    let row = |why, format, bytes, names| NameRow { why, format, bytes, names };
    let slicer = "<config><object id=\"1\"><part id=\"1\" subtype=\"normal_part\">\
                  <metadata key=\"name\" value=\"Bracket left\"/></part></object></config>";
    vec![
        row("a lone STL solid of a writer's stamp", FormatId::Stl, stl(&["OpenSCAD_Model"]), vec![None]),
        row("a lone STL solid of an exporter's line", FormatId::Stl, stl(&["Exported from Blender-3.6.0"]), vec![None]),
        row("STL solids told apart by name", FormatId::Stl, stl(&["left", "right"]), vec![Some("left"), Some("right")]),
        row("an OBJ object numbered by its writer", FormatId::Obj, obj(&["o empty_2"]), vec![None]),
        row("an OBJ of no object line", FormatId::Obj, obj(&["# nothing"]), vec![None]),
        row("OBJ objects told apart", FormatId::Obj, obj(&["o Bolt", "o Гайка"]), vec![Some("Bolt"), Some("Гайка")]),
        row("a glTF node numbered by its writer", FormatId::Glb, gltf(&[Some("empty_7")], None), vec![None]),
        row("a glTF node of a blank name", FormatId::Glb, gltf(&[Some("   ")], None), vec![None]),
        row("a glTF node named by its mesh", FormatId::Glb, gltf(&[None], Some("Bracket")), vec![Some("Bracket")]),
        row(
            "glTF nodes told apart",
            FormatId::Glb,
            gltf(&[Some("Wheel"), Some("Ось")], None),
            vec![Some("Ось"), Some("Wheel")],
        ),
        row("a 3MF object numbered by its writer", FormatId::ThreeMf, threemf(&["empty_3"], None), vec![None]),
        row(
            "3MF names with markup escapes",
            FormatId::ThreeMf,
            threemf(&["A &amp; B &lt;1&gt;", "say &quot;hi&quot;"], None),
            vec![Some("A & B <1>"), Some("say \"hi\"")],
        ),
        row(
            "3MF parts named by a slicer's project",
            FormatId::ThreeMf,
            threemf(&[""], Some(slicer)),
            vec![Some("Bracket left")],
        ),
        row(
            "AMF names with markup escapes",
            FormatId::Amf,
            amf(&["Gear &amp; shaft", "Вал"]),
            vec![Some("Gear & shaft"), Some("Вал")],
        ),
        row("an AMF object numbered by its writer", FormatId::Amf, amf(&["empty_4"]), vec![None]),
    ]
}

#[test]
fn every_reader_drops_a_writers_stamp_and_keeps_a_name_that_tells_pieces_apart() {
    let mut failures = Vec::new();
    for row in rows() {
        let tree = match read_mesh(&row.bytes, row.format, &ReadLimits::STANDARD, &NoSideFiles) {
            Ok(tree) => tree,
            Err(refusal) => {
                failures.push(format!("{}: refused {refusal:?}", row.why));
                continue;
            }
        };
        let mut got: Vec<Option<String>> =
            tree.nodes().iter().filter(|n| !matches!(n.content, NodeContent::Group)).map(|n| n.name.clone()).collect();
        got.sort();
        let mut want: Vec<Option<String>> = row.names.iter().map(|n| n.map(str::to_owned)).collect();
        want.sort();
        if got != want {
            failures.push(format!("{}: names {got:?}, want {want:?}", row.why));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

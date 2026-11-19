//! AMF: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_math::Point3;
use qymcad_phrase::key;

use super::{Entry, Sent, bodies, colour, name, package, placed, read, rows, said, same_to_the_bit, tetra};

/// One triangle, as an object.
fn tri(id: u32) -> String {
    let v = |x: f64, y: f64| format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>");
    format!(
        "<object id=\"{id}\"><mesh><vertices>{}{}{}</vertices><volume><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object>",
        v(0.0, 0.0),
        v(1.0, 0.0),
        v(0.0, 1.0)
    )
}

/// THREE BODIES GO OUT AND THREE COME BACK, every coordinate to the last bit, every triangle on its numbers.
#[test]
fn three_bodies_come_back_to_the_last_bit() {
    let out = [
        tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
        tetra(Point3 { x: 30.0, y: 0.0, z: 0.0 }),
        tetra(Point3 { x: -20.0, y: 0.0, z: 0.0 }),
    ];
    let back = read(FormatId::Amf, &bodies(FormatId::Amf, &out)).expect("the AMF reads back");
    assert_eq!(back.len(), 3, "three bodies went out, {} came back", back.len());
    for (a, b) in out.iter().zip(&back) {
        same_to_the_bit(&Sent { out: a, back: &b.piece.mesh });
    }
    assert_eq!(name(&back[1]), "body_2");
}

/// A FILE IN INCHES COMES IN IN MILLIMETRES.
#[test]
fn a_file_in_inches_comes_in_in_millimetres() {
    let back = read(FormatId::Amf, format!("<amf unit=\"inch\">{}</amf>", tri(1)).as_bytes()).expect("reads");
    assert_eq!(back[0].piece.mesh.vertices()[1].x, 25.4);
}

/// A CONSTELLATION PLACES ITS INSTANCES: the same triangle twice, once shifted and once turned a quarter about Z.
#[test]
fn a_constellation_places_its_instances() {
    let cons = "<constellation id=\"9\"><instance objectid=\"1\"><deltax>10</deltax><deltay>0</deltay><deltaz>0</deltaz><rx>0</rx><ry>0</ry><rz>0</rz></instance>\
                <instance objectid=\"1\"><deltax>0</deltax><deltay>0</deltay><deltaz>0</deltaz><rx>0</rx><ry>0</ry><rz>90</rz></instance></constellation>";
    let back =
        read(FormatId::Amf, format!("<amf unit=\"millimeter\">{}{cons}</amf>", tri(1)).as_bytes()).expect("reads");
    assert_eq!(back.len(), 2, "two instances are two bodies");
    let shifted = placed(&back[0])[1];
    assert!((shifted.x - 11.0).abs() < 1e-12, "the shift was lost: {shifted:?}");
    let turned = placed(&back[1])[1];
    assert!(
        turned.x.abs() < 1e-12 && (turned.y - 1.0).abs() < 1e-12,
        "a quarter turn about Z did not take +X to +Y: {turned:?}"
    );
}

/// A ZIPPED FILE is read through its entry.
#[test]
fn a_zipped_file_is_read_through_its_entry() {
    let text = format!("<amf>{}</amf>", tri(1));
    let back = read(FormatId::Amf, &package(&[Entry { name: "model.amf", text: &text }])).expect("reads");
    assert_eq!(back[0].piece.mesh.triangles().len(), 1);
}

/// A BROKEN FILE IS REFUSED IN THE RELEASED WORDS.
#[test]
fn a_broken_file_is_refused_in_the_released_words() {
    let amf = |body: &str| format!("<amf>{body}</amf>").into_bytes();
    let cases = [
        (b"not xml at all".to_vec(), said(key!("io-amf-not-amf"), &[])),
        (b"<svg/>".to_vec(), said(key!("io-amf-not-amf"), &[])),
        (amf(&tri(1).replace("<v3>2</v3>", "<v3>7</v3>")), said(key!("io-amf-bad-index"), &[])),
        (
            format!("<amf unit=\"furlong\">{}</amf>", tri(1)).into_bytes(),
            said(key!("io-amf-unknown-unit"), &["furlong"]),
        ),
        (b"<amf></amf>".to_vec(), said(key!("io-amf-no-meshes"), &[])),
        (amf(&tri(1).replace("<x>1</x>", "<x>one</x>")), said(key!("io-amf-bad-vertex"), &[])),
        (amf(&tri(1).replace("<v3>2</v3>", "<v3>two</v3>")), said(key!("io-amf-bad-triangle"), &[])),
        (
            amf(&format!("{}<constellation id=\"9\"><instance objectid=\"5\"/></constellation>", tri(1))),
            said(key!("io-amf-no-object"), &["5"]),
        ),
        (
            amf(&format!("{}<constellation id=\"9\"><instance/></constellation>", tri(1))),
            said(key!("io-amf-bad-constellation"), &[]),
        ),
    ];
    for (bytes, words) in cases {
        assert_eq!(read(FormatId::Amf, &bytes).err(), Some(words), "{}", String::from_utf8_lossy(&bytes));
    }
}

/// THE COLOUR OF A VOLUME IS THE COLOUR OF ITS OBJECT, where the object has none of its own.
#[test]
fn a_volume_colour_is_the_colour_of_its_object() {
    let v = |x: f64, y: f64| format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>");
    let obj = format!(
        "<object id=\"1\"><mesh><vertices>{}{}{}</vertices><volume><color><r>0.8</r><g>0.1</g><b>0.1</b></color><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object>",
        v(0.0, 0.0),
        v(1.0, 0.0),
        v(0.0, 1.0)
    );
    let back = read(FormatId::Amf, format!("<?xml version=\"1.0\"?><amf unit=\"millimeter\">{obj}</amf>").as_bytes())
        .expect("reads");
    assert_eq!(colour(&back[0]), Some([204, 26, 26]), "the volume's colour was dropped");
    // a colour that is no number is no colour, as the released reader took it: the geometry still comes in
    let grey = obj.replace("<r>0.8</r>", "<r>grey</r>");
    let back = read(FormatId::Amf, format!("<amf>{grey}</amf>").as_bytes())
        .expect("a colour that is no number refused the file");
    assert_eq!(colour(&back[0]), None);
}

/// A CONSTELLATION COMES AS A GROUP OF ITS OWN: every instance of the unit a group of its own, under the unit's name
/// and at its place, and every piece in its object's own frame at its instance's place.
#[test]
fn a_constellation_comes_as_a_group_of_its_own() {
    let at = |id: u32, x: f64, z: f64, rz: f64| {
        format!(
            "<instance objectid=\"{id}\"><deltax>{x}</deltax><deltay>0</deltay><deltaz>{z}</deltaz><rx>0</rx><ry>0</ry><rz>{rz}</rz></instance>"
        )
    };
    let unit = format!(
        "<constellation id=\"20\"><metadata type=\"name\">unit</metadata>{}</constellation>",
        at(2, 5.0, 0.0, 0.0)
    );
    let head = format!(
        "<constellation id=\"10\"><metadata type=\"name\">head</metadata>{}{}{}</constellation>",
        at(1, 30.0, 0.0, 0.0),
        at(20, 0.0, 50.0, 90.0),
        at(20, 0.0, 80.0, 0.0)
    );
    let back =
        read(FormatId::Amf, format!("<amf unit=\"millimeter\">{}{}{unit}{head}</amf>", tri(1), tri(2)).as_bytes())
            .expect("reads");
    let chain = |k: usize| back[k].within.iter().map(|g| g.name.clone().unwrap_or_default()).collect::<Vec<_>>();
    let (head_only, head_unit) = (vec!["head".to_owned()], vec!["head".to_owned(), "unit".to_owned()]);
    assert_eq!(
        (back.len(), chain(0), chain(1), chain(2)),
        (3, head_only, head_unit.clone(), head_unit),
        "the pieces do not come in their groups"
    );
    assert_ne!(back[1].within[1].group, back[2].within[1].group, "the unit placed twice is one group, not two");
    assert!(
        (rows(back[0].place)[3] - 30.0).abs() < 1e-12 && (rows(back[1].place)[3] - 5.0).abs() < 1e-12,
        "the pieces stand at {:?} and {:?}",
        back[0].place,
        back[1].place
    );
    assert!(
        (rows(back[1].within[1].place)[11] - 50.0).abs() < 1e-12
            && (rows(back[2].within[1].place)[11] - 80.0).abs() < 1e-12,
        "the units stand wrong"
    );
    assert_eq!(
        back[1].piece.mesh.vertices()[1].x,
        1.0,
        "the pin's mesh is baked where it stands, not in its object's frame"
    );
    let p = placed(&back[1])[1];
    assert!(
        p.x.abs() < 1e-9 && (p.y - 6.0).abs() < 1e-9 && (p.z - 50.0).abs() < 1e-9,
        "the first pin stands at {p:?}, not (0, 6, 50)"
    );
}

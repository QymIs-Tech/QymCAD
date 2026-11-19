//! 3MF: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_math::Point3;
use qymcad_phrase::key;

use super::{
    Entry, Number, Sent, bodies, colour, name, package, read, rows, said, same_to_the_bit, tetra, triangle_colours,
};

const RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="r" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;

/// One triangle, as an object with a mesh.
fn tri_object(id: u32) -> String {
    format!(
        r#"<object id="{id}" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object>"#
    )
}

/// One triangle as an object named `name`.
fn named(id: u32, name: &str) -> String {
    tri_object(id).replace(r#"type="model""#, &format!(r#"type="model" name="{name}""#))
}

/// The text of a model: its unit, its resources and its build.
struct ModelText<'t> {
    unit: &'t str,
    resources: &'t str,
    build: &'t str,
}

fn model(text: &ModelText<'_>) -> String {
    let ModelText { unit, resources, build } = text;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="{unit}" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>{resources}</resources><build>{build}</build></model>"#
    )
}

/// A package of the relationships and `model` as its model part.
fn plain(model: &str) -> Vec<u8> {
    package(&[Entry { name: "_rels/.rels", text: RELS }, Entry { name: "3D/3dmodel.model", text: model }])
}

/// THREE BODIES GO OUT AND THREE COME BACK, every coordinate to the last bit, every triangle on its numbers.
#[test]
fn three_bodies_come_back_to_the_last_bit() {
    let out = [
        tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
        tetra(Point3 { x: 30.0, y: 0.0, z: 0.0 }),
        tetra(Point3 { x: -20.0, y: 0.0, z: 0.0 }),
    ];
    let back = read(FormatId::ThreeMf, &bodies(FormatId::ThreeMf, &out)).expect("the 3MF reads back");
    assert_eq!(back.len(), 3, "three bodies went out, {} came back", back.len());
    for (a, b) in out.iter().zip(&back) {
        same_to_the_bit(&Sent { out: a, back: &b.piece.mesh });
    }
    assert_eq!(name(&back[2]), "body_3");
}

/// A MODEL IN INCHES COMES IN IN MILLIMETRES.
#[test]
fn a_model_in_inches_comes_in_in_millimetres() {
    let back = read(
        FormatId::ThreeMf,
        &plain(&model(&ModelText { unit: "inch", resources: &tri_object(1), build: r#"<item objectid="1"/>"# })),
    )
    .expect("reads");
    assert_eq!(back[0].piece.mesh.vertices()[1].x, 25.4, "one inch did not come in as 25.4 mm");
}

/// COMPONENTS AND BUILD ITEMS PLACE WHAT THEY CARRY, and a model part is found where the relationships point.
#[test]
fn components_and_items_place_what_they_carry() {
    let composite = r#"<object id="2" type="model"><components><component objectid="1"/><component objectid="1" transform="1 0 0 0 1 0 0 0 1 10 0 0"/></components></object>"#;
    let rels = RELS.replace("/3D/3dmodel.model", "/3D/elsewhere.model");
    let m = model(&ModelText {
        unit: "millimeter",
        resources: &format!("{}{composite}", tri_object(1)),
        build: r#"<item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 5"/>"#,
    });
    let back = read(
        FormatId::ThreeMf,
        &package(&[Entry { name: "_rels/.rels", text: &rels }, Entry { name: "3D/elsewhere.model", text: &m }]),
    )
    .expect("reads");
    assert_eq!(back.len(), 1, "one build item is one body");
    let mesh = &back[0].piece.mesh;
    assert_eq!(mesh.triangles().len(), 2, "the triangle placed twice");
    assert!(mesh.vertices().iter().all(|v| v.z.same_as(5.0)), "the build item's lift was lost");
    assert!(mesh.vertices().iter().any(|v| v.x.same_as(11.0)), "the second component's shift was lost");
}

/// A BROKEN PACKAGE IS REFUSED IN THE RELEASED WORDS.
#[test]
fn a_broken_package_is_refused_in_the_released_words() {
    assert_eq!(read(FormatId::ThreeMf, b"not a zip").err(), Some(said(key!("io-3mf-not-3mf"), &[])));
    let no_model = package(&[Entry { name: "_rels/.rels", text: RELS }]);
    assert_eq!(read(FormatId::ThreeMf, &no_model).err(), Some(said(key!("io-3mf-no-model"), &[])));
    let bad = tri_object(1).replace(r#"v3="2""#, r#"v3="9""#);
    let bad_index = plain(&model(&ModelText { unit: "millimeter", resources: &bad, build: r#"<item objectid="1"/>"# }));
    assert_eq!(read(FormatId::ThreeMf, &bad_index).err(), Some(said(key!("io-3mf-bad-index"), &[])));
    let furlong =
        plain(&model(&ModelText { unit: "furlong", resources: &tri_object(1), build: r#"<item objectid="1"/>"# }));
    assert_eq!(read(FormatId::ThreeMf, &furlong).err(), Some(said(key!("io-3mf-unknown-unit"), &["furlong"])));
    let lost =
        plain(&model(&ModelText { unit: "millimeter", resources: &tri_object(1), build: r#"<item objectid="7"/>"# }));
    assert_eq!(read(FormatId::ThreeMf, &lost).err(), Some(said(key!("io-3mf-no-object"), &["7"])));
    let twisted = plain(&model(&ModelText {
        unit: "millimeter",
        resources: &tri_object(1),
        build: r#"<item objectid="1" transform="1 0 0"/>"#,
    }));
    assert_eq!(read(FormatId::ThreeMf, &twisted).err(), Some(said(key!("io-3mf-bad-transform"), &[])));
    let wordy = plain(&model(&ModelText {
        unit: "millimeter",
        resources: &tri_object(1).replace(r#"x="1""#, r#"x="one""#),
        build: r#"<item objectid="1"/>"#,
    }));
    assert_eq!(read(FormatId::ThreeMf, &wordy).err(), Some(said(key!("io-3mf-bad-model"), &[])));
    let malformed = plain("<model><resources>");
    assert_eq!(read(FormatId::ThreeMf, &malformed).err(), Some(said(key!("io-3mf-bad-model"), &[])));
    let empty = plain(&model(&ModelText { unit: "millimeter", resources: "", build: "" }));
    assert_eq!(read(FormatId::ThreeMf, &empty).err(), Some(said(key!("io-3mf-no-meshes"), &[])));
}

/// A SLICER'S PROJECT NAMES ITS PARTS where the model does not (`Metadata/model_settings.config`).
#[test]
fn a_slicer_project_names_its_parts() {
    let resources = format!(
        r#"{}{}<object id="3" type="model"><components><component objectid="1"/><component objectid="2" transform="1 0 0 0 1 0 0 0 1 5 0 0"/></components></object>"#,
        tri_object(1),
        tri_object(2)
    );
    let config = r#"<?xml version="1.0" encoding="UTF-8"?><config><object id="3"><metadata key="name" value="head.step"/><part id="1" subtype="normal_part"><metadata key="name" value="bolt"/></part><part id="2" subtype="normal_part"><metadata key="name" value="plate"/></part></object></config>"#;
    let p = package(&[
        Entry { name: "_rels/.rels", text: RELS },
        Entry {
            name: "3D/3dmodel.model",
            text: &model(&ModelText { unit: "millimeter", resources: &resources, build: r#"<item objectid="3"/>"# }),
        },
        Entry { name: "Metadata/model_settings.config", text: config },
    ]);
    let back = read(FormatId::ThreeMf, &p).expect("reads");
    assert_eq!(
        back.iter().map(name).collect::<Vec<_>>(),
        ["bolt", "plate"],
        "the parts came without the names the project gives them"
    );
    // a named part stays in its own coordinates, and its component's transform is where it stands
    let plate = &back[1];
    let v = plate.piece.mesh.vertices();
    assert_eq!((v[0].x, v[1].x), (0.0, 1.0), "the plate is baked where it stands, not kept at its own zero");
    let at = rows(plate.place);
    assert_eq!([at[3], at[7], at[11]], [5.0, 0.0, 0.0], "the component's shift is not the part's place");
}

/// AN OBJECT COMES IN THE COLOUR IT NAMES, from the core's `basematerials` or a colour group of the materials
/// extension.
#[test]
fn an_object_comes_in_its_colour() {
    let coloured = |id: u32, pid: u32, pindex: u32| {
        tri_object(id).replace(r#"type="model""#, &format!(r#"type="model" pid="{pid}" pindex="{pindex}""#))
    };
    let resources = format!(
        r##"<basematerials id="9"><base name="red" displaycolor="#CC1A1A"/><base name="blue" displaycolor="#1A33E6FF"/></basematerials><m:colorgroup id="8"><m:color color="#447766"/></m:colorgroup>{}{}{}{}"##,
        coloured(1, 9, 1),
        coloured(2, 9, 0),
        coloured(3, 8, 0),
        tri_object(4)
    );
    let build = r#"<item objectid="1"/><item objectid="2"/><item objectid="3"/><item objectid="4"/>"#;
    let back = read(FormatId::ThreeMf, &plain(&model(&ModelText { unit: "millimeter", resources: &resources, build })))
        .expect("reads");
    assert_eq!(
        back.iter().map(colour).collect::<Vec<_>>(),
        [Some([26, 51, 230]), Some([204, 26, 26]), Some([68, 119, 102]), None]
    );
}

/// AN OBJECT OF PARTS THE MODEL NAMES comes in a piece per part, each under its name, in its own coordinates, placed by
/// its component.
#[test]
fn an_object_of_parts_the_model_names_comes_in_a_piece_a_part() {
    let resources = format!(
        r#"{}{}<object id="3" type="model" name="head"><components><component objectid="1"/><component objectid="2" transform="1 0 0 0 1 0 0 0 1 5 0 0"/></components></object>"#,
        named(1, "bolt &amp; nut"),
        named(2, "plate")
    );
    let back = read(
        FormatId::ThreeMf,
        &plain(&model(&ModelText { unit: "millimeter", resources: &resources, build: r#"<item objectid="3"/>"# })),
    )
    .expect("reads");
    assert_eq!(
        back.iter().map(name).collect::<Vec<_>>(),
        ["bolt & nut", "plate"],
        "an object of named parts came in as one piece"
    );
    assert_eq!(
        (back[1].piece.mesh.vertices()[1].x, rows(back[1].place)[3]),
        (1.0, 5.0),
        "the plate is not at its own zero, placed by its component"
    );
    // the item's object is no group: its parts come in at the top, and the window lays them under the file's name
    assert!(back.iter().all(|p| p.within.is_empty()), "the item's object came in as a group of its own");
}

/// A PIECE COLOURED OVER ALL ROUND comes back so: red, with every triangle green.
#[test]
fn a_piece_coloured_over_all_round_comes_back_so() {
    use qymcad_io::{FileUnit, FileUnitSeen, MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex};
    use qymcad_math::{Placement, Rgb};
    let (red, green) = (Rgb { r: 204, g: 26, b: 26 }, Rgb { r: 26, g: 204, b: 26 });
    let plate = MeshPiece {
        mesh: tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
        colour: Some(red),
        triangle_colours: vec![Some(green); 4],
    };
    let nodes = vec![
        MeshNode {
            name: Some("head".to_owned()),
            parent: None,
            place: Placement::IDENTITY,
            content: NodeContent::Group,
        },
        MeshNode {
            name: Some("plate".to_owned()),
            parent: Some(TreeIndex { place: 0 }),
            place: Placement::IDENTITY,
            content: NodeContent::Piece(plate),
        },
    ];
    let tree = MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).expect("a tree");
    let back = read(FormatId::ThreeMf, &qymcad_io::write_mesh(&tree, FormatId::ThreeMf).expect("written"))
        .expect("reads back");
    assert_eq!(colour(&back[0]), Some([204, 26, 26]), "the plate does not come back in its own colour");
    assert_eq!(
        triangle_colours(&back[0]),
        [[26, 204, 26]; 4],
        "the triangles do not come back in the colour they are given"
    );
}

/// A closed tetrahedron with its triangles facing out, as an object with a mesh.
fn tet_object(id: u32) -> String {
    format!(
        r#"<object id="{id}" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh></object>"#
    )
}

/// A MIRRORED COMPONENT KEEPS ITS INSIDE IN (3MF Core, 3.3): the mirrored tetrahedron holds a positive volume.
#[test]
fn a_mirrored_component_keeps_its_inside_in() {
    let resources = format!(
        r#"{}<object id="2" type="model"><components><component objectid="1" transform="-1 0 0 0 1 0 0 0 1 0 0 0"/></components></object>"#,
        tet_object(1)
    );
    let back = read(
        FormatId::ThreeMf,
        &plain(&model(&ModelText { unit: "millimeter", resources: &resources, build: r#"<item objectid="2"/>"# })),
    )
    .expect("reads");
    let m = &back[0].piece.mesh;
    assert!(m.vertices().iter().any(|v| v.x < 0.0), "the mirror was lost");
    assert!(m.volume() > 0.0, "the mirrored tetrahedron came in inside out: volume {}", m.volume());
}

/// A PART SCALED BY ITS COMPONENT STANDS RIGIDLY AND CARRIES THE SCALE IN ITS MESH.
#[test]
fn a_part_scaled_by_its_component_stands_rigidly() {
    let resources = format!(
        r#"{}{}<object id="3" type="model" name="head"><components><component objectid="1" transform="2 0 0 0 2 0 0 0 2 5 0 0"/><component objectid="2"/></components></object>"#,
        named(1, "bolt"),
        named(2, "plate")
    );
    let back = read(
        FormatId::ThreeMf,
        &plain(&model(&ModelText { unit: "millimeter", resources: &resources, build: r#"<item objectid="3"/>"# })),
    )
    .expect("reads");
    let bolt = back.iter().find(|m| name(m) == "bolt").expect("the bolt came in");
    let p = rows(bolt.place);
    assert!(
        [p[0], p[5], p[10]].iter().all(|d| (d - 1.0).abs() < 1e-12) && p[3].same_as(5.0),
        "the bolt's place carries its component's scale: {p:?}"
    );
    assert!((bolt.piece.mesh.vertices()[1].x - 2.0).abs() < 1e-12, "the bolt's mesh does not carry the scale");
}

/// A PART MADE OF PARTS COMES IN AS THEIR GROUP, to any depth: the head (the item's object) holds the unit 50 up, the
/// unit the pin 5 along and the plate - the pin and the plate within the unit, the unit standing where the head puts
/// it, the head (the item's object) no group of its own.
#[test]
fn a_part_made_of_parts_comes_in_as_their_group() {
    let resources = format!(
        r#"{}{}<object id="3" type="model" name="unit"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 5 0 0"/><component objectid="2"/></components></object><object id="4" type="model" name="head"><components><component objectid="3" transform="1 0 0 0 1 0 0 0 1 0 0 50"/></components></object>"#,
        named(1, "pin"),
        named(2, "plate")
    );
    let back = read(
        FormatId::ThreeMf,
        &plain(&model(&ModelText { unit: "millimeter", resources: &resources, build: r#"<item objectid="4"/>"# })),
    )
    .expect("reads");
    assert_eq!(back.iter().map(name).collect::<Vec<_>>(), ["pin", "plate"], "the unit came in as one piece");
    let chain = |k: usize| back[k].within.iter().map(|g| g.name.clone().unwrap_or_default()).collect::<Vec<_>>();
    let unit = vec!["unit".to_owned()];
    assert_eq!(
        (chain(0), chain(1)),
        (unit.clone(), unit),
        "the pin and the plate do not come in within the unit alone"
    );
    assert_eq!(back[0].within[0].group, back[1].within[0].group, "the unit is not one group for both");
    assert_eq!(rows(back[0].within[0].place)[11], 50.0, "the unit does not stand 50 up");
    assert_eq!(rows(back[0].place)[3], 5.0, "the pin does not stand 5 along in the unit");
}
